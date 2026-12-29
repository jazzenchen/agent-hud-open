//! What a log's calls cost: at the list prices, at an account's own prices.

use super::{unsigned, usage};
use crate::{pricing, Usage};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;

/// The currencies a price can be in, the one unnamed money is in first.
pub(crate) const CURRENCIES: [&str; 2] = ["USD", "CNY"];

/// What the calls priced in one currency cost, in its pico units, and the
/// tokens they used.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub(crate) struct Priced {
    pub pico: i128,
    pub tokens: u64,
}

/// What calls would cost at list prices, each in the currency its API is
/// priced in (the catalog's dollars; a relay's or the owner's own price may be
/// in yuan), and how many tokens the calls with no list price used. Nothing
/// is converted, and no two currencies are ever added.
///
/// One currency is shown (`shown`): that of the API the calls went through.
/// Where they went through APIs priced in both, it is the one that priced the
/// more tokens, and the other is told apart (`other`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub(crate) struct ListCost {
    /// By currency, as `CURRENCIES` lists them; None where none was priced.
    pub priced: [Option<Priced>; 2],
    /// The tokens of the calls with no list price.
    pub unpriced_tokens: u64,
}

impl ListCost {
    /// Adds calls that used `tokens` and cost `cost` together.
    pub fn add(&mut self, cost: Option<&pricing::ModelCost>, tokens: u64) {
        let at = cost.and_then(|cost| Some((currency_index(&cost.currency)?, cost.amount_pico)));
        match at {
            Some((index, pico)) => {
                let sum = self.priced[index].get_or_insert_default();
                sum.pico += pico;
                sum.tokens += tokens;
            }
            None => self.unpriced_tokens += tokens,
        }
    }

    pub fn merge(&mut self, other: &Self) {
        for (sum, part) in self.priced.iter_mut().zip(other.priced) {
            if let Some(part) = part {
                let sum = sum.get_or_insert_default();
                sum.pico += part.pico;
                sum.tokens += part.tokens;
            }
        }
        self.unpriced_tokens += other.unpriced_tokens;
    }

    /// The currency shown and the amount in it; None when no call has a
    /// price. Free calls (a model on this computer) are in no currency's way.
    pub fn shown(&self) -> Option<(&'static str, i128)> {
        self.shown_index()
            .map(|index| (CURRENCIES[index], self.priced[index].unwrap().pico))
    }

    /// What the calls priced in `currency` cost.
    pub fn amount(&self, currency: &str) -> Option<i128> {
        self.priced[currency_index(currency)?].map(|priced| priced.pico)
    }

    fn shown_index(&self) -> Option<usize> {
        let [dollars, yuan] = self.priced;
        match (dollars, yuan) {
            (None, None) => None,
            (Some(_), None) => Some(0),
            (None, Some(_)) => Some(1),
            (Some(dollars), Some(yuan)) if dollars.pico > 0 && yuan.pico > 0 => {
                Some(usize::from(yuan.tokens > dollars.tokens))
            }
            (Some(_), Some(yuan)) => Some(usize::from(yuan.pico > 0)),
        }
    }

    /// What the calls priced in the currency not shown cost, where any did.
    pub fn other(&self) -> Option<(&'static str, i128)> {
        let other = 1 - self.shown_index()?;
        self.priced[other]
            .filter(|priced| priced.pico > 0)
            .map(|priced| (CURRENCIES[other], priced.pico))
    }

    /// The whole cost in its one currency; None when a call has no list
    /// price or another currency's, or there was none.
    pub fn complete(&self) -> Option<(&'static str, i128)> {
        self.shown()
            .filter(|_| self.unpriced_tokens == 0 && self.other().is_none())
    }

    /// The whole cost where it is in US dollars, the one unit a phone's turn
    /// has.
    pub fn complete_usd(&self) -> Option<i128> {
        self.complete()
            .filter(|(currency, _)| *currency == CURRENCIES[0])
            .map(|(_, pico)| pico)
    }

    /// Writes the cost into `row`: the whole one under `whole`, `pricedCost`
    /// and `unpricedTokens`, with `currency` where that is not US dollars and
    /// `otherCost` where some calls were priced in the other currency.
    pub fn write(&self, row: &mut Value, whole: &str) {
        let amount = |pico: i128| pico as f64 / 1e12;
        row[whole] = json!(self.complete().map(|(_, pico)| amount(pico)));
        row["pricedCost"] = json!(self.shown().map(|(_, pico)| amount(pico)));
        row["unpricedTokens"] = json!(self.unpriced_tokens);
        write_currency(row, self.shown().map(|(currency, _)| currency));
        match self.other() {
            Some((currency, pico)) => {
                row["otherCost"] = json!({"amount": amount(pico), "currency": currency});
            }
            None => {
                row.as_object_mut().map(|row| row.remove("otherCost"));
            }
        }
    }

