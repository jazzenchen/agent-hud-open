//! Loading the ledger's buckets for a statistics query, and the cache that
//! keeps them. A load is kept across the ledger's changes: a change reads
//! again only the stretch from the earliest bucket it wrote, so the year the
//! heatmap shows is not read whole on every change while agents work.
use super::periods::floor;
use super::query::model_id;
use crate::Usage;
use chrono::Utc;
use rusqlite::Connection;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

/// How long a load is followed before it is read whole again. Following
/// finds what the ledger wrote, not what it deleted without writing anything
/// in its place (a log read again shorter).
const KEPT_MS: i64 = 10 * 60_000;
/// How long before the last read a write still counts as new, for a clock
/// set back a little.
const SKEW_MS: i64 = 5_000;
/// A selection that gains or loses more logs than this is read whole.
const MOVED_LOGS: usize = 64;

#[derive(Default)]
pub(crate) struct Cache {
    pub(super) data: Option<Data>,
    pub(super) responses: VecDeque<(String, Value)>,
}

/// The ledger at one revision from `from` on: its buckets and its calls with
/// no model, and its re-cached prompts as far back as a query has needed.
pub(super) struct Data {
    pub(super) revision: u64,
    pub(super) from: i64,
    pub(super) rows: Vec<Bucket>,
    pub(super) models: BTreeMap<String, Model>,
    pub(super) bounds: HashMap<String, (i64, i64)>,
    pub(super) unknown: Vec<(String, String, i64, u64)>,
    /// Prompt tokens sent again because the cache lapsed, by 15-minute bucket:
    /// (bucket, source, model, sent, sent as cache writes), from
    /// `recached_from` on. They are read as far back as a query needs.
    pub(super) recached: Vec<(i64, String, String, u64, u64)>,
    pub(super) recached_from: i64,
    pub(super) kept: Kept,
}

/// What following a load needs: the selected logs it read, when the ledger
/// was read whole, and when it was last read (buckets written from then on
/// are the changes). A load with none is read whole at the next change.
#[derive(Default)]
pub(super) struct Kept {
    paths: HashSet<String>,
    loaded_at: i64,
    read_at: i64,
}

pub(super) struct Bucket {
    pub(super) contribution: String,
    pub(super) source: String,
    pub(super) model: String,
    pub(super) at: i64,
    pub(super) tokens: Usage,
}

#[derive(Clone)]
pub(super) struct Model {
    pub(super) id: String,
    pub(super) source: String,
    pub(super) name: String,
    pub(super) first: i64,
}

pub(super) fn load(
    db: &Connection,
    paths: &[String],
    revision: u64,
    from: i64,
) -> Result<Data, String> {
    let now = Utc::now().timestamp_millis();
    let model_bounds = crate::metering::statistics_models(db, paths)?;
    let (rows, unknown) = crate::metering::statistics_rows(db, paths, from, i64::MAX)?;
    let mut data = Data {
        revision,
        from,
        rows: rows.into_iter().map(Bucket::from).collect(),
        models: BTreeMap::new(),
        bounds: HashMap::new(),
        unknown,
        recached: Vec::new(),
        recached_from: i64::MAX,
        kept: Kept {
            paths: paths.iter().cloned().collect(),
            loaded_at: now,
            read_at: now,
        },
    };
    for (source, name, first, last) in model_bounds {
        data.saw(&source, &name, first, last);
    }
    Ok(data)
}

impl From<crate::metering::StatsBucketRow> for Bucket {
    fn from(row: crate::metering::StatsBucketRow) -> Self {
        Bucket {
            contribution: row.contribution,
            source: row.source,
            model: row.model,
            at: row.at,
            tokens: row.tokens,
        }
    }
}

