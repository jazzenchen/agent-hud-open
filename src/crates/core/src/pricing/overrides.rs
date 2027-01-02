//! Prices from outside the catalog: the routes a call can take, the relays'
//! own lists, and what the owner set.
use super::*;
use std::collections::HashSet;
#[cfg(not(test))]
use std::sync::{Mutex, PoisonError, RwLock};

/// Whether a route reaches a model server on this computer or its network
/// (a local model, `Ollama` and the like), whose calls are free: no list
/// price applies, and they cost nothing.
pub fn is_local_route(route: &str) -> bool {
    matches!(
        route,
        "local" | "oss" | "ollama" | "lmstudio" | "llama.cpp" | "llamacpp" | "vllm" | "rapid-mlx"
    )
}

/// The route a Claude Code session's calls are recorded under, from where its
/// session's hook said its calls go (`database::endpoints`): None for
/// Anthropic's or another vendor's own API, whose models are priced by name;
/// the cloud platform; the relay's host; a local model server's kind, which is
/// free; and for a local address no server was found at, its host, which
/// pricing tells a gateway from a model server by (`quote`).
pub(crate) fn claude_route(endpoint: &serde_json::Value) -> Option<String> {
    use agent_hud_agents::endpoints::{host_kind, HostKind};
    if let Some(platform) = endpoint["platform"].as_str() {
        return Some(platform.to_owned());
    }
    let host = endpoint["host"].as_str()?;
    match host_kind(host) {
        HostKind::Official | HostKind::Vendor => None,
        HostKind::Relay => Some(host.to_owned()),
        HostKind::Local => match endpoint["server"].as_str() {
            Some(server) if is_local_route(server) => Some(server.to_owned()),
            _ => Some(host.to_owned()),
        },
    }
}

/// A relay's own prices (agents `relays`), per token in pico units of its
/// currency, by model: input, output, cache read, cache write.
#[derive(Clone, Debug, PartialEq)]
pub struct RoutePrices {
    pub currency: String,
    pub models: HashMap<String, [i128; 4]>,
}

/// The overrides, shared by the whole engine.
#[cfg(not(test))]
pub(super) fn overrides<R>(read: impl FnOnce(&mut Overrides) -> R) -> R {
    static STATE: OnceLock<Mutex<Overrides>> = OnceLock::new();
    let mut state = STATE
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    read(&mut state)
}

/// The overrides of one test, so tests running side by side keep their own.
#[cfg(test)]
pub(super) fn overrides<R>(read: impl FnOnce(&mut Overrides) -> R) -> R {
    thread_local! {
        static STATE: std::cell::RefCell<Overrides> = Default::default();
    }
    STATE.with(|state| read(&mut state.borrow_mut()))
}

/// Replaces the platforms the clients' APIs are on; true when they changed.
pub(crate) fn set_regions(regions: &PriceRegions) -> bool {
    overrides(|held| {
        let changed = held.regions != *regions;
        held.regions = regions.clone();
        changed
    })
}

/// The list `model`, used through the client `source`, is priced on: its
/// API's own platform's.
pub(super) fn region_of(source: &str, model: &str) -> Region {
    overrides(|held| held.regions.region(source, model))
}

/// Replaces the relays' prices, by route (the relay's host); true when they
/// changed.
pub(crate) fn set_route_prices(prices: HashMap<String, RoutePrices>) -> bool {
    overrides(|held| {
        let changed = held.routes != prices;
        held.routes = prices;
        changed
    })
}

#[cfg(not(test))]
fn subscription_routes_lock() -> &'static RwLock<HashSet<(String, String)>> {
    static ROUTES: OnceLock<RwLock<HashSet<(String, String)>>> = OnceLock::new();
    ROUTES.get_or_init(Default::default)
}

#[cfg(test)]
fn with_subscription_routes<R>(read: impl FnOnce(&mut HashSet<(String, String)>) -> R) -> R {
    thread_local! {
        static ROUTES: std::cell::RefCell<HashSet<(String, String)>> = Default::default();
    }
    ROUTES.with(|routes| read(&mut routes.borrow_mut()))
}

/// The routes added or removed since the previous reading. Both changes
/// affect costs, including sessions that were already fully priced.
pub(crate) fn set_subscription_routes(
    routes: HashSet<(String, String)>,
) -> HashSet<(String, String)> {
    let replace = |held: &mut HashSet<(String, String)>| {
        let changed = held.symmetric_difference(&routes).cloned().collect();
        *held = routes;
        changed
    };
    #[cfg(not(test))]
    {
        let mut held = subscription_routes_lock()
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        replace(&mut held)
    }
    #[cfg(test)]
    with_subscription_routes(replace)
}

/// Whether `(source, route)` is an official subscription route for `source`.
pub(crate) fn is_subscription_route(source: &str, route: &str) -> bool {
    #[cfg(not(test))]
    {
        let held = subscription_routes_lock()
            .read()
            .unwrap_or_else(PoisonError::into_inner);
        held.contains(&(source.to_owned(), route.to_owned()))
    }
    #[cfg(test)]
    with_subscription_routes(|held| held.contains(&(source.to_owned(), route.to_owned())))
}

/// Whether a recorded model (`<model>` or `<model>#<route>`) counts toward the
/// client's own subscription plan value rather than a separate relay or API.
pub(crate) fn counts_toward_plan(source: &str, model: &str) -> bool {
    match model.split_once('#') {
        None => true,
        Some((_, route)) => is_subscription_route(source, route),
    }
}

