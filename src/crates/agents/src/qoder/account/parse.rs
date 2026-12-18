//! Parsing Qoder's `/sash/api/v2/me/usage`, `big_model_credits`,
//! `organization-shared-usages/big_model_credits`, and cached `creditUsage`.
use super::local::{plan_name, LocalSpec};
use crate::account::{status, Reading};
use crate::l10n::tr;
use chrono::{DateTime, Utc};
use serde_json::{json, Value};

pub(super) struct Summary {
    personal: Option<Quota>,
    pub(super) includes_shared: bool,
    pub(super) organization: Option<OrganizationQuota>,
    pub plan: Option<String>,
}

impl Summary {
    pub(super) fn from_organization(organization: OrganizationQuota) -> Self {
        Self {
            personal: None,
            includes_shared: false,
            organization: Some(organization),
            plan: None,
        }
    }

    pub(super) fn has_personal_credits(&self) -> bool {
        self.personal
            .as_ref()
            .is_some_and(|quota| quota.total > 0.0)
    }
}

pub(super) struct Quota {
    used: f64,
    total: f64,
    percent: f64,
    reset: Option<String>,
}

pub(super) enum OrganizationQuota {
    Available(Quota),
    Unavailable,
}

pub(super) fn finish_reading(
    spec: &LocalSpec,
    id: &str,
    label: &str,
    email: &Option<String>,
    plan: Option<String>,
    sign_in: &str,
    summary: Summary,
) -> Reading {
    let mut reading = Reading::empty(spec.provider);
    let organization = match summary.organization {
        Some(OrganizationQuota::Available(quota)) => Some(quota),
        // Said only when no personal credits show either: Qoder may mark the
        // package unavailable for accounts that never had one.
        Some(OrganizationQuota::Unavailable) => {
            if !summary.has_personal_credits() {
                reading.notice = Some(tr!("Organization credits are unavailable."));
            }
            None
        }
        None => None,
    };
    for (quota, key, name, short) in [
        (summary.personal, "credits", "Model credits", "Credits"),
        (
            organization,
            "org-credits",
            "Organization credits",
            "Org credits",
        ),
    ] {
        let Some(quota) = quota.filter(|quota| quota.total > 0.0) else {
            continue;
        };
        reading.quotas.push(json!({
            "id": format!("{id}:{key}"),
            "vendor": spec.provider,
            "consumerSource": spec.provider,
            "accountId": id,
            "account": label,
            "name": name,
            "shortLabel": short,
            "usedPercent": quota.percent,
            "resetAt": quota.reset,
            "allModels": true,
            "status": status(quota.percent),
            "nativeUsage": {"used": quota.used, "capacity": quota.total, "unit": "credits"},
        }));
    }
    if reading.quotas.is_empty() && reading.notice.is_none() {
        reading.notice = Some(tr!(
            "{{names}} reports no credit allowance for this plan.",
            names = spec.label
        ));
    }
    let mut acc = json!({
        "id": id,
        "provider": spec.provider,
        "label": label,
        "plan": plan,
        "checkedAt": Utc::now().to_rfc3339(),
        "signIn": sign_in,
    });
    if let Some(email) = email {
        acc["email"] = json!(email);
    }
    reading.account = Some(acc);
    reading
}

fn field<'a>(object: &'a Value, camel: &str, snake: &str) -> &'a Value {
    match &object[camel] {
        Value::Null => &object[snake],
        value => value,
    }
}

fn amount(value: &Value) -> Option<f64> {
    value.as_f64().filter(|n| n.is_finite() && *n >= 0.0)
}

fn unwrap_envelope(raw: &Value) -> &Value {
    raw.get("result")
        .or_else(|| raw.get("data"))
        .filter(|v| v.is_object())
        .unwrap_or(raw)
}

pub(super) fn is_enterprise_usage(raw: &Value) -> bool {
    let root = unwrap_envelope(raw);
    let mode = field(root, "displayMode", "display_mode").as_str();
    mode.is_some_and(|m| m.eq_ignore_ascii_case("enterprise"))
        && field(root, "qoderUsage", "qoder_usage").is_null()
}

pub(super) fn parse_organization_shared_usage(raw: &Value) -> Option<OrganizationQuota> {
    let root = unwrap_envelope(raw);
    let shared = field(root, "sharedQuota", "shared_quota");
    let (used, total, _) = quota_summary(shared)?;
    if total <= 0.0 {
        return None;
    }
    // Use exact counts rather than the rounded usage_percentage integer, and
    // leave reset unset because quota_detail.expires_at is the org pool expiry.
    build_quota(used, total, None, None).map(OrganizationQuota::Available)
}

