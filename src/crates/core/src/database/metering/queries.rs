//! Quota samples, and the rows the statistics and billing metrics read.

use super::{unsigned, usage};
use crate::l10n::tr;
use crate::Usage;
use rusqlite::{params, Connection};
use serde_json::json;
use std::collections::HashMap;

/// A window's reading: what remained when, the plan it was read under
/// (`plan_value::plan_key`) where the account named one, and the reset it
/// reported.
pub(crate) fn insert_quota_sample(
    db: &Connection,
    window_id: &str,
    observed_at_ms: i64,
    remaining: f64,
    plan: Option<&str>,
    reset_at_ms: Option<i64>,
) -> rusqlite::Result<usize> {
    db.execute(
        "INSERT OR IGNORE INTO quota_sample(window_id,observed_at_ms,remaining,plan,reset_at_ms) VALUES(?1,?2,?3,?4,?5)",
        params![window_id, observed_at_ms, remaining, plan, reset_at_ms],
    )
}

pub(crate) fn prune_quota_samples(db: &Connection, cutoff_ms: i64) -> rusqlite::Result<usize> {
    db.execute(
        "DELETE FROM quota_sample WHERE observed_at_ms<?1",
        [cutoff_ms],
    )
}

pub(crate) type Samples = HashMap<String, Vec<(i64, f64)>>;

pub(crate) fn samples(db: &Connection, now: i64) -> rusqlite::Result<Samples> {
    let mut samples = Samples::new();
    {
        let mut s = db.prepare(
            "SELECT window_id,observed_at_ms,remaining FROM quota_sample WHERE observed_at_ms>=?1 AND observed_at_ms<=?2 ORDER BY observed_at_ms",
        )?;
        let rows = s.query_map(params![now - 30 * 86_400_000, now], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, f64>(2)?,
            ))
        })?;
        for row in rows {
            let (id, at, remaining) = row?;
            samples.entry(id).or_default().push((at, remaining));
        }
    }
    Ok(samples)
}

pub(crate) struct EventRow {
    pub source: String,
    pub model: String,
    pub at: i64,
    pub usage: Usage,
    pub gap: Option<i64>,
    /// How long the call itself took, where its log records it.
    pub duration: Option<i64>,
}

pub(crate) fn query_events_between(
    db: &Connection,
    selected_paths: &[String],
    from_ms: i64,
    to_ms: i64,
) -> rusqlite::Result<Vec<EventRow>> {
    let mut statement = db.prepare(
        "WITH selected(contribution) AS (SELECT value FROM json_each(?1))
         SELECT source,model,at_ms,input,output,cache_read,cache_write,reasoning
         FROM usage_meter_event JOIN selected USING(contribution)
         WHERE at_ms>=?2 AND at_ms<?3
         ORDER BY at_ms,event_key",
    )?;
    let mut rows = statement.query(params![json!(selected_paths).to_string(), from_ms, to_ms])?;
    let mut result = Vec::new();
    while let Some(row) = rows.next()? {
        result.push(EventRow {
            source: row.get(0)?,
            model: row.get(1)?,
            at: row.get(2)?,
            usage: usage(row, 3)?,
            gap: None,
            duration: None,
        });
    }
    Ok(result)
}

pub(crate) fn query_deepseek_billing_events(
    db: &Connection,
    paths: &[String],
    since_ms: i64,
) -> rusqlite::Result<Vec<EventRow>> {
    let mut s = db.prepare(
        "WITH selected(contribution) AS(SELECT value FROM json_each(?1))
         SELECT model,at_ms,input,output,cache_read,cache_write,reasoning,gap_ms,duration_ms
         FROM usage_meter_event JOIN selected USING(contribution)
         WHERE source='deepseek' AND model LIKE '%#deepseek-official' AND at_ms>=?2
         ORDER BY at_ms,event_key",
    )?;
    let mut rows = s.query(params![json!(paths).to_string(), since_ms])?;
    let mut events = Vec::new();
    while let Some(r) = rows.next()? {
        events.push(EventRow {
            source: "deepseek".into(),
            model: r.get(0)?,
            at: r.get(1)?,
            usage: usage(r, 2)?,
            gap: r.get(7)?,
            duration: r.get(8)?,
        });
    }
    Ok(events)
}

