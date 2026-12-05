//! A relay or another company's API as one of the ways an agent's quota is
//! read (`account::ways::Kind::ThirdPartyApi`): what its balance rows say of
//! where they come from, and what Settings lists under the agent.
use crate::account::ways::Kind;
use crate::l10n::tr;
use serde_json::{json, Value};

/// The id of the relay at `host` among an agent's ways.
pub fn id(host: &str) -> String {
    format!("relay:{host}")
}

/// What a relay's balance row says of where it was read (`readFrom`):
/// `name` is the one the person gave it, else its address.
pub fn origin(host: &str, name: Option<&str>) -> Value {
    let name = name.filter(|name| !name.is_empty()).unwrap_or(host);
    json!({"id": id(host), "kind": Kind::ThirdPartyApi.as_str(), "client": null, "name": name})
}

/// The third-party APIs `agent` spends, as its ways: the relays that name
/// it among their `agents` (the snapshot's `relays` rows), then the other
/// vendors' APIs and plans its own configuration points at (`services`
/// rows whose `client` is the agent).
///
/// Each is `{id, kind, name, host, state, reason, balance, shownUnder}`.
/// `state` is `read`, `needsConsent` (the person has not agreed to read
/// this address), `noBalance` (the API offers none that can be read) or
/// `unread` (with why). `shownUnder` names the provider whose block shows
/// the figures where it is not the agent's own; its `balance` is then the
/// balance that provider read with this agent's own key (the billing row
/// that names the agent among its `clients`), so the agent's page can say
/// what its API has left.
pub fn of_agent(
    agent: &str,
    relays: &[Value],
    services: &[Value],
    billing: &[Value],
) -> Vec<Value> {
    let uses = |row: &Value| {
        row["agents"]
            .as_array()
            .is_some_and(|agents| agents.iter().any(|one| one == agent))
    };
    let mut found: Vec<Value> = relays
        .iter()
        .filter(|row| uses(row))
        .filter_map(|row| {
            let host = row["provider"].as_str()?;
            let mut source = origin(host, row["name"].as_str());
            let (state, reason) = if row["consented"] != true {
                ("needsConsent", None)
            } else if row["balance"].is_object() {
                ("read", None)
            } else if row["unrecognized"] == true {
                (
                    "noBalance",
                    Some(tr!("This API offers no balance that Agent HUD can read.")),
                )
            } else {
                ("unread", row["notice"].as_str().map(str::to_owned))
            };
            source["host"] = json!(host);
            source["state"] = json!(state);
            source["reason"] = json!(reason);
            source["balance"] = row["balance"].clone();
            source["shownUnder"] = Value::Null;
            Some(source)
        })
        .collect();
    for row in services {
        let Some(vendor) = row["provider"].as_str() else {
            continue;
        };
        let other = row["product"] != "relay" && row["client"] == agent;
        let reader = crate::agent::account_provider(&vendor.to_lowercase());
        let Some(reader) = reader.filter(|reader| other && reader.id != agent) else {
            continue;
        };
        let id = format!("api:{}", reader.id);
        if found.iter().any(|known| known["id"] == id.as_str()) {
            continue;
        }
        // The balance read with the key this agent's configuration holds.
        let used_by = |row: &&Value| {
            row["vendor"] == reader.id
                && row["clients"]
                    .as_array()
                    .is_some_and(|clients| clients.iter().any(|one| one == agent))
        };
        let balance = billing.iter().find(used_by).map(|row| {
            json!({"label": row["label"], "amount": row["amount"], "currency": row["currency"]})
        });
        found.push(json!({
            "id": id,
            "kind": Kind::ThirdPartyApi.as_str(),
            "client": null,
            "name": vendor,
            "host": null,
            "state": "read",
            "reason": null,
            "balance": balance,
            "shownUnder": reader.id,
        }));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An agent's relays are its ways, each with what its reading came to;
    /// a relay whose balance cannot be read says so and is given none.
    #[test]
    fn an_agents_relays_are_ways_with_what_each_came_to() {
        let relays = [
            json!({"provider": "a.example", "name": "Mine", "agents": ["claude"], "consented": true,
                   "balance": {"label": "Mine", "amount": 12.5, "currency": "USD"}}),
            json!({"provider": "b.example", "agents": ["claude", "codex"], "consented": false}),
            json!({"provider": "c.example", "agents": ["claude"], "consented": true, "unrecognized": true,
                   "notice": "No balance interface was recognized"}),
            json!({"provider": "d.example", "agents": ["claude"], "consented": true, "notice": "HTTP 401"}),
            json!({"provider": "e.example", "agents": ["codex"], "consented": true}),
        ];
        let found = of_agent("claude", &relays, &[], &[]);
        let states: Vec<_> = found
            .iter()
            .map(|row| (row["id"].as_str().unwrap(), row["state"].as_str().unwrap()))
            .collect();
        assert_eq!(
            states,
            [
                ("relay:a.example", "read"),
                ("relay:b.example", "needsConsent"),
                ("relay:c.example", "noBalance"),
                ("relay:d.example", "unread"),
            ]
        );
        assert_eq!(found[0]["kind"], "thirdPartyApi");
        assert_eq!(found[0]["name"], "Mine");
        assert_eq!(found[0]["balance"]["amount"], 12.5);
        assert_eq!(found[1]["name"], "b.example", "unnamed: its address");
        assert!(found[2]["balance"].is_null());
        assert!(found[2]["reason"].as_str().unwrap().contains("no balance"));
        assert_eq!(found[3]["reason"], "HTTP 401");
        assert_eq!(origin("a.example", Some("")), origin("a.example", None));
    }

    /// Another vendor's API the agent's own configuration points at is shown
    /// under that vendor, and named here once.
    #[test]
    fn another_vendors_api_is_named_and_shown_under_the_vendor() {
        let services = [
            json!({"client": "claude", "provider": "DeepSeek", "product": "api"}),
            json!({"client": "claude", "provider": "DeepSeek", "product": "api"}),
            json!({"client": "deepseek", "provider": "DeepSeek", "product": "api"}),
            json!({"client": "claude", "provider": "x.example", "product": "relay"}),
            json!({"client": "claude", "provider": "Nobody", "product": "plan"}),
        ];
        // What DeepSeek read with Claude Code's key, and with its own sign-in.
        let billing = [
            json!({"vendor": "deepseek", "label": "Topped-up balance", "amount": 102.27, "currency": "CNY"}),
            json!({"vendor": "deepseek", "label": "API balance (Claude Code)", "amount": 102.25, "currency": "CNY", "clients": ["claude"]}),
        ];
        let found = of_agent("claude", &[], &services, &billing);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0]["id"], "api:deepseek");
        assert_eq!(found[0]["shownUnder"], "deepseek");
        assert_eq!(found[0]["balance"]["amount"], 102.25);
        assert!(of_agent("claude", &[], &services, &[])[0]["balance"].is_null());
        assert!(
            of_agent("deepseek", &[], &services, &billing).is_empty(),
            "its own is no third party"
        );
    }
}
