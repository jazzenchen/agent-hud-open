//! Parsing TRAE and TRAE CN entitlement packs and usage summaries.
use super::Api;
use crate::account::{status, WebSite};
use serde_json::{json, Value};

pub(super) struct Summary {
    allowance: Allowance,
    unit: Option<&'static str>,
    reset_at: Option<String>,
    window_seconds: Option<f64>,
    pub(super) plan: Option<String>,
    pub(super) email: Option<String>,
}

type Allowance = Option<(f64, f64)>;

impl Summary {
    pub(super) fn quota(&self, api: &Api, site: &WebSite, id: &str) -> Option<Value> {
        let (used, total) = self.allowance.filter(|&(_, total)| total > 0.0)?;
        let share = (used / total * 100.0).clamp(0.0, 100.0);
        let (name, short) = match self.unit {
            Some("credits") => ("Credits", "Credits"),
            Some("requests") => ("Fast requests", "Fast"),
            _ => ("Usage", "Usage"),
        };
        let mut quota = json!({
            "id": format!("{id}:{}", short.to_lowercase()), "vendor": api.agent, "accountId": id,
            "account": site.name, "name": name, "shortLabel": short, "usedPercent": share,
            "resetAt": self.reset_at, "allModels": true, "status": status(share),
            "nativeUsage": self.unit.map(|unit| json!({"used": used, "capacity": total, "unit": unit})),
        });
        if let Some(seconds) = self.window_seconds {
            quota["windowDurationSeconds"] = json!(seconds);
        }
        Some(quota)
    }

    pub(super) fn unlimited(&self) -> bool {
        self.allowance.is_none()
    }
}

pub(super) fn unwrap(raw: &Value) -> &Value {
    for key in ["data", "Result", "result", "payload"] {
        if raw[key].is_object() {
            return &raw[key];
        }
    }
    raw
}

fn amount(value: &Value) -> Option<f64> {
    value.as_f64().filter(|n| n.is_finite() && *n >= 0.0)
}

fn spent(value: &Value) -> Option<f64> {
    match value {
        Value::Null => Some(0.0),
        value => amount(value),
    }
}

const PLANS: [(i64, &str); 8] = [
    (6, "Ultra"),
    (4, "Pro+"),
    (5, "Pro+"),
    (1, "Pro"),
    (9, "Pro"),
    (8, "Lite"),
    (100, "尝鲜版"), // l10n-ignore TRAE's plan name
    (0, "Free"),
];

/// Paid subscription tiers in `PLANS` (Lite, Pro, Pro+, Ultra). Free and
/// legacy `尝鲜版` packs, and add-on, check-in, gift and reward packs use
/// other product types.
const SUBSCRIPTION_PRODUCTS: [i64; 6] = [6, 4, 5, 1, 9, 8];
/// Member credits included in a subscription last 31 natural days, monthly
/// or annual; the 372-day annual term is the membership's end, not the
/// credits' reset. Official billing guide: 31 个自然日 for 套餐包含的会员积分.
const CREDITS_WINDOW_SECONDS: f64 = 31.0 * 24.0 * 60.0 * 60.0;
/// Numeric end times at or above this are epoch milliseconds; TRAE's
/// subscription end times are ~1.8e9 seconds or ~1.8e12 milliseconds.
const MILLISECONDS_FROM: f64 = 100_000_000_000.0;

pub(super) fn parse(raw: &Value) -> Option<Summary> {
    parse_at(raw, chrono::Utc::now().timestamp())
}

