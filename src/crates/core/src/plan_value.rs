//! What each signed-in account's subscription is worth at API list prices,
//! for the Statistics window: its tier in the provider's catalog
//! (`agents::plans`), the provider's calls on this Mac over the last 30
//! days at list prices, that as a multiple of the tier's monthly price, and,
//! only where the quota readings plainly show it, a tier that fits better.
//! An account on the provider's free tier is marked free, with no multiple.
//! The rules are the same for every provider; the catalogs hold each one's
//! facts. Models the page's filter hides (`hiddenModels`, ids as the
//! statistics name them) are left out of the value.
use super::*;
use crate::l10n::tr;
use crate::naming::model_names::{consumer_name, vendor_name};
use crate::statistics::model_id;
use agent_hud_agents::plans::{self, Catalog, Plan};
use rusqlite::params;
use std::collections::BTreeSet;

mod advice;

use advice::advise;

const DAY_MS: i64 = 86_400_000;
/// How far back the value reaches.
const VALUE_MS: i64 = 30 * DAY_MS;
/// The shortest window whose cycles advice reads.
const LONG_MS: i64 = DAY_MS;

/// A reported plan as catalogs spell it: lower case, `+` as `plus`, only
/// ASCII letters and digits (`max_20x` → `max20x`, `Pro+` → `proplus`).
/// None when nothing is left.
pub(crate) fn normalized(plan: &str) -> Option<String> {
    let key = plan
        .to_lowercase()
        .replace('+', "plus")
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>();
    (!key.is_empty()).then_some(key)
}

/// The catalog tier a provider's reported plan names, if it names one.
pub(crate) fn tier(provider: &str, reported: &str) -> Option<&'static Plan> {
    let key = normalized(reported)?;
    plans::catalog(provider)?
        .plans
        .iter()
        .find(|plan| plan.spellings.contains(&key.as_str()))
}

/// Whether a provider's reported plan is its free tier.
pub(crate) fn free(provider: &str, reported: &str) -> bool {
    normalized(reported).is_some_and(|key| {
        plans::catalog(provider).is_some_and(|catalog| catalog.free.contains(&key.as_str()))
    })
}

/// The name a quota reading's plan is kept under: the catalog tier's id,
/// else the reported plan normalised.
pub(crate) fn plan_key(provider: &str, reported: &str) -> Option<String> {
    tier(provider, reported)
        .map(|plan| plan.id.to_owned())
        .or_else(|| normalized(reported))
}

/// Whether `catalog`'s plans pay for the calls a client they cover made to
/// `model`: not those through a third-party route (what follows `#`, unless
/// routed to the vendor's own subscription endpoint), nor, for plans that
/// sell one vendor's models, those to a model the price catalog lists under
/// another vendor (Claude Code on DeepSeek's own API). A model the price
/// catalog does not know counts.
pub(crate) fn pays_for(catalog: Option<&Catalog>, source: &str, model: &str) -> bool {
    pricing::counts_toward_plan(source, model)
        && catalog.and_then(|c| c.vendor).is_none_or(|vendor| {
            let base = model.split('#').next().unwrap_or(model);
            pricing::model_for(&format!("{source}-model:{base}"))
                .is_none_or(|listed| listed.vendor == vendor)
        })
}

fn plan_json(plan: &Plan) -> Value {
    json!({"id":plan.id,"name":plan.name,"monthlyUSD":plan.monthly_usd,"multiple":plan.multiple,"shortMultiple":plan.short_multiple})
}

/// The owner's custom monthly price for an account (checked by account id
/// first, then by provider id), from `settings.customPlanPrices`.
pub(crate) fn custom_plan_price(
    settings: &Value,
    account_id: Option<&str>,
    provider: &str,
) -> Option<(String, f64)> {
    let prices = settings["customPlanPrices"].as_object()?;
    let entry = account_id
        .filter(|id| !id.is_empty())
        .and_then(|id| prices.get(id))
        .or_else(|| prices.get(provider))?;
    let currency = match entry["currency"].as_str() {
        Some(currency @ ("USD" | "CNY")) => currency,
        _ => return None,
    };
    let monthly = entry["monthly"]
        .as_f64()
        .filter(|v| v.is_finite() && *v >= 0.0)?;
    Some((currency.to_owned(), monthly))
}

