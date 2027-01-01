//! On-demand public statistics. The canonical accounting interval is the set of
//! overlapping 15-minute ledger buckets (ChartData/UsagePeriods), never the UI
//! session tail or a session's lifetime total.
mod activity;
mod build;
mod coverage;
mod load;
mod periods;
mod plan_use;
mod query;
use build::build;
use coverage::{refresh_times, unavailable};
pub(crate) use load::Cache;
use load::{load, Data};
pub(crate) use periods::{day_start, local_date};
use periods::{floor, overlaps};
pub(crate) use query::model_id;
use query::{Context, Query, COMPARED_DAYS, DAY, MAX_DAYS};

use crate::{pricing, AgentHudCore};
use chrono::Utc;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    path::Path,
};

/// The statistics window's cache, and the revision that moves whenever the
/// usage it is drawn from changes.
#[derive(Default)]
pub(crate) struct State {
    pub(crate) cache: Cache,
    pub(crate) revision: u64,
    /// When the snapshot last read the usage the statistics are drawn from.
    pub(crate) observed_at: Option<i64>,
}

impl AgentHudCore {
    pub(crate) fn statistics(&mut self, params: Value) -> Result<Value, String> {
        let query = Query::parse(&params)?;
        self.ensure_usage_projection();
        let revision = self.statistics.revision;
        let projection = self.usage_projection.as_ref().unwrap();
        let paths = projection
            .selected
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect::<Vec<_>>();
        let mut available = self
            .discovery
            .iter()
            .filter(|p| p.installed || p.configured || p.usage)
            .filter(|p| self.agent_on(&p.id))
            .map(|p| p.id.clone())
            .collect::<BTreeSet<_>>();
        available.extend(
            projection
                .observed_providers
                .iter()
                .filter(|id| self.agent_on(id))
                .cloned(),
        );
        available.extend(
            self.accounts
                .providers
                .iter()
                .filter(|(id, state)| state["status"] == "ready" && self.agent_on(id))
                .map(|(id, _)| id.clone()),
        );
        let pending = self
            .reads
            .pending
            .iter()
            .filter_map(|path| {
                let file = self.reads.listing.files.get(path)?;
                if file.source == "codex-index" || !self.agent_on(file.source) {
                    return None;
                }
                Some((file.source.to_owned(), self.pending_meter_bound(path, file)))
            })
            .collect();
        let context = Context {
            pending,
            available,
            observed: self.statistics.observed_at,
            storage: self.storage_issue.clone(),
            revision,
            regions: self.price_regions.clone(),
            custom_plan_providers: crate::plan_value::custom_plan_providers(
                &self.settings,
                &self.accounts.accounts,
            ),
        };
        let mut cache = std::mem::take(&mut self.statistics.cache);
        let result = (|| {
            let Some(db) = self.database.as_ref() else {
                return unavailable(&query, &context);
            };
            // The recent periods need the last 30 days; a range up to a
            // quarter long also needs the stretch before it, to compare.
            let length = query.to - query.from;
            let before = if length <= COMPARED_DAYS * DAY {
                query.from - length
            } else {
                query.from
            };
            let from = floor(before.min(query.to - 30 * DAY));
            // One load a revision serves the page's range and the
            // heatmap's year, and every filter: it reaches back a year at
            // least, and on to the latest bucket.
            // A change in the ledger reads again only the stretch it wrote;
            // the rest of the load, the heatmap's year, is kept.
            if let Some(data) = cache.data.as_mut().filter(|data| data.revision != revision) {
                cache.responses.clear();
                if !matches!(data.follow(db, &paths, revision), Ok(true)) {
                    cache.data = None;
                }
            }
            if cache.data.as_ref().is_none_or(|data| data.from > from) {
                let year = floor(Utc::now().timestamp_millis() - MAX_DAYS * DAY);
                cache.data = None;
                cache.data = Some(load(db, &paths, revision, from.min(year))?);
            }
            let key = format!(
                "{}:{}:{}",
                query.key(),
                serde_json::to_string(&context.available).unwrap(),
                serde_json::to_string(&context.custom_plan_providers).unwrap()
            );
            let data = cache.data.as_mut().unwrap();
            if let Some((_, value)) = cache.responses.iter().find(|(saved, _)| saved == &key) {
                let mut value = value.clone();
                refresh_times(&mut value, &query, data, &context);
                return Ok(value);
            }
            // Re-cached prompts are read only as far back as this query
            // needs; a longer one reads the rest.
            data.recache(db, &paths, query.from)?;
            let data = &*data;
            let mut response = build(
                &query,
                data,
                &context,
                |path| {
                    let log = self.logs.get(Path::new(path))?;
                    let mut session = log.session(Utc::now().timestamp_millis(), None);
                    if let Some(title) = projection.titles.get(&log.id) {
                        session["title"] = json!(title);
                    }
                    Some(session)
                },
                |path| {
                    // A sub-agent's log counts toward the session it works for.
                    let log = self.logs.get(Path::new(path))?;
                    Some(log.live.parent_id.clone().unwrap_or_else(|| log.id.clone()))
                },
                |path| {
                    projection
                        .earlier
                        .get(Path::new(path))
                        .map(|newest| newest.to_string_lossy().into_owned())
                },
            )?;
            if let Some(trae) = response["providers"]
                .as_array_mut()
                .and_then(|items| items.iter_mut().find(|p| p["id"] == "trae-cn"))
            {
                // Count each native turn once, including only the same selected
                // contributions, 15-minute buckets and models as the token view.
                // Credits belong to a turn as a whole, regardless of token kind.
                if let Ok(meter) = turn_meter(db, &query, &paths) {
                    trae["turnMeter"] = meter;
                }
            }
            refresh_times(&mut response, &query, data, &context);
            if cache.responses.len() == 8 {
                cache.responses.pop_front();
            }
            cache.responses.push_back((key, response.clone()));
            Ok(response)
        })();
        self.statistics.cache = cache;
        result
    }
}

