//! A session's recorded calls and marks, read back.

use super::{call_list_cost, tools_from, unsigned, usage, write_currency};
use crate::session_usage::{recached as resent, CachePrompt};
use crate::Usage;
use chrono::{DateTime, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};

/// The prompt and compaction marks of these logs, each oldest first.
pub(crate) fn marks(db: &Connection, paths: &[String]) -> rusqlite::Result<(Vec<i64>, Vec<i64>)> {
    let selected = json!(paths).to_string();
    let mut statement = db.prepare_cached(
        "SELECT at_ms,kind FROM usage_meter_mark WHERE contribution IN (SELECT value FROM json_each(?1)) ORDER BY at_ms",
    )?;
    let mut rows = statement.query(params![selected])?;
    let (mut prompts, mut compactions) = (Vec::new(), Vec::new());
    while let Some(row) = rows.next()? {
        let at: i64 = row.get(0)?;
        match row.get::<_, i64>(1)? {
            0 => prompts.push(at),
            1 => compactions.push(at),
            _ => {}
        }
    }
    Ok((prompts, compactions))
}

/// One recorded model call of a session's logs.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CallRow {
    pub contribution: String,
    pub key: String,
    pub source: String,
    pub model: String,
    pub at: i64,
    pub usage: Usage,
    pub context_window: Option<u64>,
    pub tools: Vec<String>,
}

/// The calls of these logs from `from` through `through` (all of them for
/// None), oldest first.
pub(crate) fn calls_of(
    db: &Connection,
    paths: &[String],
    from: Option<i64>,
    through: Option<i64>,
) -> rusqlite::Result<Vec<CallRow>> {
    let selected = json!(paths).to_string();
    let mut statement = db.prepare_cached(
        "SELECT contribution,event_key,source,model,at_ms,input,output,cache_read,cache_write,reasoning,context_window,tools
         FROM usage_meter_event WHERE contribution IN (SELECT value FROM json_each(?1))
           AND at_ms BETWEEN ?2 AND ?3
         ORDER BY at_ms,contribution,event_key",
    )?;
    let mut rows = statement.query(params![
        selected,
        from.unwrap_or(i64::MIN),
        through.unwrap_or(i64::MAX)
    ])?;
    let mut calls = Vec::new();
    while let Some(row) = rows.next()? {
        calls.push(CallRow {
            contribution: row.get(0)?,
            key: row.get(1)?,
            source: row.get(2)?,
            model: row.get(3)?,
            at: row.get(4)?,
            usage: usage(row, 5)?,
            context_window: row.get::<_, Option<i64>>(10)?.map(|n| n as u64),
            tools: tools_from(row.get(11)?),
        });
    }
    Ok(calls)
}

/// The prompt and the cache of the latest call in these logs before `before`.
pub(crate) fn prompt_before(
    db: &Connection,
    paths: &[String],
    before: i64,
) -> rusqlite::Result<Option<CachePrompt>> {
    let selected = json!(paths).to_string();
    let mut statement = db.prepare_cached(
        "SELECT input,cache_write,cache_read FROM usage_meter_event
         WHERE contribution IN (SELECT value FROM json_each(?1)) AND at_ms<?2
         ORDER BY at_ms DESC,event_key DESC LIMIT 1",
    )?;
    let mut rows = statement.query(params![selected, before])?;
    rows.next()?
        .map(|row| sent(row, 0))
        .transpose()
        .map(|found| found.map(CachePrompt::from))
}

/// A call's prompt from its `input`, `cache_write` and `cache_read` columns.
fn sent(row: &rusqlite::Row<'_>, first: usize) -> rusqlite::Result<Usage> {
    Ok(Usage {
        input: unsigned(row, first)?,
        write: unsigned(row, first + 1)?,
        read: unsigned(row, first + 2)?,
        ..Usage::default()
    })
}

/// The logs with calls from `since` on: the only ones whose re-cached
/// prompts a stretch from then on can hold. `+contribution` keeps SQLite on
/// the calls' date index; for DISTINCT it would walk every call by log.
pub(crate) fn called_since(db: &Connection, since: i64) -> rusqlite::Result<HashSet<String>> {
    db.prepare_cached("SELECT DISTINCT +contribution FROM usage_meter_event WHERE at_ms>=?1")?
        .query_map([since], |row| row.get(0))?
        .collect()
}