/// Every provider that has a custom monthly price on itself or one of its
/// accounts, so statistics also tracks its range plan use.
pub(crate) fn custom_plan_providers(settings: &Value, accounts: &[Value]) -> BTreeSet<String> {
    let mut providers = BTreeSet::new();
    let Some(prices) = settings["customPlanPrices"].as_object() else {
        return providers;
    };
    for key in prices.keys() {
        if agent_hud_agents::account_provider(key).is_some() {
            providers.insert(key.clone());
        }
    }
    for account in accounts {
        let Some(provider) = account["provider"].as_str() else {
            continue;
        };
        if account["id"]
            .as_str()
            .is_some_and(|id| prices.contains_key(id))
        {
            providers.insert(provider.to_owned());
        }
    }
    providers
}

struct EffectivePrice {
    monthly_price: Value,
    custom_price: Value,
    free: bool,
    currency: String,
    monthly: Option<f64>,
}

fn effective_price(
    custom: Option<(String, f64)>,
    plan: Option<&Plan>,
    is_free: bool,
) -> EffectivePrice {
    if let Some((currency, monthly)) = custom {
        EffectivePrice {
            monthly_price: json!({"currency": currency, "amount": monthly, "origin": "custom"}),
            custom_price: json!({"currency": currency, "monthly": monthly}),
            free: monthly == 0.0,
            currency,
            monthly: (monthly > 0.0).then_some(monthly),
        }
    } else if let Some(plan) = plan {
        EffectivePrice {
            monthly_price: json!({"currency": "USD", "amount": plan.monthly_usd, "origin": "catalog"}),
            custom_price: Value::Null,
            free: false,
            currency: "USD".to_owned(),
            monthly: Some(plan.monthly_usd),
        }
    } else {
        EffectivePrice {
            monthly_price: Value::Null,
            custom_price: Value::Null,
            free: is_free,
            currency: "USD".to_owned(),
            monthly: None,
        }
    }
}

/// A completed cycle of a window: its highest reading, whether its last
/// reading came close enough to its end to be its peak, and whether every
/// reading in it was taken under the plan asked about.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Cycle {
    peak: f64,
    ends_known: bool,
    same_plan: bool,
}

impl AgentHudCore {
    /// Every signed-in subscription account shown on Settings → Prices, plus
    /// any standalone provider override saved in `customPlanPrices`.
    pub(crate) fn plan_price_rows(&self) -> Vec<Value> {
        let mut rows = Vec::new();
        let mut seen_keys = BTreeSet::new();
        let providers = custom_plan_providers(&self.settings, &self.accounts.accounts);
        for account in self
            .accounts
            .accounts
            .iter()
            .filter(|account| self.shown(account, "provider"))
            .filter(|account| !crate::accounts::external_quota(account))
        {
            let provider = account["provider"].as_str().unwrap_or_default();
            if provider.is_empty() {
                continue;
            }
            let account_id = account["id"].as_str().filter(|id| !id.is_empty());
            let custom = custom_plan_price(&self.settings, account_id, provider);
            let has_plan = account["plan"]
                .as_str()
                .is_some_and(|label| !label.trim().is_empty());
            let has_quota = account_id.is_some_and(|id| {
                self.accounts
                    .quotas
                    .iter()
                    .any(|row| row["accountId"].as_str() == Some(id))
            });
            let has_plan_service = account_id.is_some_and(|id| {
                self.accounts
                    .services
                    .iter()
                    .any(|row| row["accountId"].as_str() == Some(id) && row["product"] != "relay")
            });
            if plans::catalog(provider).is_none()
                && !providers.contains(provider)
                && !has_plan
                && !has_quota
                && !has_plan_service
            {
                continue;
            }
            let plan = account["plan"]
                .as_str()
                .and_then(|reported| tier(provider, reported));
            let is_free = account["plan"]
                .as_str()
                .is_some_and(|reported| free(provider, reported));
            let price = effective_price(custom, plan, is_free);
            let heading = self.account_heading(account);
            let id = account_id.unwrap_or(provider);
            seen_keys.insert(id.to_owned());
            rows.push(json!({
                "id": id,
                "provider": provider,
                "providerName": vendor_name(provider),
                "name": heading["name"],
                "planLabel": plan.map(|p| json!(p.name)).unwrap_or_else(|| heading["planLabel"].clone()),
                "free": price.free,
                "monthlyPrice": price.monthly_price,
                "custom": price.custom_price,
            }));
        }
        // Keep the provider default editable separately from accounts that inherit it.
        // An offline account can also retain its own override.
        if let Some(overrides) = self.settings["customPlanPrices"].as_object() {
            for (key, entry) in overrides {
                if seen_keys.contains(key) {
                    continue;
                }
                let Some(currency) = entry["currency"].as_str() else {
                    continue;
                };
                let Some(monthly) = entry["monthly"].as_f64() else {
                    continue;
                };
                let provider = if agent_hud_agents::account_provider(key).is_some() {
                    key.as_str()
                } else {
                    key.split(':').next().unwrap_or(key.as_str())
                };
                rows.push(json!({
                    "id": key,
                    "provider": provider,
                    "providerName": vendor_name(provider),
                    "name": key,
                    "planLabel": Value::Null,
                    "free": monthly == 0.0,
                    "monthlyPrice": json!({"currency": currency, "amount": monthly, "origin": "custom"}),
                    "custom": json!({"currency": currency, "monthly": monthly}),
                }));
            }
        }
        rows
    }

