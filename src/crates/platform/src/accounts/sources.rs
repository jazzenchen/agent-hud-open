//! What the snapshot says about the sources: which providers to read, which
//! have work running or finished, and the account homes configured.
use super::{credentials, date_ms, homes, AccountService};
use agent_hud_agents as agents;
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    sync::{atomic::Ordering, PoisonError},
};

impl AccountService {
    pub fn update_sources(&self, snapshot: &Value) {
        let account_homes = homes::configured(&self.context.home, &snapshot["settings"]);
        for (provider, setting, flag) in self.context.consents() {
            let consent = snapshot["settings"][setting] == true;
            if flag.swap(consent, Ordering::AcqRel) == consent {
                continue;
            }
            let mut state = self
                .shared
                .state
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            state.entries.remove(provider);
            state.force.insert(provider.into());
        }
        let relays: HashSet<String> = snapshot["settings"][agent_hud_agents::relays::CONSENT]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|host| host.as_str().map(str::to_owned))
            .collect();
        let relays_changed = {
            let mut held = self
                .context
                .relay_consent
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let changed = *held != relays;
            *held = relays;
            changed
        };
        if relays_changed {
            self.shared
                .state
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .force
                .insert("relay".into());
        }
        self.update_quota_levels(&snapshot["settings"][agents::account::quota_reading::SETTING]);
        self.update_quota_sources(&snapshot["settings"]);
        self.update_paces(&snapshot["settings"][agents::account::pace::SETTING]);
        self.update_routes(agents::access::route::all_on());
        let mut enabled: HashSet<String> = snapshot["providers"]
            .as_array()
            .into_iter()
            .flatten()
            // A web-only balance needs its first sign-in before there can be
            // a reading. No local client is required or marked as detected.
            .filter(|value| {
                value["enabled"] == true
                    && (value["detected"] == true
                        || value["id"]
                            .as_str()
                            .and_then(agents::account_provider)
                            .is_some_and(|p| p.live_web_only && p.web.is_some()))
            })
            .filter_map(|value| value["id"].as_str().map(str::to_owned))
            .collect();
        for row in credentials::status(&self.context)["providers"]
            .as_array()
            .into_iter()
            .flatten()
        {
            if row["configured"] == true {
                if let Some(provider) = row["provider"].as_str() {
                    if snapshot["providers"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .any(|p| p["id"] == provider && p["enabled"] == true)
                    {
                        enabled.insert(provider.into());
                    }
                }
            }
        }
        // Pi's ChatGPT OAuth home is another source of the Codex account, as in
        // CodexUsageProvider. An explicit Codex visibility setting still wins.
        if enabled.contains("pi")
            && snapshot["providers"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|value| value["id"] == "codex" && value["enabled"] == true)
        {
            enabled.insert("codex".into());
        }
        // Relays are found in Claude Code's and Codex's configuration, or
        // added by hand for any agent; with none, the reader reads two
        // configuration files and asks nothing.
        enabled.insert("relay".into());
        // A quota read with a web sign-in is offered for every client that
        // spends it; until the user signs in its reader asks nothing.
        for &facts in agents::ACCOUNTS {
            if facts.web.is_some() && facts.sources().iter().any(|s| enabled.contains(*s)) {
                enabled.insert(facts.id.into());
            }
        }
        for provider in account_homes.keys() {
            if snapshot["providers"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|value| value["id"] == *provider && value["enabled"] == true)
            {
                enabled.insert(provider.clone());
            }
        }
        let cutoff = chrono::Utc::now().timestamp_millis() - 300_000;
        let mut running = HashSet::new();
        let mut finished = HashMap::<String, i64>::new();
        for session in snapshot["sessions"].as_array().into_iter().flatten() {
            let Some(provider) = session["source"].as_str() else {
                continue;
            };
            // A turn counts as running while the session was heard from in
            // the last 5 minutes.
            if matches!(session["state"].as_str(), Some("running" | "waiting"))
                && session["liveFacts"]["observedAt"]
                    .as_str()
                    .and_then(date_ms)
                    .is_some_and(|at| at > cutoff)
            {
                running.insert(provider.to_owned());
            }
            if let Some(at) = session["liveFacts"]["endedAt"].as_str().and_then(date_ms) {
                finished
                    .entry(provider.into())
                    .and_modify(|old| *old = (*old).max(at))
                    .or_insert(at);
            }
        }
        let mut state = self
            .shared
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        // A global refresh, a saved pace and a pending request must all
        // respect this Mac's opt-in. Session ingestion is independent.
        if !agents::gemini::window_access(&snapshot["settings"]) {
            let id = agents::gemini::AGENT.id;
            enabled.remove(id);
            state.force.remove(id);
            state.entries.remove(id);
        }
        if state.account_homes != account_homes {
            let changed = state
                .account_homes
                .keys()
                .chain(account_homes.keys())
                .filter(|key| state.account_homes.get(*key) != account_homes.get(*key))
                .cloned()
                .collect::<HashSet<_>>();
            if changed.contains(agents::codex::AGENT.id) {
                self.context
                    .hook_reviews
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .reset_homes();
            }
            for provider in changed {
                state.entries.remove(provider.as_str());
                state.force.insert(provider);
            }
            state.account_homes = account_homes;
            self.shared.wake.notify_all();
        }
        if state.enabled != enabled || state.running != running || state.finished != finished {
            // A refresh asked for before an agent was turned off is not
            // made when it is turned on again.
            state.asked.retain(|provider| enabled.contains(provider));
            for facts in agents::ACCOUNTS.iter().filter(|p| p.live_web_only) {
                if state.enabled.contains(facts.id) && !enabled.contains(facts.id) {
                    state.invalidate_reading(facts.id);
                }
            }
            state.enabled = enabled;
            state.running = running;
            state.finished = finished;
            self.shared.wake.notify_all();
        }
    }

