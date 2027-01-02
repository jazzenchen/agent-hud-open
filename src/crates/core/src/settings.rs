//! The app's settings and provider switches: defaults, validation, and the
//! settings file, which another copy of the app may have written since.
use super::*;

/// Persist the least permissive level recognized by earlier versions,
/// in the same settings write as the explicit local source. Leaving it
/// must not restore authenticated reading: the user may enable that
/// separately. Other providers' levels are unchanged.
pub(crate) fn preserve_local_quota_choice(settings: &mut Value) -> bool {
    use agent_hud_agents::account::{quota_reading, ways};
    let mut changed = false;
    for facts in agent_hud_agents::ACCOUNTS {
        if !ways::local_only(facts, settings[ways::SETTING][facts.id].as_str()) {
            continue;
        }
        if settings[quota_reading::SETTING][facts.id] == "off" {
            continue;
        }
        if !settings[quota_reading::SETTING].is_object() {
            settings[quota_reading::SETTING] = json!({});
        }
        settings[quota_reading::SETTING][facts.id] = json!("off");
        changed = true;
    }
    changed
}

impl crate::AgentHudCore {
    /// The loaded preference, available before the first collection pass.
    pub fn launch_at_login_enabled(&self) -> bool {
        self.settings["launchAtLogin"] == true
    }

    pub fn gemini_window_enabled(&self) -> bool {
        agent_hud_agents::gemini::window_access(&self.settings) && self.agent_on("gemini")
    }