    /// The cost a row already carries, as `write` wrote it.
    pub fn read(row: &Value) -> Self {
        let mut cost = Self {
            unpriced_tokens: row["unpricedTokens"].as_u64().unwrap_or(0),
            ..Self::default()
        };
        let pico = |amount: f64| (amount * 1e12).round() as i128;
        let whole = row["cost"].as_f64();
        if whole.is_some() {
            cost.unpriced_tokens = 0;
        }
        if let Some(amount) = whole.or(row["pricedCost"].as_f64()) {
            let index = row["currency"].as_str().and_then(currency_index);
            let tokens = row["tokens"].as_u64().unwrap_or(0);
            cost.priced[index.unwrap_or(0)] = Some(Priced {
                pico: pico(amount),
                tokens: tokens.saturating_sub(cost.unpriced_tokens),
            });
        }
        let other = &row["otherCost"];
        if let Some((index, amount)) = other["currency"]
            .as_str()
            .and_then(currency_index)
            .zip(other["amount"].as_f64())
        {
            // How many tokens it priced is not on the row: fewer than shown.
            cost.priced[index] = Some(Priced {
                pico: pico(amount),
                tokens: 0,
            });
        }
        cost
    }
}

fn currency_index(currency: &str) -> Option<usize> {
    CURRENCIES.iter().position(|known| *known == currency)
}

/// Names the currency of the money on `row`, unless it is US dollars.
pub(crate) fn write_currency(row: &mut Value, currency: Option<&str>) {
    match currency.filter(|currency| *currency != CURRENCIES[0]) {
        Some(currency) => row["currency"] = json!(currency),
        None => {
            row.as_object_mut().map(|row| row.remove("currency"));
        }
    }
}

