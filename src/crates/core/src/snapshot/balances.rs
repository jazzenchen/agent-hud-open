//! The balances a snapshot shows, a relay's under each agent that uses it,
//! and the relays as Settings lists them.
use super::*;

impl crate::AgentHudCore {
    /// The balances of enabled clients with their metrics and level; a
    /// relay's balance once under each agent that uses it, plus any display-only
    /// mark assigned to an unused manual relay whose chosen mark is free.
    pub(super) fn billing_rows(
        &self,
        at: i64,
        pending_meter: &HashMap<&str, Option<i64>>,
        relay_users: &HashMap<String, Vec<String>>,
        quotas: &[Value],
    ) -> Vec<Value> {
        let mut rows = self
            .accounts
            .billing
            .iter()
            .flat_map(|value| under_agents(value, relay_users))
            .filter(|value| self.shown(value, "vendor"))
            .map(|mut row| {
                row["metrics"] =
                    self.meters
                        .billing
                        .metrics(&row, at, &self.provider_roots, pending_meter);
                row["level"] = json!(billing_metrics::balance_level(&row));
                if let Some(object) = row.as_object_mut() {
                    object.remove("consumerHome");
                    object.remove("consumerRoutes");
                }
                row
            })
            .collect::<Vec<_>>();
        // A display choice is not evidence that the agent used this API.
        // Keep it out of relay_users, consumption estimates and client routing,
        // and never crowd out an agent that already has a quota or balance.
        let profiles = &self.settings[apis::SETTING];
        if let Some(marks) = profiles["hud"].as_object() {
            let mut occupied: std::collections::HashSet<String> = quotas
                .iter()
                .chain(rows.iter())
                .filter_map(|row| row["vendor"].as_str().map(str::to_owned))
                .collect();
            for service in &self.accounts.services {
                if service["product"] != "relay"
                    || service["manual"] != true
                    || service["consented"] != true
                {
                    continue;
                }
                let Some(host) = service["provider"].as_str() else {
                    continue;
                };
                let id = format!("relay:{host}");
                let Some(agent) = marks.get(&id).and_then(Value::as_str) else {
                    continue;
                };
                if !relay_users.get(host).is_some_and(Vec::is_empty)
                    || !self.agent_on(agent)
                    || agent_hud_agents::by_id(agent).is_none()
                    || !occupied.insert(agent.to_owned())
                {
                    continue;
                }
                let balance = &service["balance"];
                let Some(level) = billing_metrics::balance_level(balance) else {
                    continue;
                };
                let label = profiles["names"][&id]
                    .as_str()
                    .or_else(|| balance["label"].as_str())
                    .unwrap_or(host);
                rows.push(json!({
                    "id": id,
                    "vendor": agent,
                    "label": label,
                    "standalone": true,
                    "amount": balance["amount"],
                    "currency": balance["currency"],
                    "level": level,
                    "available": true,
                    "notice": null,
                    "readFrom": agent_hud_agents::relays::source::origin(host, Some(label)),
                }));
            }
        }
        rows
    }

    /// The agents that use each relay, by its host: the clients configured
    /// with it, then the agents whose calls in the last 30 days went through
    /// one of its routes.
    pub(super) fn relay_users(&self, at: i64) -> HashMap<String, Vec<String>> {
        let relays = self
            .accounts
            .services
            .iter()
            .filter(|row| row["product"] == "relay")
            .collect::<Vec<_>>();
        if relays.is_empty() {
            return HashMap::new();
        }
        let strings = |value: &'_ Value| -> Vec<String> {
            value
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        };
        let routes = relays
            .iter()
            .flat_map(|row| row["routes"].as_array().into_iter().flatten())
            .filter_map(Value::as_str)
            .collect::<std::collections::BTreeSet<_>>();
        let by_route = self
            .meters
            .view
            .as_ref()
            .map(|view| view.sources_by_route(at - 30 * 86_400_000, &routes))
            .unwrap_or_default();
        relays
            .iter()
            .filter_map(|row| {
                let host = row["provider"].as_str()?;
                let mut users = strings(&row["clients"]);
                for route in strings(&row["routes"]) {
                    for source in by_route.get(&route).into_iter().flatten() {
                        if !users.contains(source) {
                            users.push(source.clone());
                        }
                    }
                }
                Some((host.to_owned(), users))
            })
            .collect()
    }

    /// The relays, one per address, as Settings lists them: `{provider (the
    /// host), clients, agents (who uses it), consented, kind, balance,
    /// notice}` with when they were last read.
    pub(super) fn relay_rows(&self, relay_users: &HashMap<String, Vec<String>>) -> Vec<Value> {
        let checked = &self
            .accounts
            .providers
            .get("relay")
            .map(|state| state["checkedAt"].clone());
        self.accounts
            .services
            .iter()
            .filter(|row| row["product"] == "relay")
            .map(|row| {
                let mut row = row.clone();
                row["checkedAt"] = checked.clone().unwrap_or(Value::Null);
                row["agents"] = json!(row["provider"]
                    .as_str()
                    .and_then(|host| relay_users.get(host))
                    .cloned()
                    .unwrap_or_default());
                // The price list and routes feed pricing; Settings has no use
                // for them.
                if let Some(object) = row.as_object_mut() {
                    object.remove("prices");
                    object.remove("routes");
                }
                row
            })
            .collect()
    }
}

/// A balance as the agents see it: a relay's (`vendor` `relay`) once under
/// each agent that uses it, as that agent's, and none when no agent does;
/// any other as it is.
fn under_agents(row: &Value, relay_users: &HashMap<String, Vec<String>>) -> Vec<Value> {
    let Some(relay) = row["relay"].as_str().filter(|_| row["vendor"] == "relay") else {
        return vec![row.clone()];
    };
    relay_users
        .get(relay)
        .into_iter()
        .flatten()
        .map(|agent| {
            let mut row = row.clone();
            row["vendor"] = json!(agent);
            row["id"] = json!(format!("relay:{agent}:{relay}"));
            if let Some(object) = row.as_object_mut() {
                object.remove("clients");
            }
            row
        })
        .collect()
}

#[cfg(test)]
mod tests;
