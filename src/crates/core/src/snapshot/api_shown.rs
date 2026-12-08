//! Which figures an agent's own block shows for another vendor's API its
//! configuration points at, once profiles were merged (`apis::apply`).
//!
//! The key's profile may have been merged into a signed-in account of that
//! vendor. The figures are then that account's, under its name; unmerged,
//! they are the key's own. Whoever draws the agent's block shows them where
//! that account has no block of its own on show, and a line naming it
//! where it has (owner, 2026-12-06).
use serde_json::{json, Value};

/// Completes each of `agent`'s third-party APIs that another vendor's block
/// shows (`shownUnder`): `accountId`, the account whose figures these are;
/// `profile`, the name the person knows it by; `merged`, whether the key's
/// profile was merged into it; and `balance`, that account's.
pub fn complete(
    shown: &mut [Value],
    agent: &str,
    profiles: &[Value],
    accounts: &[Value],
    billing: &[Value],
    saved: &Value,
) {
    for api in shown.iter_mut() {
        let Some(vendor) = api["shownUnder"].as_str().map(str::to_owned) else {
            continue;
        };
        let uses = |profile: &&Value| {
            let users = profile["usedBy"].as_array();
            profile["vendor"] == vendor.as_str()
                && users.is_some_and(|users| users.iter().any(|user| user == agent))
        };
        let Some(profile) = profiles.iter().find(uses) else {
            continue;
        };
        let own = profile["id"].as_str().unwrap_or_default();
        let target = profile["mergedInto"].as_str();
        let account = target.unwrap_or(own);
        let label = accounts
            .iter()
            .find(|row| row["id"] == account)
            .and_then(|row| row["label"].as_str());
        let name = saved["names"][account].as_str().or(match target {
            Some(_) => label,
            None => profile["name"].as_str(),
        });
        let figures = |row: &&Value| row["accountId"] == account || row["standsFor"] == account;
        if let Some(row) = billing.iter().find(figures) {
            api["balance"] = json!({"label": row["label"], "amount": row["amount"], "currency": row["currency"]});
        }
        api["accountId"] = json!(account);
        api["profile"] = json!(name);
        api["merged"] = json!(target.is_some());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Unmerged, the figures are the key's own under its profile's name;
    /// merged, the signed-in account's under that account's name.
    #[test]
    fn a_merged_keys_figures_are_the_accounts_it_was_merged_into() {
        let accounts = [
            json!({"id": "account:login", "provider": "deepseek", "label": "DeepSeek Platform"}),
            json!({"id": "deepseek:key", "provider": "deepseek", "label": "DeepSeek API"}),
        ];
        let api = || json!({"id": "api:deepseek", "shownUnder": "deepseek", "balance": null});
        let profile = |merged: Value| {
            json!({"id": "deepseek:key", "vendor": "deepseek", "name": "DeepSeek API · Claude Code",
                   "usedBy": ["claude"], "mergedInto": merged})
        };
        let apart = [
            json!({"accountId": "account:login", "label": "Balance", "amount": 102.27, "currency": "CNY"}),
            json!({"accountId": "deepseek:key", "label": "API balance", "amount": 102.25, "currency": "CNY"}),
        ];
        let mut shown = [api()];
        let saved = json!({"names": {"deepseek:key": "Work key"}});
        complete(
            &mut shown,
            "claude",
            &[profile(Value::Null)],
            &accounts,
            &apart,
            &saved,
        );
        assert_eq!(shown[0]["accountId"], "deepseek:key");
        assert_eq!(shown[0]["profile"], "Work key");
        assert_eq!(shown[0]["balance"]["amount"], 102.25);
        assert_eq!(shown[0]["merged"], false);

        let mut shown = [api()];
        let merged = [profile(json!("account:login"))];
        complete(
            &mut shown,
            "claude",
            &merged,
            &accounts,
            &apart[..1],
            &json!({}),
        );
        assert_eq!(shown[0]["accountId"], "account:login");
        assert_eq!(shown[0]["profile"], "DeepSeek Platform");
        assert_eq!(shown[0]["balance"]["amount"], 102.27);
        assert_eq!(shown[0]["merged"], true);

        // Another agent's API is left as it was.
        let mut shown = [api()];
        complete(&mut shown, "codex", &merged, &accounts, &apart, &json!({}));
        assert!(shown[0].get("accountId").is_none());
    }
}
