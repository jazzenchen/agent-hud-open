//! API profiles: every balance read with a key, whichever agent's
//! configuration the key was found in, and every relay, as one list the
//! person names and merges (owner, 2026-12-05).
//!
//! A key is never kept or shown: a profile is known by the id its reader
//! gave the account, a fingerprint of the address and the key. Two readings
//! with one fingerprint are one account already, with every agent that uses
//! it. Nothing else is merged unless the person says so: two profiles, or a
//! profile and a signed-in account of the same vendor, that they know to be
//! one. The merged profile's balance then gives way to the account it was
//! merged into (the sign-in's figures are the ones shown), and that account
//! says who else uses it. Where that account read nothing, the profile's
//! own figures stay, marked as standing in for it.
use serde_json::{json, Value};

/// Names and merges by profile id, plus display-only marks for unused APIs.
pub const SETTING: &str = "apiProfiles";

/// Whether `value` is a valid `apiProfiles` setting.
pub fn valid(value: &Value) -> bool {
    let texts = |map: &Value| {
        map.is_null()
            || map.as_object().is_some_and(|map| {
                map.len() <= 256
                    && map.iter().all(|(id, text)| {
                        let text = text.as_str().unwrap_or("");
                        !id.is_empty() && id.len() <= 200 && !text.is_empty() && text.len() <= 200
                    })
            })
    };
    let mut marks = std::collections::HashSet::new();
    value.as_object().is_some_and(|saved| {
        saved
            .keys()
            .all(|key| matches!(key.as_str(), "names" | "merged" | "hud"))
            && texts(&value["names"])
            && texts(&value["merged"])
            && texts(&value["hud"])
            && value["hud"].as_object().is_none_or(|map| {
                map.iter().all(|(id, agent)| {
                    id.starts_with("relay:")
                        && agent
                            .as_str()
                            .filter(|agent| agent_hud_agents::by_id(agent).is_some())
                            .is_some_and(|agent| marks.insert(agent))
                })
            })
    })
}

/// `saved` with profile `id` renamed (`name`: text, or null for its own
/// name), merged into `merged` (an account's or a profile's id, or null
/// to keep it apart), and optionally assigned a display-only HUD mark
/// (`hudAgent`); a field that is not there stays as it was.
pub fn changed(saved: &Value, id: &str, change: &Value) -> Result<Value, String> {
    if id.is_empty() || id.len() > 200 {
        return Err("API profile is required".into());
    }
    let mut next = json!({"names": saved["names"], "merged": saved["merged"]});
    if !saved["hud"].is_null() || change.get("hudAgent").is_some() {
        next["hud"] = saved["hud"].clone();
    }
    for (field, key) in [
        ("name", "names"),
        ("mergedInto", "merged"),
        ("hudAgent", "hud"),
    ] {
        let Some(value) = change.get(field) else {
            continue;
        };
        if !next[key].is_object() {
            next[key] = json!({});
        }
        let map = next[key].as_object_mut().ok_or("Unreadable profiles")?;
        match value.as_str().map(str::trim) {
            Some(text) if !text.is_empty() && text.len() <= 200 && text != id => {
                map.insert(id.to_owned(), json!(text));
            }
            None if value.is_null() => {
                map.remove(id);
            }
            _ => return Err(format!("{field} must be text or null")),
        }
    }
    if !valid(&next) {
        return Err("Invalid API profile or HUD agent".into());
    }
    Ok(next)
}

/// Whether an account was read with a key, not a sign-in.
fn by_key(account: &Value) -> bool {
    account["identity"] == "credential-scope" || account["identityEvidence"] == "credential-scope"
}

fn balance_of(billing: &[Value], account: &str) -> Option<Value> {
    let row = billing.iter().find(|row| row["accountId"] == account)?;
    Some(json!({"label": row["label"], "amount": row["amount"], "currency": row["currency"]}))
}

fn strings(value: &Value) -> Vec<String> {
    let all = value.as_array().into_iter().flatten();
    all.filter_map(Value::as_str).map(str::to_owned).collect()
}