pub(crate) struct StatsBucketRow {
    pub contribution: String,
    pub source: String,
    pub model: String,
    pub at: i64,
    pub tokens: Usage,
}

/// The calls with no model, by 15-minute bucket. The model test matches
/// `usage_meter_event_unknown`, so only those calls are read; `+contribution`
/// keeps SQLite from walking every selected log's calls instead.
pub(super) const UNKNOWN_CALLS: &str = "SELECT source,model,(at_ms/900000)*900000,count(*)
     FROM usage_meter_event
     WHERE (model='' OR lower(model)='unknown') AND at_ms>=?2 AND at_ms<?3
       AND +contribution IN (SELECT value FROM json_each(?1))
       AND input+output+cache_read+cache_write+reasoning>0
     GROUP BY source,model,(at_ms/900000)*900000";

fn statistics_failed(_: rusqlite::Error) -> String {
    tr!("Statistics could not be read from the local usage ledger")
}

/// Each model's first and last bucket with usage in the selected logs, over
/// the whole ledger: (source, model, first, last).
pub(crate) fn statistics_models(
    db: &Connection,
    paths: &[String],
) -> Result<Vec<(String, String, i64, i64)>, String> {
    let selected = json!(paths).to_string();
    let mut s = db
        .prepare(
            "WITH selected(contribution) AS (SELECT value FROM json_each(?1))
             SELECT source,model,min(at_ms),max(at_ms)
             FROM usage_meter_bucket JOIN selected USING(contribution)
             WHERE input+output+cache_read+cache_write+reasoning>0
             GROUP BY source,model",
        )
        .map_err(statistics_failed)?;
    let rows = s
        .query_map([&selected], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })
        .map_err(statistics_failed)?;
    rows.collect::<rusqlite::Result<_>>()
        .map_err(statistics_failed)
}

/// The selected logs' buckets with usage from `from` until `to`, by time,
/// and their calls with no model, by 15-minute bucket. The buckets are read
/// through their date index (`+contribution` keeps SQLite on it): a stretch
/// of minutes is then a few rows, not a seek into every selected log.
pub(crate) fn statistics_rows(
    db: &Connection,
    paths: &[String],
    from: i64,
    to: i64,
) -> Result<(Vec<StatsBucketRow>, Vec<(String, String, i64, u64)>), String> {
    let selected = json!(paths).to_string();
    let mut s = db
        .prepare(
            "SELECT contribution,source,model,at_ms,input,output,cache_read,cache_write,reasoning
             FROM usage_meter_bucket
             WHERE at_ms>=?2 AND at_ms<?3 AND +contribution IN (SELECT value FROM json_each(?1))
               AND input+output+cache_read+cache_write+reasoning>0
             ORDER BY at_ms",
        )
        .map_err(statistics_failed)?;
    let buckets = s
        .query_map(params![selected, from, to], |r| {
            Ok(StatsBucketRow {
                contribution: r.get(0)?,
                source: r.get(1)?,
                model: r.get(2)?,
                at: r.get(3)?,
                tokens: usage(r, 4)?,
            })
        })
        .map_err(statistics_failed)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(statistics_failed)?;
    let mut s = db.prepare(UNKNOWN_CALLS).map_err(statistics_failed)?;
    let unknown = s
        .query_map(params![selected, from, to], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, unsigned(r, 3)?))
        })
        .map_err(statistics_failed)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(statistics_failed)?;
    Ok((buckets, unknown))
}

/// Where the usage changed since a moment, by the ledger's write times: the
/// earliest bucket of any log written from `since` on. `+at_ms` keeps SQLite
/// on the write-time index; for min(at_ms) it would walk the dates from the
/// oldest.
pub(crate) fn changed_since(db: &Connection, since: i64) -> Result<Option<i64>, String> {
    db.prepare_cached("SELECT min(+at_ms) FROM usage_meter_bucket WHERE updated_at_ms>=?1")
        .and_then(|mut s| s.query_row([since], |r| r.get(0)))
        .map_err(statistics_failed)
}

/// A log's earliest bucket.
pub(crate) fn first_bucket(db: &Connection, path: &str) -> Result<Option<i64>, String> {
    db.prepare_cached("SELECT min(at_ms) FROM usage_meter_bucket WHERE contribution=?1")
        .and_then(|mut s| s.query_row([path], |r| r.get(0)))
        .map_err(statistics_failed)
}
