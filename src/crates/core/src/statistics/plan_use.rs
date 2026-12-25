//! What each priced plan's calls in the range were worth, by the rules of
//! the plan value (`plan_value`): the calls of every client the plan covers,
//! without those the plan does not pay for (`pays_for`), in US dollars, as
//! plan prices are; and whether that is a lower bound.
use super::load::{Bucket, Data};
use super::query::{Context, Query, DAY};
use crate::plan_value::pays_for;
use crate::pricing;
use agent_hud_agents::plans::{self, Catalog};
use serde_json::{json, Value};

struct Plan {
    catalog: &'static Catalog,
    sources: &'static [&'static str],
    tokens: u64,
    pico: i128,
    columns: Vec<i128>,
    /// Some calls have no price, or one in another currency.
    unpriced: bool,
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
    pub(super) fn new(query: &Query, columns: usize) -> Self {
        let asked = |source: &&str| {
            query
                .providers
                .as_ref()
                .is_none_or(|ids| ids.contains(*source))
        };
        Self(
            plans::catalogs()
                .map(|catalog| (catalog, sources(catalog.provider)))
                .filter(|(_, sources)| sources.iter().any(asked))
                .map(|(catalog, sources)| Plan {
                    catalog,
                    sources,
                    tokens: 0,
                    pico: 0,
                    columns: vec![0; columns],
                    unpriced: false,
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
        if tokens == 0 {
            return;
        }
        for plan in &mut self.0 {
            if !plan.sources.contains(&bucket.source.as_str())
                || !pays_for(plan.catalog, &bucket.source, &bucket.model)
            {
                continue;
            }
            plan.tokens += tokens;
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
                json!({"provider":plan.catalog.provider,"tokens":plan.tokens,"usd":plan.pico as f64/1e12,
                    "series":series,"unpriced":plan.unpriced})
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
    }
}