/// Prompt tokens sent again because the cache no longer held them
/// (agent-hud-native-open `UsageLedger.recachedBuckets`): each call in a log that
/// marks its prompts, against the call before it in that log, by the rule a
/// session's turns count them. By 15-minute bucket, source and model, for
/// the calls from `since` (back to its quarter hour) until `until`: (bucket,
/// source, model, sent, sent as cache writes), in that order.
///
/// Only those calls are read, each log's from an index seek, with the last
/// call before `since` as the first one's previous.
pub(crate) fn recached(
    db: &Connection,
    paths: &[String],
    since: i64,
    until: i64,
) -> rusqlite::Result<Vec<(i64, String, String, u64, u64)>> {
    let since = since.div_euclid(900_000) * 900_000;
    let marked = db
        .prepare_cached("SELECT DISTINCT contribution FROM usage_meter_mark WHERE kind=0")?
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<HashSet<_>>>()?;
    let mut before = db.prepare_cached(
        "SELECT input,cache_write,cache_read FROM usage_meter_event
         WHERE contribution=?1 AND at_ms<?2 ORDER BY at_ms DESC,event_key DESC LIMIT 1",
    )?;
    let mut calls = db.prepare_cached(
        "SELECT at_ms,source,model,input,cache_write,cache_read FROM usage_meter_event
         WHERE contribution=?1 AND at_ms>=?2 AND at_ms<?3 ORDER BY at_ms,event_key",
    )?;
    let mut sums = BTreeMap::<(i64, String, String), (u64, u64)>::new();
    let mut seen = HashSet::new();
    for path in paths {
        if !marked.contains(path) || !seen.insert(path) {
            continue;
        }
        let mut previous = before
            .query_row(params![path, since], |row| sent(row, 0))
            .optional()?
            .map(CachePrompt::from);
        let mut rows = calls.query(params![path, since, until])?;
        while let Some(row) = rows.next()? {
            let call = sent(row, 3)?;
            let again = resent(call, previous);
            if again > 0 {
                let at = row.get::<_, i64>(0)?;
                let key = (
                    at / 900_000 * 900_000,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                );
                let sum = sums.entry(key).or_default();
                sum.0 += again;
                if call.write > 0 {
                    sum.1 += again;
                }
            }
            previous = Some(call.into());
        }
    }
    Ok(sums
        .into_iter()
        .map(|((at, source, model), (sent, written))| (at, source, model, sent, written))
        .collect())
}

pub(crate) fn contribution_usage(db: &Connection, path: &str) -> rusqlite::Result<Usage> {
    db.query_row(
        "SELECT coalesce(sum(input),0),coalesce(sum(output),0),coalesce(sum(cache_read),0),coalesce(sum(cache_write),0),coalesce(sum(reasoning),0)
         FROM usage_meter_event WHERE contribution=?1",
        [path],
        |row| usage(row, 0),
    )
}

pub(crate) fn session_calls(
    db: &Connection,
    paths: &[String],
    source: &str,
    offset: u64,
    limit: u64,
) -> Result<(u64, Vec<Value>), String> {
    let selected = json!(paths).to_string();
    let total: u64 = db
        .query_row(
            "SELECT COUNT(*) FROM usage_meter_event WHERE contribution IN (SELECT value FROM json_each(?1))",
            [&selected],
            |row| row.get::<_, i64>(0).map(|n| n as u64),
        )
        .map_err(|_| "Could not count session calls")?;
    let mut statement = db
        .prepare(
            "SELECT event_key,model,at_ms,input,output,cache_read,cache_write,reasoning,tools
             FROM usage_meter_event WHERE contribution IN (SELECT value FROM json_each(?1))
             ORDER BY at_ms DESC,event_key DESC LIMIT ?2 OFFSET ?3",
        )
        .map_err(|_| "Could not read session calls")?;
    let calls = statement
        .query_map(params![selected, limit as i64, offset as i64], |row| {
            let used = usage(row, 3)?;
            let Usage { input, output, read, write, reasoning } = used;
            let at: i64 = row.get(2)?;
            let model = row.get::<_, String>(1)?;
            let price = call_list_cost(source, &model, used);
            let mut call = json!({
                "id": row.get::<_, String>(0)?,
                "modelName": (!model.is_empty()).then(|| crate::naming::model_names::consumer_name(&format!("{source}-model:{model}"))),
                "model": model,
                "timestamp": DateTime::<Utc>::from_timestamp_millis(at).map(|at| at.to_rfc3339()),
                "input": input,
                "output": output,
                "cacheRead": read,
                "cacheWrite": write,
                "reasoning": reasoning,
                "total": input + output + read + write + reasoning,
                "own": true,
                "source": source,
                "context": input + write + read,
                "listCost": price.as_ref().map(|price| price.amount),
                "tools": tools_from(row.get(8)?)
            });
            write_currency(&mut call, price.as_ref().map(|price| price.currency.as_str()));
            Ok(call)
        })
        .map_err(|_| "Could not read session calls")?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| "Could not decode session calls")?;
    Ok((total, calls))
}