pub(super) fn parse(raw: &Value) -> Option<Summary> {
    let root = unwrap_envelope(raw);
    let usage = root
        .get("qoderUsage")
        .or_else(|| root.get("qoder_usage"))
        .filter(|v| v.is_object())
        .unwrap_or(root);
    let plan = plan_name(usage).or_else(|| plan_name(root));
    let (personal, includes_shared) = match personal_quota(usage, root) {
        Some((quota, shared)) => (Some(quota), shared),
        None => (None, false),
    };
    let organization =
        organization_quota(field(usage, "orgResourcePackage", "org_resource_package")).or_else(
            || organization_quota(field(root, "orgResourcePackage", "org_resource_package")),
        );
    (personal.is_some() || organization.is_some()).then_some(Summary {
        personal,
        includes_shared,
        organization,
        plan,
    })
}

fn personal_quota(usage: &Value, root: &Value) -> Option<(Quota, bool)> {
    let reset = parse_reset(field(usage, "expiresAt", "expires_at"))
        .or_else(|| parse_reset(field(usage, "nextResetAt", "next_reset_at")))
        .or_else(|| parse_reset(field(root, "nextResetAt", "next_reset_at")));

    if let Some((u, t, g)) = quota_pair(field(usage, "userQuota", "user_quota")) {
        let (au, at, _) =
            quota_pair(field(usage, "addOnQuota", "add_on_quota")).unwrap_or((0.0, 0.0, None));
        let (used, total, given) = if at > 0.0 {
            (u + au, t + at, None)
        } else {
            (u, t, g)
        };
        return build_quota(used, total, given, reset).map(|quota| (quota, false));
    }
    if let Some((u, t, g)) = quota_summary(field(usage, "totalQuota", "total_quota")) {
        let (su, st, _) =
            quota_summary(field(usage, "sharedQuota", "shared_quota")).unwrap_or((0.0, 0.0, None));
        let includes_shared = st > 0.0 || su > 0.0;
        let (used, total, given) = if includes_shared {
            (u + su, t + st, None)
        } else {
            (u, t, g)
        };
        return build_quota(used, total, given, reset).map(|quota| (quota, includes_shared));
    }
    let (u, t, g) = quota_pair(usage)?;
    build_quota(u, t, g, reset).map(|quota| (quota, false))
}

fn organization_quota(package: &Value) -> Option<OrganizationQuota> {
    if package["available"] == false {
        return Some(OrganizationQuota::Unavailable);
    }
    let total = amount(&package["cap"]).filter(|&total| total > 0.0)?;
    let used = amount(field(package, "used", "used_value"))?;
    let reset = parse_reset(field(package, "expiresAt", "expires_at"));
    // Qoder can report percentage as a rounded fraction. The counts give the exact share.
    build_quota(used, total, None, reset).map(OrganizationQuota::Available)
}

fn build_quota(used: f64, total: f64, given: Option<f64>, reset: Option<String>) -> Option<Quota> {
    if total == 0.0 && used > 0.0 {
        return None;
    }
    let percent = given
        .unwrap_or(if total > 0.0 {
            used / total * 100.0
        } else {
            100.0
        })
        .clamp(0.0, 100.0);
    Some(Quota {
        used,
        total,
        percent,
        reset,
    })
}

fn quota_pair(v: &Value) -> Option<(f64, f64, Option<f64>)> {
    if !v.is_object() {
        return None;
    }
    let used = amount(field(v, "used", "used_value"))?;
    let total = amount(&v["total"]).or_else(|| amount(field(v, "limit", "limit_value")))?;
    let pct = amount(&v["percentage"])
        .or_else(|| amount(field(v, "usagePercentage", "usage_percentage")));
    Some((used, total, pct))
}

fn quota_summary(container: &Value) -> Option<(f64, f64, Option<f64>)> {
    let summary = field(container, "quotaSummary", "quota_summary");
    if !summary.is_object() {
        return None;
    }
    let used = amount(field(summary, "usedValue", "used_value"))?;
    let total = amount(field(summary, "limitValue", "limit_value"))?;
    let given = amount(field(summary, "usagePercentage", "usage_percentage"));
    Some((used, total, given))
}

fn parse_reset(value: &Value) -> Option<String> {
    match value {
        Value::Number(n) => n.as_i64().filter(|&at| at > 0).and_then(|at| {
            let ms = if at > 10_000_000_000 { at } else { at * 1000 };
            DateTime::<Utc>::from_timestamp_millis(ms)
        }),
        Value::String(text) => DateTime::parse_from_rfc3339(text)
            .ok()
            .map(|at| at.with_timezone(&Utc)),
        _ => None,
    }
    .map(|at| at.to_rfc3339())
}
