//! Writing a log's calls and marks into the ledger.

use super::{integer, tools_from, tools_text, usage, Event, Mark};
use crate::Usage;
use chrono::Utc;
use rusqlite::{params, Connection};
use std::collections::BTreeMap;

/// What a source reports beside a call's tokens: real credits charged for the
/// turn, whether the event is a turn aggregate instead of one model call, and
/// whether the reading is still running or finalized. None of these is ever
/// derived from the token counts.
#[derive(Clone, Default)]
pub(crate) struct Extra {
    pub key: String,
    pub credits: Option<f64>,
    pub aggregate: bool,
    pub state: String,
}

/// Records a source's extra facts for events already written. Same-key
/// updates replace them, so a running reading's credits are corrected by the
/// finalized one and never added to it.
pub(crate) fn write_extras(db: &Connection, path: &str, extras: &[Extra]) -> rusqlite::Result<()> {
    let now_ms = Utc::now().timestamp_millis();
    let mut statement = db.prepare_cached(
        "INSERT INTO usage_meter_extra(contribution,event_key,credits,aggregate,state,updated_at_ms)
         VALUES(?1,?2,?3,?4,?5,?6)
         ON CONFLICT(contribution,event_key) DO UPDATE SET
           credits=excluded.credits,
           aggregate=excluded.aggregate,
           state=excluded.state,
           updated_at_ms=excluded.updated_at_ms
         WHERE credits IS NOT excluded.credits OR aggregate != excluded.aggregate OR state != excluded.state",
    )?;
    for extra in extras {
        statement.execute(params![
            path,
            extra.key,
            extra.credits,
            extra.aggregate as i64,
            extra.state,
            now_ms
        ])?;
    }
    Ok(())
}

/// What a write adds to the ledger's 15-minute buckets and to the largest
/// prompt of each model, summed so that each row is written once however many
/// of its calls came together.
#[derive(Default)]
struct Sums {
    /// (model, bucket start) → input, output, cache read, cache write, reasoning.
    buckets: BTreeMap<(String, i64), [i64; 5]>,
    prompts: BTreeMap<String, u64>,
}

impl Sums {
    fn bucket(&mut self, model: &str, at: i64, value: Usage, sign: i64) -> rusqlite::Result<()> {
        let sum = self
            .buckets
            .entry((model.to_owned(), at.div_euclid(900_000) * 900_000))
            .or_default();
        for (sum, part) in sum.iter_mut().zip([
            value.input,
            value.output,
            value.read,
            value.write,
            value.reasoning,
        ]) {
            *sum += integer(part)? * sign;
        }
        Ok(())
    }

    /// Notes the prompt of a call to `model`, for the largest one it was seen
    /// with: that tells its context window where no log states it
    /// (agent-hud-native-open `model_context`).
    fn prompt(&mut self, model: &str, prompt: u64) {
        if prompt == 0 || model.is_empty() {
            return;
        }
        match self.prompts.get_mut(model) {
            Some(largest) => *largest = prompt.max(*largest),
            None => {
                self.prompts.insert(model.to_owned(), prompt);
            }
        }
    }

    fn write(self, db: &Connection, path: &str, source: &str, now_ms: i64) -> rusqlite::Result<()> {
        let mut statement = db.prepare_cached(
            "INSERT INTO usage_meter_bucket(contribution,source,model,at_ms,input,output,cache_read,cache_write,reasoning,updated_at_ms)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)
             ON CONFLICT(contribution,model,at_ms) DO UPDATE SET
               input=input+excluded.input,
               output=output+excluded.output,
               cache_read=cache_read+excluded.cache_read,
               cache_write=cache_write+excluded.cache_write,
               reasoning=reasoning+excluded.reasoning,
               updated_at_ms=excluded.updated_at_ms",
        )?;
        for ((model, at), [input, output, read, write, reasoning]) in self.buckets {
            statement.execute(params![
                path, source, model, at, input, output, read, write, reasoning, now_ms
            ])?;
        }
        let mut statement = db.prepare_cached(
            "INSERT INTO usage_meter_model_context(source,model,largest) VALUES(?1,?2,?3)
             ON CONFLICT(source,model) DO UPDATE SET largest=MAX(largest,excluded.largest)",
        )?;
        for (model, prompt) in self.prompts {
            statement.execute(params![source, model, integer(prompt)?])?;
        }
        Ok(())
    }
}

fn repair_gap(db: &Connection, path: &str, key: &str) -> rusqlite::Result<()> {
    db.prepare_cached(
        "UPDATE usage_meter_event AS current SET gap_ms=(
            SELECT current.at_ms-previous.at_ms FROM usage_meter_event previous
            WHERE previous.contribution=current.contribution
              AND (previous.at_ms,previous.event_key)<(current.at_ms,current.event_key)
            ORDER BY previous.at_ms DESC,previous.event_key DESC LIMIT 1
         ) WHERE current.contribution=?1 AND current.event_key=?2",
    )?
    .execute(params![path, key])?;
    Ok(())
}

fn successor(db: &Connection, path: &str, at: i64, key: &str) -> rusqlite::Result<Option<String>> {
    let mut s = db.prepare_cached(
        "SELECT event_key FROM usage_meter_event WHERE contribution=?1 AND (at_ms,event_key)>(?2,?3) ORDER BY at_ms,event_key LIMIT 1",
    )?;
    let mut rows = s.query(params![path, at, key])?;
    rows.next()?.map(|r| r.get(0)).transpose()
}