/// What a relay's list `models` says for `model`: by its exact name, else by
/// the same name without a date, else loosely, without a `vendor/` prefix and
/// with dots read as dashes (`anthropic/claude-sonnet-4.5` is
/// `claude-sonnet-4-5`), when every loose match has the same rates.
pub(super) fn listed_rates<'a, T: PartialEq>(
    models: &'a HashMap<String, T>,
    model: &str,
) -> Option<&'a T> {
    if let Some(rates) = models.get(model) {
        return Some(rates);
    }
    let name = normalized_model_name(model)?;
    if let Some((_, rates)) = models
        .iter()
        .find(|(listed, _)| normalized_model_name(listed).as_deref() == Some(name.as_str()))
    {
        return Some(rates);
    }
    let loose = loose_model_name(&name);
    let mut matches = models
        .iter()
        .filter(|(listed, _)| {
            normalized_model_name(listed).is_some_and(|listed| loose_model_name(&listed) == loose)
        })
        .map(|(_, rates)| rates);
    let first = matches.next()?;
    matches.all(|rates| rates == first).then_some(first)
}

/// A normalized model name without a `vendor/` prefix, dots read as dashes.
fn loose_model_name(name: &str) -> String {
    name.rsplit('/').next().unwrap_or(name).replace('.', "-")
}

/// Upper bound on a per-million-token price: `1e9` currency units per million
/// tokens (`1e15` pico units per token), inside `f64`'s exact integer range
/// (`2^53`) and small enough that multiplying by any `u64` token count stays
/// well within `i128`.
const MAX_PER_MILLION: f64 = 1_000_000_000.0;

/// Converts a per-million-token price to per-token pico units, rejecting
/// negative, non-finite, or out-of-range values.
pub(crate) fn per_million_to_pico(per_million: f64) -> Option<i128> {
    if !per_million.is_finite() || !(0.0..=MAX_PER_MILLION).contains(&per_million) {
        return None;
    }
    let pico = (per_million * 1e6).round();
    (pico.is_finite() && (0.0..=(MAX_PER_MILLION * 1e6)).contains(&pico)).then_some(pico as i128)
}

/// What `tokens` cost at a relay's `rates`, or None if any rate is negative
/// or the total overflows `i128`.
pub(super) fn route_cost(
    currency: &str,
    rates: [i128; 4],
    tokens: &PriceTokens,
) -> Option<ModelCost> {
    let fresh = tokens.tokens_in.saturating_sub(tokens.cache_write) as i128;
    let parts = [
        (fresh, rates[0]),
        (tokens.tokens_out as i128, rates[1]),
        (tokens.cache_read as i128, rates[2]),
        (tokens.cache_write as i128, rates[3]),
    ];
    let mut total = 0_i128;
    for (count, rate) in parts {
        if rate < 0 {
            return None;
        }
        total = total.checked_add(count.checked_mul(rate)?)?;
    }
    Some(ModelCost::new(currency, total))
}

/// What the owner set on the price page (docs/proposals/no-plan-usage.md §3).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UserPrices {
    /// By model as recorded (`<model>` for every route, `<model>#<route>` for
    /// one): its currency and per-token pico rates (input, output, cache
    /// read, cache write).
    pub custom: HashMap<String, (String, [i128; 4])>,
    /// By relay host: how many times the vendor's list price a call costs.
    pub multipliers: HashMap<String, f64>,
    /// By host on this computer or its network: true for a model server,
    /// whose calls are free; false for a gateway to a paid API.
    pub local_kinds: HashMap<String, bool>,
}

/// Replaces what the owner set; true when it changed.
pub(crate) fn set_user_prices(prices: UserPrices) -> bool {
    overrides(|held| {
        let changed = held.user != prices;
        held.user = prices;
        changed
    })
}

/// The owner's settings as prices: `customPrices` (per million tokens, an
/// empty cache rate taking the input's), `relayMultipliers`, `localKinds`.
pub(crate) fn user_prices_from(settings: &serde_json::Value) -> UserPrices {
    let mut prices = UserPrices::default();
    for (model, price) in settings["customPrices"].as_object().into_iter().flatten() {
        let currency = match price["currency"].as_str() {
            Some(currency @ ("USD" | "CNY")) => currency,
            _ => continue,
        };
        let rate = |key: &str| price[key].as_f64().and_then(per_million_to_pico);
        let (Some(input), Some(output)) = (rate("input"), rate("output")) else {
            continue;
        };
        let cache_rate = |key: &str| {
            if price[key].is_null() {
                Some(input)
            } else {
                rate(key)
            }
        };
        let (Some(cache_read), Some(cache_write)) =
            (cache_rate("cacheRead"), cache_rate("cacheWrite"))
        else {
            continue;
        };
        let rates = [input, output, cache_read, cache_write];
        prices
            .custom
            .insert(model.clone(), (currency.to_owned(), rates));
    }
    for (host, times) in settings["relayMultipliers"]
        .as_object()
        .into_iter()
        .flatten()
    {
        if let Some(times) = times
            .as_f64()
            .filter(|v| v.is_finite() && *v > 0.0 && *v <= 100.0)
        {
            prices.multipliers.insert(host.clone(), times);
        }
    }
    for (host, kind) in settings["localKinds"].as_object().into_iter().flatten() {
        match kind.as_str() {
            Some("model") => prices.local_kinds.insert(host.clone(), true),
            Some("gateway") => prices.local_kinds.insert(host.clone(), false),
            _ => None,
        };
    }
    prices
}