impl Data {
    /// A model's usage from `first` to `last`: its first bucket and its
    /// source's span reach as far as it does.
    fn saw(&mut self, source: &str, name: &str, first: i64, last: i64) {
        let id = model_id(source, name);
        self.models
            .entry(id.clone())
            .and_modify(|model| model.first = model.first.min(first))
            .or_insert_with(|| Model {
                name: crate::naming::model_names::consumer_name(&id),
                id,
                source: source.to_owned(),
                first,
            });
        self.bounds
            .entry(source.to_owned())
            .and_modify(|b| {
                b.0 = b.0.min(first);
                b.1 = b.1.max(last)
            })
            .or_insert((first, last));
    }

    /// Brings the load to the ledger's `revision`: reads again from the
    /// earliest bucket written since the last read, or held by a log the
    /// selection gained or lost, and keeps what comes before. False when the
    /// load should be read whole instead.
    pub(super) fn follow(
        &mut self,
        db: &Connection,
        paths: &[String],
        revision: u64,
    ) -> Result<bool, String> {
        let now = Utc::now().timestamp_millis();
        let kept = &self.kept;
        if now < kept.loaded_at || now - kept.loaded_at >= KEPT_MS {
            return Ok(false);
        }
        let selected = paths.iter().map(String::as_str).collect::<HashSet<_>>();
        let gained = selected
            .iter()
            .filter(|path| !kept.paths.contains(**path))
            .collect::<Vec<_>>();
        let lost = kept
            .paths
            .iter()
            .map(String::as_str)
            .filter(|path| !selected.contains(path))
            .collect::<HashSet<_>>();
        let moved = gained.len() + lost.len();
        if moved > MOVED_LOGS {
            return Ok(false);
        }
        let mut since = crate::metering::changed_since(db, kept.read_at - SKEW_MS)?;
        for path in gained {
            since = earliest(since, crate::metering::first_bucket(db, path)?);
        }
        let dropped = self
            .rows
            .iter()
            .filter(|row| lost.contains(row.contribution.as_str()))
            .map(|row| row.at)
            .min();
        since = earliest(since, dropped);
        self.revision = revision;
        self.kept.read_at = now;
        if moved > 0 {
            self.kept.paths = paths.iter().cloned().collect();
        }
        let Some(since) = since.map(floor) else {
            return Ok(true);
        };
        if since < self.from {
            return Ok(false);
        }
        let (rows, unknown) = crate::metering::statistics_rows(db, paths, since, i64::MAX)?;
        self.rows.retain(|row| row.at < since);
        self.unknown.retain(|row| row.2 < since);
        for row in &rows {
            self.saw(&row.source, &row.model, row.at, row.at);
        }
        self.rows.extend(rows.into_iter().map(Bucket::from));
        self.unknown.extend(unknown);
        if since <= self.recached_from {
            self.recached.clear();
            self.recached_from = i64::MAX;
        } else {
            self.recached.retain(|row| row.0 < since);
            // Only logs with calls in the stretch are read: seeking into
            // every log for the last quarter hour cost as much as the rest.
            let failed = |_| "Could not read re-cached usage".to_owned();
            let called = crate::metering::called_since(db, since).map_err(failed)?;
            let paths = paths
                .iter()
                .filter(|path| called.contains(path.as_str()))
                .cloned()
                .collect::<Vec<_>>();
            let mut rows =
                crate::metering::recached(db, &paths, since, i64::MAX).map_err(failed)?;
            self.recached.append(&mut rows);
        }
        Ok(true)
    }

    /// Reads the re-cached prompts back to `since`'s quarter hour, where
    /// they are not read yet: only the stretch before those already read.
    pub(super) fn recache(
        &mut self,
        db: &Connection,
        paths: &[String],
        since: i64,
    ) -> Result<(), String> {
        let since = floor(since);
        if since >= self.recached_from {
            return Ok(());
        }
        let mut rows = crate::metering::recached(db, paths, since, self.recached_from)
            .map_err(|_| "Could not read re-cached usage")?;
        rows.append(&mut self.recached);
        self.recached = rows;
        self.recached_from = since;
        Ok(())
    }
}

fn earliest(a: Option<i64>, b: Option<i64>) -> Option<i64> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}