/// The profiles of this snapshot, and what merging them does to its
/// accounts and balances. `named` gives an agent's name by its id.
pub fn apply(
    accounts: &mut [Value],
    billing: &mut Vec<Value>,
    relays: &[Value],
    saved: &Value,
    named: &dyn Fn(&str) -> String,
) -> Vec<Value> {
    let id_of = |row: &Value| row["id"].as_str().unwrap_or_default().to_owned();
    let mut profiles = Vec::new();
    for index in 0..accounts.len() {
        if !by_key(&accounts[index]) {
            continue;
        }
        let id = id_of(&accounts[index]);
        let vendor = accounts[index]["provider"].clone();
        let users = strings(&accounts[index]["clients"]);
        let label = accounts[index]["label"].as_str().unwrap_or("API");
        let names: Vec<String> = users.iter().map(|user| named(user)).collect();
        let name = if names.is_empty() {
            label.to_owned()
        } else {
            format!("{label} · {}", names.join(", "))
        };
        let balance = balance_of(billing, &id);
        // Merged only into an account of the same vendor that is here.
        let target = saved["merged"][&id].as_str().filter(|target| {
            let same = |row: &&Value| id_of(row) == *target && row["provider"] == vendor;
            *target != id && accounts.iter().any(|row| same(&row))
        });
        let target = target.map(str::to_owned);
        // Another reading of the same vendor with the same figure, in the
        // same currency: perhaps the same account, for the person to say.
        let same_as = target.is_none().then(|| {
            let mine = balance.as_ref()?;
            let cents = |amount: &Value| amount.as_f64().map(|a| (a * 100.0).round() as i64);
            let other = billing.iter().find(|row| {
                row["vendor"] == vendor
                    && row["accountId"] != id.as_str()
                    && row["currency"] == mine["currency"]
                    && cents(&row["amount"]).is_some()
                    && cents(&row["amount"]) == cents(&mine["amount"])
            })?;
            let other = other["accountId"].as_str()?;
            let row = accounts.iter().find(|row| id_of(row) == other)?;
            Some(json!({"id": other, "name": row["label"]}))
        });
        if let Some(target) = &target {
            accounts[index]["apiMergedInto"] = json!(target);
            let read = billing
                .iter()
                .any(|row| row["accountId"] == target.as_str());
            if read {
                // The account it was merged into has figures: those show.
                billing.retain(|row| row["accountId"] != id.as_str());
            } else {
                for row in billing
                    .iter_mut()
                    .filter(|row| row["accountId"] == id.as_str())
                {
                    row["standsFor"] = json!(target);
                }
            }
            if let Some(into) = accounts.iter_mut().find(|row| id_of(row) == *target) {
                let mut all = strings(&into["usedBy"]);
                // A signed-in account is its vendor's own client's first.
                let own = (!by_key(into)).then(|| vendor.as_str().unwrap_or_default().to_owned());
                let named = strings(&into["clients"]);
                for user in own.into_iter().chain(named).chain(users.clone()) {
                    if !all.contains(&user) {
                        all.push(user);
                    }
                }
                into["usedBy"] = json!(all);
                let mut parts = strings(&into["apiParts"]);
                parts.push(id.clone());
                into["apiParts"] = json!(parts);
            }
        }
        profiles.push(json!({
            "id": id,
            "vendor": vendor,
            "name": name,
            "renamed": saved["names"][&id].as_str(),
            "state": if balance.is_some() { "read" } else { "unread" },
            "reason": accounts[index]["notice"],
            "balance": balance,
            "usedBy": users,
            "mergedInto": target,
            "sameAs": same_as.flatten(),
        }));
    }
    for relay in relays {
        let Some(host) = relay["provider"].as_str() else {
            continue;
        };
        let id = format!("relay:{host}");
        let state = if relay["consented"] != true {
            "needsConsent"
        } else if relay["balance"].is_object() {
            "read"
        } else if relay["unrecognized"] == true {
            "noBalance"
        } else {
            "unread"
        };
        profiles.push(json!({
            "id": id,
            "vendor": "relay",
            "host": host,
            "name": relay["name"].as_str().unwrap_or(host),
            "renamed": saved["names"][&id].as_str(),
            "state": state,
            "reason": relay["notice"],
            "balance": relay["balance"],
            "usedBy": relay["agents"],
            "mergedInto": null,
            "sameAs": null,
        }));
    }
    profiles
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> (Vec<Value>, Vec<Value>) {
        let accounts = vec![
            json!({"id": "account:login", "provider": "deepseek", "label": "DeepSeek Platform", "identity": "local-home"}),
            json!({"id": "deepseek:key", "provider": "deepseek", "label": "DeepSeek API", "identity": "credential-scope", "clients": ["claude"]}),
        ];
        let billing = vec![
            json!({"id": "a", "vendor": "deepseek", "accountId": "account:login", "label": "Topped-up balance", "amount": 102.27035364, "currency": "CNY"}),
            json!({"id": "b", "vendor": "deepseek", "accountId": "deepseek:key", "label": "API balance (Claude Code)", "amount": 102.27, "currency": "CNY", "clients": ["claude"]}),
        ];
        (accounts, billing)
    }
    fn named(id: &str) -> String {
        if id == "claude" {
            "Claude Code".into()
        } else {
            id.to_owned()
        }
    }

    /// The key Claude Code's configuration holds is a profile, named by
    /// who uses it, with a hint that it looks like the signed-in account;
    /// nothing is merged until the person says so.
    #[test]
    fn a_key_read_balance_is_a_profile_and_is_not_merged_on_a_guess() {
        let (mut accounts, mut billing) = world();
        let relays = [
            json!({"provider": "a.example", "name": "Mine", "agents": ["codex"], "consented": true,
            "balance": {"label": "Mine", "amount": 3.5, "currency": "USD"}}),
        ];
        let apis = apply(&mut accounts, &mut billing, &relays, &json!({}), &named);
        assert_eq!(apis.len(), 2);
        assert_eq!(apis[0]["name"], "DeepSeek API · Claude Code");
        assert_eq!(apis[0]["usedBy"], json!(["claude"]));
        assert_eq!(apis[0]["balance"]["amount"], 102.27);
        assert_eq!(
            apis[0]["sameAs"],
            json!({"id": "account:login", "name": "DeepSeek Platform"})
        );
        assert!(apis[0]["mergedInto"].is_null());
        assert_eq!(billing.len(), 2);
        assert_eq!(
            (&apis[1]["id"], &apis[1]["state"]),
            (&json!("relay:a.example"), &json!("read"))
        );
        assert_eq!(apis[1]["usedBy"], json!(["codex"]));
    }

    /// Merged by the person: one balance is left, the signed-in account's,
    /// which says who uses it; apart again, both are back.
    #[test]
    fn a_merged_profile_gives_way_to_the_sign_in() {
        let saved = changed(
            &json!({}),
            "deepseek:key",
            &json!({"mergedInto": "account:login", "name": "Mine"}),
        )
        .unwrap();
        assert!(valid(&saved));
        let (mut accounts, mut billing) = world();
        let apis = apply(&mut accounts, &mut billing, &[], &saved, &named);
        assert_eq!(apis[0]["mergedInto"], "account:login");
        assert_eq!(apis[0]["renamed"], "Mine");
        assert!(apis[0]["sameAs"].is_null());
        assert_eq!(billing.len(), 1);
        assert_eq!(billing[0]["accountId"], "account:login");
        assert_eq!(accounts[0]["usedBy"], json!(["deepseek", "claude"]));
        assert_eq!(accounts[0]["apiParts"], json!(["deepseek:key"]));
        assert_eq!(accounts[1]["apiMergedInto"], "account:login");
        // The sign-in read nothing: the key's figure stays, marked.
        let (mut accounts, mut billing) = world();
        billing.remove(0);
        apply(&mut accounts, &mut billing, &[], &saved, &named);
        assert_eq!(billing[0]["standsFor"], "account:login");
        // Apart again.
        let apart = changed(&saved, "deepseek:key", &json!({"mergedInto": null})).unwrap();
        let (mut accounts, mut billing) = world();
        let apis = apply(&mut accounts, &mut billing, &[], &apart, &named);
        assert!(apis[0]["mergedInto"].is_null() && billing.len() == 2);
        assert_eq!(apis[0]["renamed"], "Mine");
    }

    /// A merge into another vendor's account, one that is not here, or
    /// itself changes nothing; only names and merges are saved.
    #[test]
    fn only_a_merge_that_makes_sense_is_applied() {
        for target in ["account:gone", "deepseek:key"] {
            let saved = json!({"merged": {"deepseek:key": target}});
            let (mut accounts, mut billing) = world();
            let apis = apply(&mut accounts, &mut billing, &[], &saved, &named);
            assert!(apis[0]["mergedInto"].is_null(), "{target}");
            assert_eq!(billing.len(), 2);
        }
        assert!(changed(&json!({}), "deepseek:key", &json!({"mergedInto": 3})).is_err());
        assert!(changed(&json!({}), "", &json!({"name": "x"})).is_err());
        assert!(!valid(&json!({"keys": {}})) && !valid(&json!({"names": {"a": 1}})));
        assert!(valid(&json!({})) && valid(&json!({"names": {"a": "b"}})));
        assert!(valid(&json!({"hud": {"relay:a.example": "qwen"}})));
        assert!(!valid(&json!({"hud": {"deepseek:key": "qwen"}})));
        assert!(!valid(&json!({"hud": {"relay:a.example": "unknown-app"}})));
        assert!(!valid(
            &json!({"hud": {"relay:a.example": "qwen", "relay:b.example": "qwen"}})
        ));
    }
}