/// Where a client's price went.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Spent {
    /// The share of it spent reading context back from the cache; None when
    /// no model has a price.
    read_share: Option<f64>,
    /// What sending context again cost, in pico units of the currency the
    /// client's API is priced in; None when nothing was sent again.
    recached: Option<(&'static str, i128)>,
}

fn turn_meter(
    db: &rusqlite::Connection,
    query: &Query,
    paths: &[String],
) -> rusqlite::Result<Value> {
    let mut stmt = db.prepare_cached(
        "SELECT e.model, count(*), count(x.credits), sum(x.credits), sum(x.state='running'),sum(x.state='unconfirmed')
         FROM usage_meter_event e LEFT JOIN usage_meter_extra x
           ON x.contribution=e.contribution AND x.event_key=e.event_key
         WHERE e.source='trae-cn' AND e.at_ms>=?1 AND e.at_ms<?2
           AND e.contribution IN (SELECT value FROM json_each(?3))
         GROUP BY e.model",
    )?;
    let mut rows = stmt.query(rusqlite::params![
        floor(query.from),
        periods::ceil(query.to),
        json!(paths).to_string()
    ])?;
    let mut unconfirmed = 0i64;
    let (mut turns, mut known, mut credits, mut running) = (0i64, 0i64, 0f64, 0i64);
    let mut models = BTreeMap::<String, i64>::new();
    while let Some(row) = rows.next()? {
        let model = row.get::<_, String>(0)?;
        if query.keeps("trae-cn", &model) {
            let n = row.get::<_, i64>(1)?;
            *models.entry(model_id("trae-cn", &model)).or_default() += n;
            turns += n;
            known += row.get::<_, i64>(2)?;
            credits += row.get::<_, Option<f64>>(3)?.unwrap_or(0.);
            running += row.get::<_, Option<i64>>(4)?.unwrap_or(0);
            unconfirmed += row.get::<_, Option<i64>>(5)?.unwrap_or(0);
        }
    }
    Ok(
        json!({"turns":turns, "models":models, "known":known,"running":running,"unconfirmed":unconfirmed,
        "credits": (known > 0).then_some((credits * 10_000.).round()/10_000.)}),
    )
}

/// What each client spent of its price on reading context back from the
/// cache, and on sending context again after the cache lapsed or the model
/// changed (agent-hud-native-open `AgentUsage.cacheReadShare` and `recachedCost`):
/// each API's own platform's list at its base rates, in the query's interval,
/// every token kind counted. A client whose models are priced in two currencies is
/// read in the one that priced the more tokens, as its sessions are
/// (`metering::ListCost`).
fn spending(query: &Query, data: &Data, regions: &pricing::PriceRegions) -> HashMap<String, Spent> {
    let list = |source: &str, model: &str, tokens: &pricing::PriceTokens| {
        pricing::cost_at(
            source,
            model,
            tokens,
            false,
            regions.region(source, model),
            None,
        )
    };
    let mut models = BTreeMap::<(&str, &str), crate::Usage>::new();
    for bucket in data.rows.iter().filter(|bucket| {
        query.keeps(&bucket.source, &bucket.model) && overlaps(bucket.at, query.from, query.to)
    }) {
        models
            .entry((&bucket.source, &bucket.model))
            .or_default()
            .add(bucket.tokens);
    }
    // All of it, the reading back, and the sending again, by client.
    let mut sums = HashMap::<String, [crate::metering::ListCost; 3]>::new();
    for ((source, model), used) in models {
        let all = crate::metering::price_tokens(used);
        let read = pricing::PriceTokens {
            cache_read: used.read,
            ..Default::default()
        };
        if let (Some(all), Some(read)) = (list(source, model, &all), list(source, model, &read)) {
            let sum = sums.entry(source.to_owned()).or_default();
            sum[0].add(Some(&all), used.total());
            sum[1].add(Some(&read), used.total());
        }
    }
    for (at, source, model, sent, written) in &data.recached {
        if !query.keeps(source, model) || !overlaps(*at, query.from, query.to) {
            continue;
        }
        let tokens = pricing::PriceTokens {
            tokens_in: *sent,
            cache_write: *written,
            ..Default::default()
        };
        if let Some(cost) = list(source, model, &tokens) {
            sums.entry(source.clone()).or_default()[2].add(Some(&cost), *sent);
        }
    }
    sums.into_iter()
        .map(|(source, [all, read, again])| {
            let shown = all.shown();
            let read_share = shown
                .filter(|(_, all)| *all > 0)
                .and_then(|(currency, all)| Some(read.amount(currency)? as f64 / all as f64));
            let recached = match shown {
                Some((currency, _)) => again.amount(currency).map(|pico| (currency, pico)),
                None => again.shown(),
            };
            (
                source,
                Spent {
                    read_share,
                    recached,
                },
            )
        })
        .collect()
}

#[cfg(test)]
mod tests;