/// What a log's calls would cost at the vendors' API list prices: the
/// list of each API's own platform at off-peak rates, each call in the currency it is
/// priced in and on the
/// tier its prompt reaches (agent-hud-native-open `ListPricing`). A call with
/// no list price leaves the others priced; None when the log has no calls.
/// The second value reports whether a subscription route supplied a price
/// that must be confirmed again by the next process.
pub(crate) fn list_cost(db: &Connection, path: &str) -> rusqlite::Result<(Option<ListCost>, bool)> {
    let models = {
        let mut statement = db.prepare_cached(
            "SELECT DISTINCT source, model FROM usage_meter_event WHERE contribution=?1",
        )?;
        let rows = statement.query_map(params![path], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        rows.collect::<rusqlite::Result<Vec<_>>>()?
    };
    if models.is_empty() {
        return Ok((None, false));
    }
    let subscription = models.iter().any(|(source, model)| {
        model
            .split_once('#')
            .is_some_and(|(_, route)| pricing::is_subscription_route(source, route))
    });
    let mut cost = ListCost::default();
    // `+model`: the partial index on calls with no model makes SQLite prepare a
    // statement again whenever the value bound to `model` changes.
    for (source, model) in models {
        let Some(starts) = pricing::tier_starts(&source, &model) else {
            let tokens: i64 = db
                .prepare_cached(
                    "SELECT COALESCE(SUM(input+output+cache_read+cache_write+reasoning),0)
                     FROM usage_meter_event WHERE contribution=?1 AND source=?2 AND +model=?3",
                )?
                .query_row(params![path, source, model], |row| row.get(0))?;
            cost.unpriced_tokens += tokens as u64;
            continue;
        };
        // The tier a call is on: the last start its prompt reaches, -1 for the base rates.
        let tier = starts
            .iter()
            .enumerate()
            .rev()
            .map(|(index, from)| format!("WHEN input+cache_write+cache_read>={from} THEN {index} "))
            .collect::<String>();
        let tier = if tier.is_empty() {
            "-1".to_owned()
        } else {
            format!("CASE {tier}ELSE -1 END")
        };
        let mut statement = db.prepare_cached(&format!(
            "SELECT {tier} AS tier, SUM(input), SUM(output), SUM(cache_read), SUM(cache_write), SUM(reasoning)
             FROM usage_meter_event WHERE contribution=?1 AND source=?2 AND +model=?3 GROUP BY tier"
        ))?;
        let mut rows = statement.query(params![path, source, model])?;
        while let Some(row) = rows.next()? {
            let tier = usize::try_from(row.get::<_, i64>(0)?).ok();
            let used = usage(row, 1)?;
            let tokens = price_tokens(used);
            let priced = pricing::cost_in_tier(&source, &model, &tokens, tier);
            cost.add(priced.as_ref(), used.total());
        }
    }
    Ok((Some(cost), subscription))
}

/// The logs with calls to a model `wanted` takes, given its client and name.
pub(crate) fn contributions_of(
    db: &Connection,
    wanted: impl Fn(&str, &str) -> bool,
) -> rusqlite::Result<BTreeSet<String>> {
    let models = db
        .prepare_cached("SELECT source, model FROM usage_meter_model_context")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<Vec<(String, String)>>>()?;
    let wanted = models
        .iter()
        .filter(|(source, model)| wanted(source, model))
        .collect::<Vec<_>>();
    if wanted.is_empty() {
        return Ok(BTreeSet::new());
    }
    // One pass over the calls, whatever the number of models.
    db.prepare_cached(
        "SELECT DISTINCT contribution FROM usage_meter_event WHERE (source, model) IN
         (SELECT value->>0, value->>1 FROM json_each(?1))",
    )?
    .query_map(params![json!(wanted).to_string()], |row| row.get(0))?
    .collect()
}

/// The largest prompt `model`, used through `source`, was seen with.
pub(crate) fn largest_context(
    db: &Connection,
    source: &str,
    model: &str,
) -> rusqlite::Result<Option<u64>> {
    let mut statement = db.prepare_cached(
        "SELECT largest FROM usage_meter_model_context WHERE source=?1 AND model=?2",
    )?;
    let mut rows = statement.query(params![source, model])?;
    rows.next()?.map(|row| unsigned(row, 0)).transpose()
}

/// What one call would cost at its API's platform's list price, off-peak, on
/// the tier its prompt reaches, in the currency it is priced in
/// (agent-hud-native-open `ModelCatalog.cost(agentId:kinds:)`).
pub(crate) fn call_list_cost(source: &str, model: &str, used: Usage) -> Option<pricing::ModelCost> {
    let starts = pricing::tier_starts(source, model)?;
    let tier = pricing::tier_of(&starts, used.input + used.write + used.read);
    pricing::cost_in_tier(source, model, &price_tokens(used), tier)
        .filter(|cost| currency_index(&cost.currency).is_some())
}

/// A ledger row's tokens as the price list counts them: input with cache
/// writes, output with reasoning.
pub(crate) fn price_tokens(used: Usage) -> pricing::PriceTokens {
    pricing::PriceTokens {
        tokens_in: used.input + used.write,
        tokens_out: used.output + used.reasoning,
        cache_read: used.read,
        cache_write: used.write,
        reasoning: used.reasoning,
    }
}

/// What a DeepSeek log's calls cost at the account's own prices
/// (agent-hud-native-open `UsageLedger.contributionCosts`): each call at its tier and
/// at DeepSeek's peak rates when made in Beijing working hours, in pico US
/// dollars on the international list and pico yuan on the China list. A
/// currency is None when a call has no price in it; None for a log of
/// another client or without calls.
pub(crate) fn account_cost(
    db: &Connection,
    path: &str,
    source: &str,
) -> rusqlite::Result<Option<[Option<i128>; 2]>> {
    if source != "deepseek" {
        return Ok(None);
    }
    let mut statement = db.prepare_cached(
        "SELECT model,at_ms,input,output,cache_read,cache_write,reasoning FROM usage_meter_event WHERE contribution=?1",
    )?;
    let mut rows = statement.query(params![path])?;
    let mut totals = [Some(0i128), Some(0i128)];
    let mut any = false;
    while let Some(row) = rows.next()? {
        any = true;
        let model: String = row.get(0)?;
        let at: i64 = row.get(1)?;
        let tokens = price_tokens(usage(row, 2)?);
        for (total, region) in totals
            .iter_mut()
            .zip([pricing::Region::International, pricing::Region::China])
        {
            let cost = pricing::cost_at(source, &model, &tokens, true, region, Some(at))
                .filter(|cost| cost.currency == region.currency());
            *total = total
                .zip(cost)
                .map(|(total, cost)| total + cost.amount_pico);
        }
    }
    Ok(any.then_some(totals))
}