pub(super) fn parse_at(raw: &Value, now: i64) -> Option<Summary> {
    let body = unwrap(raw);
    let packs = body["user_entitlement_pack_list"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let chosen = plan(packs);
    let (allowance, unit, reset_at, window_seconds) = if body["is_credits_billing"] == true {
        let allowance = credits(packs).or_else(|| summary(&body["usage_summary"]))?;
        let reset_at = credit_reset(packs, now);
        let window_seconds = reset_at.as_ref().map(|_| CREDITS_WINDOW_SECONDS);
        (allowance, Some("credits"), reset_at, window_seconds)
    } else if body["is_dollar_usage_billing"] == true {
        let pack = chosen.map(|(pack, _)| pack);
        (dollars(pack)?, None, pack.and_then(reset), None)
    } else {
        let fast = fast_requests(packs)?;
        (
            fast,
            Some("requests"),
            chosen.and_then(|(p, _)| reset(p)),
            None,
        )
    };
    Some(Summary {
        allowance,
        unit,
        reset_at,
        window_seconds,
        plan: chosen.map(|(_, name)| name.to_owned()),
        email: None,
    })
}

fn plan(packs: &[Value]) -> Option<(&Value, &'static str)> {
    PLANS.iter().find_map(|&(kind, name)| {
        packs
            .iter()
            .find(|pack| pack["entitlement_base_info"]["product_type"] == kind)
            .map(|pack| (pack, name))
    })
}

fn dollars(plan: Option<&Value>) -> Option<Allowance> {
    let Some(plan) = plan else {
        return Some(Some((0.0, 0.0)));
    };
    let quota = &plan["entitlement_base_info"]["quota"];
    let usage = &plan["usage"];
    let basic = quota["basic_usage_limit"]
        .as_f64()
        .filter(|n| n.is_finite())?;
    if basic < 0.0 {
        return Some(None);
    }
    let (mut used, mut total) = (spent(&usage["basic_usage_amount"])?, basic);
    if quota["no_bonus_quota"] != true {
        if let Some(bonus) = amount(&quota["bonus_usage_limit"]) {
            used += spent(&usage["bonus_usage_amount"])?;
            total += bonus;
        }
    }
    Some(Some((used, total)))
}

fn reset(plan: &Value) -> Option<String> {
    let end = end_seconds(&plan["entitlement_base_info"]["end_time"])?;
    chrono::DateTime::from_timestamp(end.checked_add(1)?, 0).map(|reset| reset.to_rfc3339())
}

/// TRAE's `end_time` is inclusive; its API has reported epoch seconds and
/// epoch milliseconds. Normalise to seconds so both units share `reset`.
fn end_seconds(value: &Value) -> Option<i64> {
    let raw = value.as_f64().filter(|n| n.is_finite() && *n > 0.0)?;
    let seconds = if raw >= MILLISECONDS_FROM {
        raw / 1000.0
    } else {
        raw
    };
    if !seconds.is_finite() || seconds <= 0.0 || seconds > 253_402_300_799.0 {
        return None;
    }
    Some(seconds.floor() as i64)
}

/// The current subscription credits' reset, or None when it cannot be
/// established without guessing. Only a paid subscription product type that
/// actually grants credits (`credits_limit > 0`) can supply it. Add-on,
/// check-in, gift and reward packs, a membership-only pack, a membership's
/// final expiry (beyond the 31-day credit validity), past timestamps,
/// malformed/wrong-unit timestamps and unlimited plans are ignored. Multiple
/// eligible packs must agree; conflicting reset instants are left unknown.
fn credit_reset(packs: &[Value], now: i64) -> Option<String> {
    if packs
        .iter()
        .any(|pack| pack["entitlement_base_info"]["quota"]["credits_limit"].as_f64() == Some(-1.0))
    {
        return None;
    }
    let mut found: Option<String> = None;
    for pack in packs {
        let info = &pack["entitlement_base_info"];
        let Some(kind) = info["product_type"].as_i64() else {
            continue;
        };
        if !SUBSCRIPTION_PRODUCTS.contains(&kind) {
            continue;
        }
        let limit = info["quota"]["credits_limit"].as_f64();
        if !limit.is_some_and(|limit| limit.is_finite() && limit > 0.0) {
            continue;
        }
        let Some(stamp) = reset(pack) else {
            continue;
        };
        let Ok(at) = chrono::DateTime::parse_from_rfc3339(&stamp) else {
            continue;
        };
        let seconds = at.timestamp();
        if seconds <= now || seconds > now + CREDITS_WINDOW_SECONDS as i64 {
            continue;
        }
        match &found {
            None => found = Some(stamp),
            Some(previous) if previous != &stamp => return None,
            Some(_) => {}
        }
    }
    found
}

fn credits(packs: &[Value]) -> Option<Allowance> {
    let (mut total, mut left, mut unlimited, mut counted) = (0.0, 0.0, false, false);
    for pack in packs {
        match pack["entitlement_base_info"]["quota"]["credits_limit"].as_f64() {
            Some(-1.0) => (counted, unlimited) = (true, true),
            Some(limit) if limit > 0.0 && limit.is_finite() => {
                let used = spent(&pack["usage"]["credits_amount"])?;
                (counted, total, left) = (true, total + limit, left + (limit - used).max(0.0));
            }
            _ => {}
        }
    }
    counted.then_some((!unlimited).then_some((total - left, total)))
}

fn fast_requests(packs: &[Value]) -> Option<Allowance> {
    let (mut total, mut used, mut unlimited, mut counted) = (0.0, 0.0, false, false);
    for pack in packs {
        match pack["entitlement_base_info"]["quota"]["premium_model_fast_request_limit"].as_f64() {
            Some(-1.0) => (counted, unlimited) = (true, true),
            Some(limit) if limit > 0.0 && limit.is_finite() => {
                let spent_req = spent(&pack["usage"]["premium_model_fast_request_amount"])?;
                (counted, total, used) = (true, total + limit, used + spent_req.min(limit));
            }
            _ => {}
        }
    }
    counted.then_some((!unlimited).then_some((used, total)))
}

fn summary(summary: &Value) -> Option<Allowance> {
    let used = amount(&summary["consumed_amount"])?;
    let total = amount(&summary["total_amount"])?;
    Some(Some((used, total)))
}
