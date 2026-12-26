//! What each priced plan's calls in the range were worth, by the rules of
//! the plan value (`plan_value`): the calls of every client the plan covers,
//! without those the plan does not pay for (`pays_for`), by currency, and
//! whether that is a lower bound.
use super::load::{Bucket, Data};
use super::query::{Context, Query, DAY};
use crate::plan_value::pays_for;
use crate::pricing;
use agent_hud_agents::plans::{self, Catalog};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

struct Plan {
    provider: String,
    catalog: Option<&'static Catalog>,
    sources: &'static [&'static str],
    tokens: u64,
    pico: i128,
    columns: Vec<i128>,
    amounts: BTreeMap<String, i128>,
    series_by_currency: BTreeMap<String, Vec<i128>>,
    /// Some calls have no price in US dollars.
    unpriced: bool,
    /// Some calls have no price in any currency.
    unpriced_any: bool,
}

/// The plans that cover a client the query asks for.
pub(super) struct PlanUse(Vec<Plan>);

/// The clients whose calls `provider`'s plan pays for.
fn sources(provider: &str) -> &'static [&'static str] {
    agent_hud_agents::account_provider(provider)
        .map(|reader| reader.sources())
        .unwrap_or_default()
}

impl PlanUse {
    pub(super) fn new(query: &Query, custom_providers: &BTreeSet<String>, columns: usize) -> Self {
        let asked = |source: &&str| {
            query
                .providers
                .as_ref()
                .is_none_or(|ids| ids.contains(*source))
        };
        let mut seen = BTreeSet::new();
        let mut providers = Vec::new();
        for catalog in plans::catalogs() {
            if seen.insert(catalog.provider.to_owned()) {
                providers.push(catalog.provider.to_owned());
            }
        }
        for provider in custom_providers {
            if seen.insert(provider.clone()) {
                providers.push(provider.clone());
            }
        }
        Self(
            providers
                .into_iter()
                .map(|provider| {
                    let catalog = plans::catalog(&provider);
                    let sources = sources(&provider);
                    (provider, catalog, sources)
                })
                .filter(|(_, _, sources)| sources.iter().any(asked))
                .map(|(provider, catalog, sources)| Plan {
                    provider,
                    catalog,
                    sources,
                    tokens: 0,
                    pico: 0,
                    columns: vec![0; columns],
                    amounts: BTreeMap::new(),
                    series_by_currency: BTreeMap::new(),
                    unpriced: false,
                    unpriced_any: false,
                })
                .collect(),
        )
    }

    /// A bucket in the range, in `column`: its priced tokens and their price.
    pub(super) fn add(
        &mut self,
        column: usize,
        bucket: &Bucket,
        tokens: u64,
        cost: Option<&pricing::ModelCost>,
    ) {
        if tokens == 0 || !pricing::counts_toward_plan(&bucket.source, &bucket.model) {
            return;
        }
        for plan in &mut self.0 {
            if !plan.sources.contains(&bucket.source.as_str())
                || !pays_for(plan.catalog, &bucket.source, &bucket.model)
            {
                continue;
            }
            plan.tokens += tokens;
            if let Some(cost) = cost {
                *plan.amounts.entry(cost.currency.clone()).or_default() += cost.amount_pico;
                let len = plan.columns.len();
                let by_currency = plan
                    .series_by_currency
                    .entry(cost.currency.clone())
                    .or_insert_with(|| vec![0; len]);
                by_currency[column] += cost.amount_pico;
            } else {
                plan.unpriced_any = true;
            }
            match cost.filter(|cost| cost.currency == "USD") {
                Some(cost) => {
                    plan.pico += cost.amount_pico;
                    plan.columns[column] += cost.amount_pico;
                }
                None => plan.unpriced = true,
            }
        }
    }

    pub(super) fn json(&self, query: &Query, data: &Data, ctx: &Context) -> Value {
        let mut rows = self
            .0
            .iter()
            .map(|plan| {
                let series = plan
                    .columns
                    .iter()
                    .map(|pico| *pico as f64 / 1e12)
                    .collect::<Vec<_>>();
                let amounts = plan
                    .amounts
                    .iter()
                    .map(|(currency, pico)| (currency.clone(), *pico as f64 / 1e12))
                    .collect::<BTreeMap<_, _>>();
                let series_by_currency = plan
                    .series_by_currency
                    .iter()
                    .map(|(currency, values)| {
                        (
                            currency.clone(),
                            values
                                .iter()
                                .map(|pico| *pico as f64 / 1e12)
                                .collect::<Vec<_>>(),
                        )
                    })
                    .collect::<BTreeMap<_, _>>();
                json!({"provider":plan.provider,"tokens":plan.tokens,"usd":plan.pico as f64/1e12,
                    "series":series,"amounts":amounts,"seriesByCurrency":series_by_currency,"unpriced":plan.unpriced,"unpricedAny":plan.unpriced_any})
            })
            .collect();
        mark_partial(&mut rows, query, data, ctx);
        rows
    }
}

/// Marks each plan's worth as a lower bound (`partial`): some calls are
/// unpriced, its clients' logs are still read, or the ledger begins more than
/// a day inside the range, while the plan is priced for all of it.
pub(super) fn mark_partial(rows: &mut Value, query: &Query, data: &Data, ctx: &Context) {
    let begins_inside = data
        .bounds
        .values()
        .map(|(first, _)| *first)
        .min()
        .is_some_and(|first| first > query.from + DAY);
    for row in rows.as_array_mut().into_iter().flatten() {
        let sources = sources(row["provider"].as_str().unwrap_or_default());
        let reading = ctx.pending.iter().any(|(source, latest)| {
            sources.contains(&source.as_str()) && latest.is_none_or(|at| at >= query.from)
        });
        row["partial"] = json!(row["unpriced"] == true || reading || begins_inside);
        let base_partial = row["unpricedAny"] == true || reading || begins_inside;
        if let Some(amounts) = row["amounts"].as_object() {
            let mut by_currency = serde_json::Map::new();
            for currency in amounts.keys() {
                let other_currency = amounts.keys().any(|other| other != currency);
                by_currency.insert(currency.clone(), json!(base_partial || other_currency));
            }
            row["partialByCurrency"] = Value::Object(by_currency);
        }
    }
}