    pub(super) fn plan_value(&mut self, params: Value) -> Result<Value, String> {
        let hidden = match &params["hiddenModels"] {
            Value::Null => BTreeSet::new(),
            Value::Array(items) => items
                .iter()
                .map(|item| item.as_str().map(str::to_owned))
                .collect::<Option<BTreeSet<_>>>()
                .ok_or("plan_value.hiddenModels must be a list of model ids")?,
            _ => return Err("plan_value.hiddenModels must be a list of model ids".into()),
        };
        let now = Utc::now().timestamp_millis();
        self.ensure_usage_projection();
        self.prepare_meters()?;
        let view_generation = self.meters.view.as_ref().map_or(0, |view| view.generation);
        let cache_key = (
            self.statistics.revision,
            self.render.accounts,
            view_generation,
            hidden.clone(),
        );
        if let Some((saved_key, cached_at, response)) = &self.plan_value_cache {
            if *saved_key == cache_key && now.saturating_sub(*cached_at) < 30_000 {
                return Ok(response.clone());
            }
        }
        let keep = |source: &str, model: &str| {
            hidden.is_empty() || !hidden.contains(&model_id(source, model))
        };
        let since = now - VALUE_MS;
        let db = self.database.as_ref().ok_or("Plan value is unavailable")?;
        let pending = self.pending_meter_bounds();
        // The ledger groups calls by provider. Keep unpriced siblings in
        // the response so a single override cannot claim the whole group.
        let providers = custom_plan_providers(&self.settings, &self.accounts.accounts);
        let accounts = self
            .accounts
            .accounts
            .iter()
            .filter(|account| self.shown(account, "provider"))
            .filter(|account| !crate::accounts::external_quota(account))
            .filter(|account| {
                let Some(provider) = account["provider"].as_str() else {
                    return false;
                };
                plans::catalog(provider).is_some() || providers.contains(provider)
            })
            .collect::<Vec<_>>();
        // Scan the 30-day model distribution once instead of per account.
        let mut models_by_source: BTreeMap<String, Vec<(String, u64)>> = BTreeMap::new();
        if let Some(view) = self.meters.view.as_ref() {
            for ((source, model), tokens) in view.models_between(since, now) {
                if tokens > 0 && pricing::counts_toward_plan(&source, &model) {
                    models_by_source
                        .entry(source)
                        .or_default()
                        .push((model, tokens));
                }
            }
        }
        // One window's readings of the last 30 days, by the table's key.
        let read = |id: &str| -> rusqlite::Result<Vec<(i64, f64, Option<String>)>> {
            let mut statement = db.prepare_cached(
                "SELECT observed_at_ms,remaining,plan FROM quota_sample
                 WHERE window_id=?1 AND observed_at_ms>=?2 ORDER BY observed_at_ms",
            )?;
            let samples = statement
                .query_map(params![id, since], |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        (100.0 - r.get::<_, f64>(1)?).clamp(0.0, 100.0),
                        r.get::<_, Option<String>>(2)?,
                    ))
                })?
                .collect();
            samples
        };
        let mut rows = Vec::new();
        for account in &accounts {
            let provider = account["provider"].as_str().unwrap_or_default();
            let catalog = plans::catalog(provider);
            let plan = account["plan"]
                .as_str()
                .and_then(|reported| tier(provider, reported));
            let is_free = account["plan"]
                .as_str()
                .is_some_and(|reported| free(provider, reported));
            let custom = custom_plan_price(&self.settings, account["id"].as_str(), provider);
            let price = effective_price(custom, plan, is_free);
            let sources = agent_hud_agents::account_provider(provider)
                .map(|reader| reader.sources())
                .unwrap_or_default();
            let shared = accounts
                .iter()
                .filter(|other| other["provider"] == provider)
                .count()
                > 1;
            // The provider's models over the stretch, as the value counts
            // them, most used first.
            let mut models = sources
                .iter()
                .filter_map(|source| {
                    models_by_source
                        .get(*source)
                        .map(|entries| (*source, entries))
                })
                .flat_map(|(source, entries)| {
                    entries
                        .iter()
                        .filter(move |(model, _)| pays_for(catalog, source, model))
                        .map(move |(model, tokens)| (model_id(source, model), *tokens))
                })
                .fold(
                    BTreeMap::<String, u64>::new(),
                    |mut models, (id, tokens)| {
                        *models.entry(id).or_default() += tokens;
                        models
                    },
                )
                .into_iter()
                .collect::<Vec<_>>();
            models.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            let mut value = Value::Null;
            let mut ratio = Value::Null;
            let mut partial = false;
            let unavailable = if shared {
                Some(tr!(
                    "This computer's usage cannot be told apart between this provider's accounts"
                ))
            } else if let Some(view) = &self.meters.view {
                let (spent, oldest) = view.spent(sources, since, now, |source, model| {
                    pays_for(catalog, source, model) && keep(source, model)
                });
                if spent.tokens == 0 && !models.is_empty() {
                    Some(tr!("Every model it used is hidden by the filter"))
                } else if spent.tokens == 0 {
                    Some(tr!(
                        "No usage was recorded on this computer in the last 30 days"
                    ))
                } else {
                    // Partial while its logs are still read, when the ledger
                    // begins inside the 30 days, or with calls left unpriced
                    // or priced in another currency than the plan's.
                    let indexed = sources.iter().all(|source| {
                        pending
                            .get(source)
                            .is_none_or(|latest| latest.is_some_and(|at| at < since))
                    });
                    let from = oldest.unwrap_or(since).max(since);
                    let matched = spent.costs.get(price.currency.as_str()).copied();
                    partial = !indexed
                        || from > since + DAY_MS
                        || spent.unpriced_tokens > 0
                        || spent
                            .costs
                            .keys()
                            .any(|currency| currency != &price.currency);
                    if let (Some(monthly), Some(cost_pico)) = (price.monthly, matched) {
                        ratio = json!(cost_pico as f64 / 1e12 / monthly);
                    }
                    value = json!({"from":iso(from),"tokens":spent.tokens,
                        "amounts":spent.costs.iter().map(|(currency,pico)|(currency.clone(),*pico as f64/1e12)).collect::<BTreeMap<_,_>>(),
                        "unpricedTokens":spent.unpriced_tokens,"indexing":!indexed});
                    None
                }
            } else {
                Some(tr!("Usage is still loading"))
            };
            let advice = match (catalog, plan) {
                (Some(catalog), Some(plan)) if plan.multiple.is_some() => {
                    let mut windows = Vec::new();
                    for row in self.accounts.quotas.iter().filter(|row| {
                        row["accountId"] == account["id"]
                            && row["windowDurationSeconds"]
                                .as_f64()
                                .is_some_and(|seconds| seconds > 0.0)
                    }) {
                        let samples = read(row["id"].as_str().unwrap_or_default())
                            .map_err(|_| tr!("Quota history could not be read from SQLite"))?;
                        windows.push((row.clone(), samples));
                    }
                    let length = |row: &Value| row["windowDurationSeconds"].as_f64().unwrap_or(0.0);
                    windows
                        .iter()
                        .filter(|(row, _)| length(row) * 1000.0 >= LONG_MS as f64)
                        // The longest; of equal ones, the first that covers
                        // every model, else the first.
                        .min_by(|(a, _), (b, _)| {
                            length(b)
                                .total_cmp(&length(a))
                                .then((b["allModels"] == true).cmp(&(a["allModels"] == true)))
                        })
                        .and_then(|long| advise(catalog, plan, long, &windows))
                }
                _ => None,
            };
            let heading = self.account_heading(account);
            let models = models
                .iter()
                .map(|(id, tokens)| json!({"id":id,"name":consumer_name(id),"tokens":tokens}))
                .collect::<Vec<_>>();
            rows.push(
                json!({"id":account["id"],"provider":provider,"providerName":vendor_name(provider),"models":models,"name":heading["name"],
                "planLabel":heading["planLabel"],"plan":plan.map(plan_json),"monthlyPrice":price.monthly_price,"customPrice":price.custom_price,"free":price.free,"value":value,
                "ratio":ratio,"partial":partial,"unavailable":unavailable,"advice":advice}),
            );
        }
        let response = json!({"kind":"plan_value","generatedAt":Utc::now().to_rfc3339(),"checked":plans::CHECKED,
            "from":iso(since),"to":iso(now),"accounts":rows});
        self.plan_value_cache = Some((cache_key, now, response.clone()));
        Ok(response)
    }
}

#[cfg(test)]
mod tests;