    /// An agent whose route changed (`agents::access::route`) is read again
    /// at once, what the other route read dropped.
    pub(super) fn update_routes(&self, routes: Vec<&'static agents::access::Route>) {
        let changed: Vec<String> = {
            let mut held = self
                .context
                .routes
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let changed = held
                .iter()
                .filter(|route| !routes.contains(route))
                .chain(routes.iter().filter(|route| !held.contains(route)))
                .map(|route| route.agent.to_owned())
                .collect();
            *held = routes;
            changed
        };
        if changed.is_empty() {
            return;
        }
        let mut state = self
            .shared
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        for agent in changed {
            state.entries.remove(agent.as_str());
            // A refresh asked for on the other route is not made on this one.
            state.asked.remove(&agent);
            state.force.insert(agent);
        }
        self.shared.wake.notify_all();
    }

    /// Takes the engine or way chosen for each provider's quota
    /// (`ways::SETTING`) and
    /// the providers whose accounts show as one (`together::SETTING`). A
    /// provider whose way changed is read again at once, what the other way
    /// read dropped: none of it is shown under the new choice.
    fn update_quota_sources(&self, settings: &Value) {
        use agents::account::{together, ways};
        let named = |facts: &&&agents::account::Provider, key: &str, value: &str| {
            settings[key][facts.id] == value
        };
        *self
            .context
            .accounts_together
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = agents::ACCOUNTS
            .iter()
            .filter(|facts| named(facts, together::SETTING, together::MERGED))
            .map(|facts| facts.id.to_owned())
            .collect();
        let chosen: HashMap<String, String> = agents::ACCOUNTS
            .iter()
            .filter_map(|facts| {
                let kept = ways::kept(&settings[ways::SETTING], facts)?;
                Some((facts.id.to_owned(), kept))
            })
            .collect();
        let changed: Vec<String> = {
            let mut held = self
                .context
                .quota_sources
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let changed = held
                .keys()
                .chain(chosen.keys())
                .filter(|provider| held.get(*provider) != chosen.get(*provider))
                .cloned()
                .collect::<HashSet<_>>()
                .into_iter()
                .collect();
            *held = chosen;
            changed
        };
        if changed.is_empty() {
            return;
        }
        let mut state = self
            .shared
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        for provider in changed {
            state.entries.remove(provider.as_str());
            state.force.insert(provider);
        }
        self.shared.wake.notify_all();
    }

    /// Takes the paces the settings name. The worker wakes to count the
    /// next reading by them; none is dropped or made at once.
    fn update_paces(&self, setting: &Value) {
        let paces = agents::account::pace::paces(setting);
        {
            let mut held = self
                .context
                .paces
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if *held == paces {
                return;
            }
            *held = paces.clone();
        }
        let mut state = self
            .shared
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        state.paces = paces;
        self.shared.wake.notify_all();
    }

    /// Takes the levels the settings name; the reader of an agent whose level
    /// changed reads again at once, its old reading dropped so none of it
    /// lingers.
    fn update_quota_levels(&self, setting: &Value) {
        use agents::account::QuotaReading;
        let levels = agents::account::quota_reading::levels(setting);
        // An agent the setting does not name reads in full, as one it names
        // `full` does: neither is a change.
        let level = |levels: &HashMap<String, QuotaReading>, agent: &str| {
            levels.get(agent).copied().unwrap_or(QuotaReading::Full)
        };
        let changed: Vec<String> = {
            let mut held = self
                .context
                .quota_levels
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let changed = held
                .keys()
                .chain(levels.keys())
                .filter(|agent| level(&held, agent) != level(&levels, agent))
                .cloned()
                .collect::<HashSet<_>>()
                .into_iter()
                .collect();
            *held = levels;
            changed
        };
        if changed.is_empty() {
            return;
        }
        let mut state = self
            .shared
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        for agent in changed {
            // Pi's level governs Codex's reader too, Cursor's Grok Bot's:
            // they read those agents' sign-ins.
            for reader in agents::account::quota_reading::readers(&agent) {
                state.invalidate_reading(reader);
                state.force.insert(reader.to_owned());
            }
        }
        self.shared.wake.notify_all();
    }
}