pub(crate) fn write(
    db: &Connection,
    path: &str,
    source: &str,
    events: &[Event],
) -> rusqlite::Result<bool> {
    let now_ms = Utc::now().timestamp_millis();
    let mut changed = false;
    let mut sums = Sums::default();
    // Oldest first: a new call then follows the ones written before it, and
    // its gap is right the first time.
    let mut ordered = events.iter().collect::<Vec<_>>();
    ordered.sort_unstable_by(|a, b| (a.at, &a.key).cmp(&(b.at, &b.key)));
    for event in ordered {
        let old = {
            let mut s = db.prepare_cached(
                "SELECT model,at_ms,input,output,cache_read,cache_write,reasoning,context_window,tools,duration_ms FROM usage_meter_event WHERE contribution=?1 AND event_key=?2",
            )?;
            let mut rows = s.query(params![path, event.key])?;
            rows.next()?
                .map(|r| {
                    Ok::<_, rusqlite::Error>((
                        r.get::<_, String>(0)?,
                        r.get::<_, i64>(1)?,
                        usage(r, 2)?,
                        r.get::<_, Option<i64>>(7)?.map(|n| n as u64),
                        tools_from(r.get::<_, Option<String>>(8)?),
                        r.get::<_, Option<i64>>(9)?.map(|n| n as u64),
                    ))
                })
                .transpose()?
        };
        let model = if event.model.is_empty() {
            old.as_ref().map(|(model, ..)| model.as_str()).unwrap_or("")
        } else {
            &event.model
        }
        .to_owned();
        let same_usage = old
            .as_ref()
            .is_some_and(|(old_model, at, usage, window, tools, _)| {
                *old_model == model
                    && *at == event.at
                    && *usage == event.usage
                    && *window == event.context_window
                    && *tools == event.tools
            });
        if same_usage {
            // A call whose later lines only time it (a Claude response's
            // last block, read a pass after its first) changes no bucket
            // and no gap.
            if old.as_ref().is_some_and(|old| old.5 != event.duration_ms) {
                db.prepare_cached(
                    "UPDATE usage_meter_event SET duration_ms=?3,updated_at_ms=?4 WHERE contribution=?1 AND event_key=?2",
                )?
                .execute(params![
                    path,
                    event.key,
                    event.duration_ms.map(integer).transpose()?,
                    now_ms
                ])?;
                changed = true;
            }
            continue;
        }
        changed = true;
        let mut old_next = None;
        if let Some((model, at, old_usage, ..)) = old {
            sums.bucket(&model, at, old_usage, -1)?;
            old_next = successor(db, path, at, &event.key)?;
        }
        // The gap since the log's previous call goes in with the call.
        db.prepare_cached(
            "INSERT INTO usage_meter_event(contribution,event_key,source,model,at_ms,input,output,cache_read,cache_write,reasoning,updated_at_ms,context_window,tools,duration_ms,gap_ms)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,(
               SELECT ?5-previous.at_ms FROM usage_meter_event previous
               WHERE previous.contribution=?1 AND previous.event_key<>?2
                 AND (previous.at_ms,previous.event_key)<(?5,?2)
               ORDER BY previous.at_ms DESC,previous.event_key DESC LIMIT 1))
             ON CONFLICT(contribution,event_key) DO UPDATE SET
               model=excluded.model,
               at_ms=excluded.at_ms,
               input=excluded.input,
               output=excluded.output,
               cache_read=excluded.cache_read,
               cache_write=excluded.cache_write,
               reasoning=excluded.reasoning,
               updated_at_ms=excluded.updated_at_ms,
               context_window=excluded.context_window,
               tools=excluded.tools,
               duration_ms=excluded.duration_ms,
               gap_ms=excluded.gap_ms",
        )?
        .execute(params![
            path,
            event.key,
            source,
            model,
            event.at,
            integer(event.usage.input)?,
            integer(event.usage.output)?,
            integer(event.usage.read)?,
            integer(event.usage.write)?,
            integer(event.usage.reasoning)?,
            now_ms,
            event.context_window.map(integer).transpose()?,
            tools_text(&event.tools),
            event.duration_ms.map(integer).transpose()?,
        ])?;
        sums.bucket(&model, event.at, event.usage, 1)?;
        sums.prompt(
            &model,
            event.usage.input + event.usage.write + event.usage.read,
        );
        if let Some(next) = old_next {
            repair_gap(db, path, &next)?;
        }
        if let Some(next) = successor(db, path, event.at, &event.key)? {
            repair_gap(db, path, &next)?;
        }
    }
    if changed {
        sums.write(db, path, source, now_ms)?;
    }
    Ok(changed)
}

/// Records where a log's turns start and where its client compacted the
/// conversation; marks already recorded stay as they are, so a line read
/// again adds nothing.
pub(crate) fn write_marks(db: &Connection, path: &str, marks: &[Mark]) -> rusqlite::Result<bool> {
    let mut statement = db.prepare_cached(
        "INSERT OR IGNORE INTO usage_meter_mark(contribution,at_ms,kind) VALUES(?1,?2,?3)",
    )?;
    let mut changed = false;
    for mark in marks {
        changed |= statement.execute(params![path, mark.at, mark.kind as i64])? > 0;
    }
    Ok(changed)
}