    pub fn antigravity_cli_settings(&self) -> Vec<PathBuf> {
        self.settings["antigravityCliSettings"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(PathBuf::from)
            .collect()
    }

    pub fn set_presentation(&mut self, key: &str, value: &Value) -> Result<Value, String> {
        let mut values = serde_json::Map::new();
        values.insert(key.into(), value.clone());
        self.set_presentation_values(&Value::Object(values))
    }

    pub fn set_presentation_values(&mut self, values: &Value) -> Result<Value, String> {
        let values = values
            .as_object()
            .ok_or("Presentation values must be an object")?;
        for (key, value) in values {
            if !matches!(
                key.as_str(),
                "appearance" | "animations" | "showMenuBarIcon" | "appearanceFollowsScreen"
            ) {
                return Err("This setting requires its dedicated host action".into());
            }
            Self::validate_setting(key, value)?;
        }
        self.reload_preferences()?;
        if values
            .iter()
            .all(|(key, value)| self.settings.get(key) == Some(value))
        {
            return Ok(self.settings.clone());
        }
        let previous = self.settings.clone();
        for (key, value) in values {
            self.settings[key] = value.clone();
        }
        if let Err(error) = self.save() {
            self.settings = previous;
            return Err(error);
        }
        Ok(self.settings.clone())
    }

    pub fn seed_initial_preferences(&mut self, values: &Value) -> Result<bool, String> {
        if fs::symlink_metadata(&self.settings_path).is_ok() {
            return Ok(false);
        }
        let values = values
            .get("settings")
            .unwrap_or(values)
            .as_object()
            .ok_or("Initial settings must be an object")?;
        let mut next = self.settings.clone();
        let mut copied = false;
        for (key, value) in values {
            if Self::validate_setting(key, value).is_ok() {
                next[key] = value.clone();
                copied = true;
            }
        }
        if !copied {
            return Ok(false);
        }
        crate::client_switches::always_on(&mut next);
        preserve_local_quota_choice(&mut next);
        let previous = std::mem::replace(&mut self.settings, next);
        if let Err(error) = self.save() {
            self.settings = previous;
            return Err(error);
        }
        self.requests.apply_settings(&self.settings);
        Ok(true)
    }

    pub(crate) fn apply_setting(&mut self, key: &str, value: &Value) -> Result<(), String> {
        Self::validate_setting(key, value)?;
        let previous = self.settings.clone();
        self.settings[key] = value.clone();
        crate::client_switches::always_on(&mut self.settings);
        preserve_local_quota_choice(&mut self.settings);
        if let Err(error) = self.save() {
            self.settings = previous;
            return Err(error);
        }
        if matches!(
            key,
            "approvalWaitMinutes"
                | "autoApprove"
                | "autoApproveOn"
                | "autoApproveOff"
                | "answerInHud"
                | "answerOn"
                | "answerOff"
        ) {
            self.requests.apply_settings(&self.settings);
        }
        self.apply_user_prices();
        if key == "customPlanPrices" && previous["customPlanPrices"] != self.settings[key] {
            self.statistics.revision = self.statistics.revision.wrapping_add(1);
        }
        Ok(())
    }

    /// Prices calls by what the owner set on the price page; when it changed,
    /// every log's cost is worked out again, a few at a time, and the rates
    /// and statistics follow.
    pub(crate) fn apply_user_prices(&mut self) {
        if crate::pricing::set_user_prices(crate::pricing::user_prices_from(&self.settings)) {
            for head in self.logs.values_mut() {
                head.priced_on = None;
            }
            self.meters.view = None;
            self.statistics.revision = self.statistics.revision.wrapping_add(1);
        }
    }

    fn validate_setting(key: &str, value: &Value) -> Result<(), String> {
        match key {
            "guide" if crate::guide::valid(value) => {}
            "appearance" if ["dark", "light", "system"].contains(&value.as_str().unwrap_or("")) => {
            }
            "quotaDisplay" if matches!(value.as_str(), Some("consumed" | "remaining")) => {}
            // A short name for the picture kept beside settings.json; none
            // when it is taken away. The bytes never enter settings.
            "appBackgroundImage"
                if value.is_null() || value.as_str().is_some_and(Self::is_background_name) => {}
            // How see-through that picture is, from solid to clear.
            "appBackgroundOpacity"
                if value
                    .as_f64()
                    .is_some_and(|v| v.is_finite() && (0.0..=1.0).contains(&v)) => {}
            // Colours that do not tell levels apart by hue alone.
            "colorblindMode" if matches!(value.as_str(), Some("off" | "on")) => {}
            "codexHomes" | "claudeHomes" | "antigravityCliSettings"
                if value.as_array().is_some_and(|homes| {
                    homes.iter().all(|home| {
                        home.as_str().is_some_and(|home| {
                            !home.is_empty() && home.trim() == home && !home.contains('\0')
                        })
                    })
                }) => {}
            "language" if value.as_str().is_some_and(|s| s.len() <= 32) => {}
            "animations"
            | "showMenuBarIcon"
            | "appearanceFollowsScreen"
            | "hudTools"
            | "claudeAnswers"
            | "agentMessages"
            | "agentMessagesAsUser"
            | "claudeMessages"
            | "deepseekMessages"
            | agent_hud_agents::gemini::WINDOW_ACCESS
            | "readCopilotQuota"
            | agent_hud_agents::grok::account::CONSENT
            | "liveStatus"
            | "answerInHud"
            | "autoApprove"
            | "takeOver"
            | "clientHooks"
            | "launchAtLogin"
            | "hudVisible"
                if value.is_boolean() => {}
            // Which agents' messages ask for a reply.
            "agentMessagesReplies"
                if matches!(value.as_str(), Some("never" | "whenNeeded" | "always")) => {}
            // When agents' messages go into a turn in progress.
            "agentMessagesSteer"
                if matches!(value.as_str(), Some("whenAsked" | "onOwn" | "always")) => {}
            // Passes in a row agents may message each other before the user
            // looks; null for no limit.
            "agentMessagesLimit"
                if value.is_null() || value.as_u64().is_some_and(|v| (1..=1000).contains(&v)) => {}
            // Folders agents may start sessions in, which only the person
            // adds (messaging `Preferences::start_folders`): each absolute or
            // under `~`, once.
            "agentStartFolders"
                if value.as_array().is_some_and(|folders| {
                    folders.len() <= 100
                        && folders.iter().enumerate().all(|(index, folder)| {
                            folder.as_str().is_some_and(start_folder)
                                && !folders[..index].contains(folder)
                        })
                }) => {}
            "approvalWaitMinutes"
                if value
                    .as_u64()
                    .is_some_and(|v| [1, 3, 5, 10, 30, 60].contains(&v)) => {}
            "autoReleaseMinutes"
                if value
                    .as_u64()
                    .is_some_and(|v| [0, 1, 2, 5, 10, 30].contains(&v)) => {}
            // Clients turned on or off on their own page for answering in the
            // HUD and approving automatically, each once (`agents::switches`).
            "answerOn" | "answerOff" | "autoApproveOn" | "autoApproveOff" | "takeOverOn"
            | "takeOverOff"
                if value.as_array().is_some_and(|ids| {
                    ids.iter().enumerate().all(|(index, id)| {
                        id.as_str()
                            .is_some_and(|id| agent_hud_agents::split::agent_of(id).is_some())
                            && !ids[..index].contains(id)
                    })
                }) => {}
            // Clients whose approval hook waits for the user to turn it on
            // (agents `Permission::opt_in`), each once.
            "optInApprovals"
                if value.as_array().is_some_and(|ids| {
                    ids.iter().enumerate().all(|(index, id)| {
                        id.as_str().is_some_and(opts_in) && !ids[..index].contains(id)
                    })
                }) => {}
            // The price page: the owner's prices per million tokens by model,
            // multipliers by relay host, and what a local host is.
            "customPrices"
                if value.as_object().is_some_and(|prices| {
                    prices.len() <= 500
                        && prices.iter().all(|(model, price)| {
                            let rate = |key: &str| {
                                price[key].is_null()
                                    || price[key].as_f64().is_some_and(|v| {
                                        crate::pricing::per_million_to_pico(v).is_some()
                                    })
                            };
                            !model.is_empty()
                                && model.len() <= 300
                                && matches!(price["currency"].as_str(), Some("USD" | "CNY"))
                                && ["input", "output", "cacheRead", "cacheWrite"]
                                    .into_iter()
                                    .all(rate)
                        })
                }) => {}
            "customPlanPrices"
                if value.as_object().is_some_and(|plans| {
                    plans.len() <= 128
                        && plans.iter().all(|(id, price)| {
                            !id.is_empty()
                                && id.len() <= 200
                                && matches!(price["currency"].as_str(), Some("USD" | "CNY"))
                                && price["monthly"].as_f64().is_some_and(|v| {
                                    v.is_finite() && (0.0..=100_000.0).contains(&v)
                                })
                        })
                }) => {}
            "relayMultipliers"
                if value.as_object().is_some_and(|hosts| {
                    hosts.len() <= 64
                        && hosts.iter().all(|(host, times)| {
                            !host.is_empty()
                                && host.len() <= 260
                                && times.as_f64().is_some_and(|v| v > 0.0 && v <= 100.0)
                        })
                }) => {}
            "localKinds"
                if value.as_object().is_some_and(|hosts| {
                    hosts.len() <= 64
                        && hosts.iter().all(|(host, kind)| {
                            !host.is_empty()
                                && host.len() <= 260
                                && matches!(kind.as_str(), Some("model" | "gateway"))
                        })
                }) => {}
            // How far each agent's quota may be read, by agent id (agents
            // `quota_reading::SETTING`).
            "quotaReading" if agent_hud_agents::account::quota_reading::valid(value) => {}
            // How often each clock reads on its own (agents `pace::SETTING`).
            "quotaPace" if agent_hud_agents::account::pace::valid(value) => {}
            // The one way a provider's quota is read through, by provider id
            // (agents `ways::SETTING`), and whether its accounts show apart
            // or as one (agents `together::SETTING`).
            "apiProfiles" if crate::snapshot::apis::valid(value) => {}
            "quotaSource" if agent_hud_agents::account::ways::valid(value) => {}
            "quotaAccounts" if agent_hud_agents::account::together::valid(value) => {}
            // The relay addresses whose balance may be read with the key the
            // client already sends them (agents `relays::CONSENT`).
            "relayReading"
                if value.as_array().is_some_and(|hosts| {
                    hosts.len() <= 64
                        && hosts.iter().all(|host| {
                            host.as_str().is_some_and(|host| {
                                !host.is_empty()
                                    && host.len() <= 260
                                    && host.bytes().all(|b| b.is_ascii_graphic() && b != b'/')
                            })
                        })
                }) => {}
            _ => return Err("Unsupported setting or invalid value".into()),
        }
        Ok(())
    }

    pub(crate) fn reload_preferences(&mut self) -> Result<(), String> {
        if !self.settings_path.exists() {
            return Ok(());
        }
        let stored: Value =
            serde_json::from_slice(&fs::read(&self.settings_path).map_err(|e| e.to_string())?)
                .map_err(|e| format!("Preferences could not be read: {e}"))?;
        let previous_plan_prices = self.settings["customPlanPrices"].clone();
        if let Some(values) = stored["settings"].as_object() {
            for (key, value) in values {
                if self.settings.get(key).is_some() {
                    self.settings[key] = value.clone();
                }
            }
        }
        crate::client_switches::always_on(&mut self.settings);
        let repaired = preserve_local_quota_choice(&mut self.settings);
        self.requests.apply_settings(&self.settings);
        self.apply_user_prices();
        if self.settings["customPlanPrices"] != previous_plan_prices {
            self.statistics.revision = self.statistics.revision.wrapping_add(1);
        }
        let enabled = serde_json::from_value(stored["providers"].clone())
            .map_err(|e| format!("Provider preferences could not be read: {e}"))?;
        if self.enabled != enabled {
            self.enabled = enabled;
            self.usage_projection = None;
            self.meters.view = None;
        }
        if repaired {
            self.save()?;
        }
        Ok(())
    }

    pub(crate) fn save(&self) -> Result<(), String> {
        let parent = self
            .settings_path
            .parent()
            .ok_or("Invalid settings location")?;
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        let bytes =
            serde_json::to_vec_pretty(&json!({"settings":self.settings,"providers":self.enabled}))
                .map_err(|e| e.to_string())?;
        let temporary = self.settings_path.with_extension("json.tmp");
        fs::write(&temporary, bytes)
            .and_then(|_| fs::rename(temporary, &self.settings_path))
            .map_err(|e| e.to_string())
    }
}

/// Whether the client with this id has a hook that goes in only once the
/// user turns it on.
pub(crate) fn opts_in(id: &str) -> bool {
    agent_hud_agents::hooks::hooks_by_id(id).is_some_and(agent_hud_agents::hooks::Hooks::opt_in)
}

/// A folder as the person wrote it for starts: absolute, or `~` and under it.
fn start_folder(folder: &str) -> bool {
    folder.len() <= 1024
        && folder.trim() == folder
        && !folder.contains('\0')
        && (folder == "~" || folder.starts_with("~/") || Path::new(folder).is_absolute())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_folders_persist_and_take_only_absolute_or_home_paths_once() {
        let home = tempfile::tempdir().unwrap();
        let mut core = AgentHudCore::new(vec![], home.path().to_owned());
        let absolute = home.path().join("work").to_string_lossy().into_owned();
        let folders = json!(["~/project", "~", absolute]);
        core.apply_setting("agentStartFolders", &folders).unwrap();
        let reopened = AgentHudCore::new(vec![], home.path().to_owned());
        assert_eq!(reopened.settings["agentStartFolders"], folders);
        core.apply_setting("agentStartFolders", &json!([])).unwrap();
        for invalid in [
            json!(["relative/folder"]),
            json!(["~project"]),
            json!([" ~/project"]),
            json!(["~/project", "~/project"]),
            json!([""]),
            json!([7]),
            json!("~/project"),
        ] {
            assert!(
                core.apply_setting("agentStartFolders", &invalid).is_err(),
                "{invalid}"
            );
            assert_eq!(core.settings["agentStartFolders"], json!([]));
        }
    }

    #[test]
    fn quota_display_defaults_to_consumed_and_persists_only_supported_choices() {
        let home = tempfile::tempdir().unwrap();
        let mut core = AgentHudCore::new(vec![], home.path().to_owned());
        assert_eq!(core.settings["quotaDisplay"], "consumed");
        core.apply_setting("quotaDisplay", &json!("remaining"))
            .unwrap();
        let reopened = AgentHudCore::new(vec![], home.path().to_owned());
        assert_eq!(reopened.settings["quotaDisplay"], "remaining");
        for invalid in [json!("used"), json!(""), json!(true), json!(null)] {
            assert!(core.apply_setting("quotaDisplay", &invalid).is_err());
            assert_eq!(core.settings["quotaDisplay"], "remaining");
        }
        core.apply_setting("quotaDisplay", &json!("consumed"))
            .unwrap();
        assert_eq!(core.settings["quotaDisplay"], "consumed");
    }

    #[test]
    fn gemini_window_access_is_opt_in_and_persists() {
        let home = tempfile::tempdir().unwrap();
        let key = agent_hud_agents::gemini::WINDOW_ACCESS;
        let mut core = AgentHudCore::new(vec![], home.path().into());
        assert!(!core.gemini_window_enabled());
        assert!(core.apply_setting(key, &json!("true")).is_err());
        core.apply_setting(key, &json!(true)).unwrap();
        let mut reopened = AgentHudCore::new(vec![], home.path().into());
        assert!(reopened.gemini_window_enabled());
        reopened.apply_setting(key, &json!(false)).unwrap();
        assert!(!reopened.gemini_window_enabled());
        assert!(reopened.agent_on("gemini"));
    }

    #[test]
    fn grok_bot_sign_in_requires_an_explicit_boolean_and_persists() {
        let home = tempfile::tempdir().unwrap();
        let mut core = AgentHudCore::new(vec![], home.path().to_owned());
        let key = agent_hud_agents::grok::account::CONSENT;
        assert_eq!(core.settings[key], false);
        assert!(core.apply_setting(key, &json!("true")).is_err());
        core.apply_setting(key, &json!(true)).unwrap();
        let reopened = AgentHudCore::new(vec![], home.path().to_owned());
        assert_eq!(reopened.settings[key], true);
    }

    #[test]
    fn quota_reading_levels_persist_and_reject_unknown_levels() {
        let home = tempfile::tempdir().unwrap();
        let mut core = AgentHudCore::new(vec![], home.path().to_owned());
        assert_eq!(core.settings["quotaReading"], json!({}));
        let levels = json!({"claude": "official", "cursor": "off"});
        core.apply_setting("quotaReading", &levels).unwrap();
        let reopened = AgentHudCore::new(vec![], home.path().to_owned());
        assert_eq!(reopened.settings["quotaReading"], levels);
        for invalid in [
            json!({"claude": "sometimes"}),
            json!(["claude"]),
            json!(null),
        ] {
            assert!(core.apply_setting("quotaReading", &invalid).is_err());
            assert_eq!(core.settings["quotaReading"], levels);
        }
    }

    /// The UI's existing set_setting entry point must commit the source
    /// and the old reader's disabling preference in the same file.
    #[test]
    fn external_quota_selection_preserves_the_legacy_off_guard() {
        let home = tempfile::tempdir().unwrap();
        let mut core = AgentHudCore::new(vec![], home.path().to_owned());
        let set = |core: &mut AgentHudCore, key: &str, value: Value| {
            core.request("set_setting", json!({"key":key,"value":value}))
        };
        set(
            &mut core,
            "quotaReading",
            json!({"claude":"full","codex":"official"}),
        )
        .unwrap();
        set(
            &mut core,
            "quotaSource",
            json!({"claude":"external-file","codex":"cli"}),
        )
        .unwrap();
        let saved: Value =
            serde_json::from_slice(&std::fs::read(home.path().join("settings.json")).unwrap())
                .unwrap();
        assert_eq!(saved["settings"]["quotaSource"]["claude"], "external-file");
        assert_eq!(
            saved["settings"]["quotaReading"],
            json!({"claude":"off","codex":"official"})
        );
        assert_eq!(saved["settings"]["quotaSource"]["codex"], "cli");
        let mut reopened = AgentHudCore::new(vec![], home.path().to_owned());
        assert_eq!(reopened.settings["quotaReading"]["claude"], "off");
        // A stale Settings window or imported preference cannot reopen the
        // authenticated reader while the local source remains selected.
        set(
            &mut reopened,
            "quotaReading",
            json!({"claude":"full","codex":"off"}),
        )
        .unwrap();
        assert_eq!(
            reopened.settings["quotaReading"],
            json!({"claude":"off","codex":"off"})
        );
        set(
            &mut reopened,
            "quotaSource",
            json!({"claude":"auto","codex":"cli"}),
        )
        .unwrap();
        assert_eq!(reopened.settings["quotaReading"]["claude"], "off");
        // Authenticated access may resume only by an explicit level change.
        set(
            &mut reopened,
            "quotaReading",
            json!({"claude":"official","codex":"off"}),
        )
        .unwrap();
        assert_eq!(reopened.settings["quotaReading"]["claude"], "official");
    }

    #[test]
    fn external_quota_legacy_preview_and_initial_preferences_are_repaired() {
        let home = tempfile::tempdir().unwrap();
        let saved = json!({"settings":{"quotaSource":{"claude":"external-file"},"quotaReading":{"claude":"full","codex":"official"}},"providers":{}});
        std::fs::write(home.path().join("settings.json"), saved.to_string()).unwrap();
        let core = AgentHudCore::new(vec![], home.path().to_owned());
        assert_eq!(
            core.settings["quotaReading"],
            json!({"claude":"off","codex":"official"})
        );
        let repaired: Value =
            serde_json::from_slice(&std::fs::read(home.path().join("settings.json")).unwrap())
                .unwrap();
        assert_eq!(repaired["settings"]["quotaReading"]["claude"], "off");

        let home = tempfile::tempdir().unwrap();
        let mut core = AgentHudCore::new(vec![], home.path().to_owned());
        assert!(core.seed_initial_preferences(&saved).unwrap());
        assert_eq!(core.settings["quotaReading"]["claude"], "off");
        assert_eq!(core.settings["quotaReading"]["codex"], "official");
    }

    #[test]
    fn external_quota_is_selectable_before_the_first_manual_read() {
        let home = tempfile::tempdir().unwrap();
        let mut core = AgentHudCore::new(vec![], home.path().to_owned());
        core.set_provider_discovery(vec![ProviderDiscovery {
            id: "claude".into(),
            installed: true,
            ..Default::default()
        }]);
        core.apply_setting("quotaPace", &json!({"claude":{"every":"manual"}}))
            .unwrap();
        let snapshot = core.request("snapshot", json!({})).unwrap();
        let row = snapshot["providers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == "claude")
            .unwrap();
        let sources = &row["accountStatus"]["quotaSources"];
        assert_eq!(sources["choice"], "auto");
        assert!(sources["choices"]
            .as_array()
            .unwrap()
            .contains(&json!("external-file")));
    }

    #[test]
    fn quota_edits_from_the_same_snapshot_preserve_the_other_agents_choice() {
        let home = tempfile::tempdir().unwrap();
        let mut core = AgentHudCore::new(vec![], home.path().to_owned());
        for (key, earlier, chosen, other) in [
            ("quotaReading", "full", "off", "official"),
            ("quotaSource", "cli", "external-file", "cli"),
        ] {
            // Both edits began with the same UI snapshot.
            for (provider, value) in [
                ("claude", json!({"claude":chosen})),
                ("codex", json!({"claude":earlier, "codex":other})),
            ] {
                core.request(
                    "set_setting",
                    json!({"key":key,"provider":provider,"value":value}),
                )
                .unwrap();
            }
            assert_eq!(core.settings[key], json!({"claude":chosen,"codex":other}));
        }
        let reopened = AgentHudCore::new(vec![], home.path().to_owned());
        assert_eq!(reopened.settings["quotaReading"]["claude"], "off");
        assert_eq!(reopened.settings["quotaSource"]["claude"], "external-file");
    }

    #[test]
    fn external_quota_failed_save_keeps_both_prior_preferences() {
        let home = tempfile::tempdir().unwrap();
        let mut core = AgentHudCore::new(vec![], home.path().to_owned());
        core.apply_setting("quotaReading", &json!({"claude":"official"}))
            .unwrap();
        let before = std::fs::read(home.path().join("settings.json")).unwrap();
        std::fs::create_dir(home.path().join("settings.json.tmp")).unwrap();
        assert!(core
            .apply_setting("quotaSource", &json!({"claude":"external-file"}))
            .is_err());
        assert_eq!(core.settings["quotaReading"]["claude"], "official");
        assert!(core.settings["quotaSource"]["claude"].is_null());
        assert_eq!(
            std::fs::read(home.path().join("settings.json")).unwrap(),
            before
        );
    }

    /// The way a provider's quota is read through and whether its accounts
    /// show as one are kept by provider, and nothing else is taken.
    #[test]
    fn a_quotas_way_and_its_accounts_as_one_persist_by_provider() {
        let home = tempfile::tempdir().unwrap();
        let mut core = AgentHudCore::new(vec![], home.path().to_owned());
        assert_eq!(core.settings["quotaSource"], json!({}));
        assert_eq!(core.settings["quotaAccounts"], json!({}));
        let ways = json!({"claude": "desktop", "codex": "auto"});
        let accounts = json!({"claude": "merged", "codex": "apart"});
        core.apply_setting("quotaSource", &ways).unwrap();
        core.apply_setting("quotaAccounts", &accounts).unwrap();
        let reopened = AgentHudCore::new(vec![], home.path().to_owned());
        assert_eq!(reopened.settings["quotaSource"], ways);
        assert_eq!(reopened.settings["quotaAccounts"], accounts);
        for invalid in [json!({"claude": 1}), json!(["claude"]), json!(null)] {
            assert!(core.apply_setting("quotaSource", &invalid).is_err());
            assert!(core.apply_setting("quotaAccounts", &invalid).is_err());
        }
        assert!(core
            .apply_setting("quotaAccounts", &json!({"claude": "both"}))
            .is_err());
        assert_eq!(core.settings["quotaSource"], ways);
        assert_eq!(core.settings["quotaAccounts"], accounts);
    }

    /// A quota way an earlier build saved is read back as the engine it
    /// reads for where it is all that engine reads by; any other is kept as
    /// it was.
    #[test]
    fn a_saved_quota_way_comes_back_as_its_engine() {
        let home = tempfile::tempdir().unwrap();
        let saved = json!({"settings": {"quotaSource":
            {"antigravity": "languageServer", "codex": "pi", "claude": "smart"}}, "providers": {}});
        std::fs::write(home.path().join("settings.json"), saved.to_string()).unwrap();
        let core = AgentHudCore::new(vec![], home.path().to_owned());
        assert_eq!(
            core.settings["quotaSource"],
            json!({"antigravity": "desktop", "codex": "pi", "claude": "smart"})
        );
    }

    #[test]
    fn each_agent_is_offered_the_quota_reading_levels_that_read_differently_for_it() {
        let home = tempfile::tempdir().unwrap();
        let mut core = AgentHudCore::new(vec![], home.path().to_owned());
        let levels = json!({"claude": "official", "cursor": "local"});
        core.apply_setting("quotaReading", &levels).unwrap();
        let snapshot = core.request("snapshot", json!({})).unwrap();
        let offered = |id: &str| {
            snapshot["providers"]
                .as_array()
                .unwrap()
                .iter()
                .find(|row| row["id"] == id)
                .unwrap()["quotaReading"]
                .clone()
        };
        assert_eq!(
            offered("claude"),
            json!({"choices": ["off", "official", "full"], "level": "official"})
        );
        // Not offered its own app alone: a saved one counts as the next down.
        assert_eq!(
            offered("cursor"),
            json!({"choices": ["off", "full"], "level": "off"})
        );
        assert_eq!(offered("codex")["level"], "full");
        assert!(offered("copilot").is_null() && offered("qwen").is_null());
    }

    #[test]
    fn account_source_paths_persist_and_reject_invalid_entries() {
        for key in ["codexHomes", "claudeHomes", "antigravityCliSettings"] {
            let home = tempfile::tempdir().unwrap();
            let mut core = AgentHudCore::new(vec![], home.path().to_owned());
            assert_eq!(core.settings[key], json!([]));
            let homes = json!(["/work/codex-personal", "~/.codex-work"]);
            core.apply_setting(key, &homes).unwrap();
            let reopened = AgentHudCore::new(vec![], home.path().to_owned());
            assert_eq!(reopened.settings[key], homes);
            for invalid in [
                json!(null),
                json!("/work/codex"),
                json!([null]),
                json!([""]),
                json!([" "]),
                json!([" /work/codex"]),
                json!(["/work/codex "]),
                json!(["/work/\0codex"]),
            ] {
                assert!(core.apply_setting(key, &invalid).is_err());
                assert_eq!(core.settings[key], homes);
            }
            core.apply_setting(key, &json!([])).unwrap();
            assert_eq!(core.settings[key], json!([]));
        }
    }

    /// How see-through the picture is stays between solid and clear; a number
    /// outside that, or one that is not a number at all, is refused.
    #[test]
    fn a_background_pictures_transparency_persists_and_stays_between_solid_and_clear() {
        let home = tempfile::tempdir().unwrap();
        let mut core = AgentHudCore::new(vec![], home.path().to_owned());
        assert_eq!(core.settings["appBackgroundOpacity"], json!(0.5));
        core.apply_setting("appBackgroundOpacity", &json!(0.25))
            .unwrap();
        let reopened = AgentHudCore::new(vec![], home.path().to_owned());
        assert_eq!(reopened.settings["appBackgroundOpacity"], json!(0.25));
        for valid in [json!(0.0), json!(1.0)] {
            core.apply_setting("appBackgroundOpacity", &valid).unwrap();
            assert_eq!(core.settings["appBackgroundOpacity"], valid);
        }
        core.apply_setting("appBackgroundOpacity", &json!(0.25))
            .unwrap();
        for invalid in [
            json!(-0.1),
            json!(1.1),
            json!("0.5"),
            json!(null),
            json!(true),
        ] {
            assert!(
                core.apply_setting("appBackgroundOpacity", &invalid)
                    .is_err(),
                "{invalid}"
            );
            assert_eq!(core.settings["appBackgroundOpacity"], json!(0.25));
        }
    }

    /// The colours that do not tell levels apart by hue are off until the
    /// person turns them on, and nothing but off and on is taken.
    #[test]
    fn colour_blind_colours_default_to_off_and_take_only_off_and_on() {
        let home = tempfile::tempdir().unwrap();
        let mut core = AgentHudCore::new(vec![], home.path().to_owned());
        assert_eq!(core.settings["colorblindMode"], "off");
        core.apply_setting("colorblindMode", &json!("on")).unwrap();
        let reopened = AgentHudCore::new(vec![], home.path().to_owned());
        assert_eq!(reopened.settings["colorblindMode"], "on");
        for invalid in [json!("yes"), json!(""), json!(true), json!(null), json!(1)] {
            assert!(
                core.apply_setting("colorblindMode", &invalid).is_err(),
                "{invalid}"
            );
            assert_eq!(core.settings["colorblindMode"], "on");
        }
        core.apply_setting("colorblindMode", &json!("off")).unwrap();
        assert_eq!(core.settings["colorblindMode"], "off");
    }

    #[test]
    fn opt_in_approvals_start_empty_and_take_only_clients_whose_hook_waits_for_the_user() {
        let home = tempfile::tempdir().unwrap();
        let mut core = AgentHudCore::new(vec![], home.path().to_owned());
        assert_eq!(core.settings["optInApprovals"], json!([]));
        assert!(core.opt_in_approvals().is_empty());
        core.apply_setting("optInApprovals", &json!(["copilot"]))
            .unwrap();
        let reopened = AgentHudCore::new(vec![], home.path().to_owned());
        assert_eq!(reopened.opt_in_approvals(), ["copilot"]);
        for invalid in [
            json!(null),
            json!(true),
            json!("copilot"),
            json!([1]),
            json!(["copilot", "copilot"]),
            // Claude Code's approval hook goes in with client hooks already.
            json!(["claude"]),
            json!(["not-a-client"]),
            json!(["Copilot"]),
        ] {
            assert!(
                core.apply_setting("optInApprovals", &invalid).is_err(),
                "{invalid}"
            );
            assert_eq!(core.opt_in_approvals(), ["copilot"]);
        }
        core.apply_setting("optInApprovals", &json!([])).unwrap();
        assert!(core.opt_in_approvals().is_empty());
    }

    #[test]
    fn opt_in_approvals_read_from_the_file_keep_only_clients_whose_hook_waits_for_the_user() {
        let home = tempfile::tempdir().unwrap();
        fs::write(
            home.path().join("settings.json"),
            br#"{"settings":{"optInApprovals":["claude",7,"copilot"]},"providers":{}}"#,
        )
        .unwrap();
        let core = AgentHudCore::new(vec![], home.path().to_owned());
        assert_eq!(core.opt_in_approvals(), ["copilot"]);
    }

    #[test]
    fn old_preferences_without_quota_display_keep_the_consumed_default() {
        let home = tempfile::tempdir().unwrap();
        fs::write(
            home.path().join("settings.json"),
            br#"{"settings":{"language":"en"},"providers":{}}"#,
        )
        .unwrap();
        let core = AgentHudCore::new(vec![], home.path().to_owned());
        assert_eq!(core.settings["language"], "en");
        assert_eq!(core.settings["quotaDisplay"], "consumed");
    }

    #[test]
    fn a_new_copy_starts_the_guide_and_an_older_one_is_known_to_be_in_use() {
        let home = tempfile::tempdir().unwrap();
        let mut core = AgentHudCore::new(vec![], home.path().to_owned());
        assert!(core.settings["guide"]["since"].as_u64().unwrap() > 0);
        assert_eq!(core.settings["guide"]["seen"], "");
        let finished = json!({"since": 5, "seen": "0.6.2", "step": "", "star": "done"});
        core.apply_setting("guide", &finished).unwrap();
        let reopened = AgentHudCore::new(vec![], home.path().to_owned());
        assert_eq!(reopened.settings["guide"], finished);
        for invalid in [
            json!({"since": 5, "seen": "0.6.2", "step": ""}),
            json!({"since": -1, "seen": "", "step": "", "star": ""}),
            json!({"since": 5, "seen": 2, "step": "", "star": ""}),
            json!(null),
        ] {
            assert!(core.apply_setting("guide", &invalid).is_err());
        }

        let older = tempfile::tempdir().unwrap();
        fs::write(
            older.path().join("settings.json"),
            r#"{"settings":{"language":"en"},"providers":{}}"#,
        )
        .unwrap();
        let core = AgentHudCore::new(vec![], older.path().to_owned());
        assert_eq!(core.settings["guide"]["since"], 0);
        assert_eq!(core.settings["guide"]["seen"], "");
    }
}
