//! `list_sessions`: the sessions a message can go to, and which take one now.
use super::*;

impl Messaging {
    /// The Claude Code and DeepSeek Harness sessions whose plugin checked in
    /// lately.
    pub(crate) fn loaded(&self) -> std::collections::BTreeSet<String> {
        loaded_plugins(&self.clients, None)
    }
}

/// A delivery uses the current targets. A detached listing checks only its
/// snapshot and never publishes those targets back to the senders.
pub(super) fn loaded_plugins(
    clients: &LocalClients,
    snapshot: Option<Vec<SessionTarget>>,
) -> std::collections::BTreeSet<String> {
    let now = std::time::SystemTime::now();
    let plugin = |p| matches!(p, Provider::Claude | Provider::DeepSeek);
    let rows = match snapshot {
        None => clients.targets_for(now, plugin),
        Some(targets) => clients.check_targets(
            now,
            targets
                .into_iter()
                .filter(|target| target.parent_id.is_none() && plugin(target.provider))
                .collect(),
        ),
    };
    rows.into_iter()
        .filter(|row| row.reachable == Some(true))
        .map(|row| row.target.session_id)
        .collect()
}

impl Discovery {
    pub(super) fn start_folders(&self, host: &Host<'_>) -> serde_json::Map<String, Value> {
        // The clients `start_session` starts; the phone and the person's own
        // window also start Pi and OpenCode (`Starts::Person`).
        let mut folders: serde_json::Map<String, Value> = self
            .starts
            .offers_kept(
                &all_sessions(host.snapshot),
                By::Agent,
                &self.preferences.start_folders,
            )
            .into_iter()
            .filter(|offer| offer.provider.abilities().starts == Starts::Agents)
            .map(|offer| {
                let levels = self.starts.permission_levels_in(offer.provider, offer.app == "desktop");
                let mut start = json!({"folders":offer.folders,"withoutFolder":offer.without_folder,"app":offer.app});
                if !levels.is_empty() {
                    start["permissions"] = json!(levels);
                    start["defaultPermission"] =
                        json!(offer.permissions.iter().find(|level| level.default).map(|level| &level.id));
                }
                (offer.provider.as_str().to_owned(), start)
            })
            .collect();
        if let Some(hub) = &self.custom_bridge {
            for agent in hub.connected_agents() {
                let info = hub.agent_info(&agent.agent_id).unwrap_or(agent);
                if info.capabilities.start || info.capabilities.send {
                    folders.insert(
                        info.agent_id,
                        json!({
                            "name": info.name,
                            "app": "plugin",
                            "folders": [],
                            "withoutFolder": true,
                        }),
                    );
                }
            }
        }
        folders
    }
}

/// Listing and delivery use the same checks, with the settings of their own call.
pub(crate) trait Routes {
    fn clients(&self) -> &LocalClients;
    fn preferences(&self) -> &Preferences;
    fn places(&self) -> &Places;

    fn never_reached(&self, client: &str, id: &str, language: Language) -> Option<String> {
        if Provider::parse(client).is_none() {
            return Some(words::other_client(language));
        }
        let agy = client == "antigravity" && self.clients().antigravity_out_of_reach(id, By::Agent);
        agy.then(|| words::antigravity_command_line(language))
    }

    /// Whether a message sent with `delivery: steer` would go into a turn of
    /// `id` in progress now: only a client that takes one
    /// (`Provider::takes_steer`), while a turn runs and waits on nothing: an
    /// Antigravity session while its language server's switch is on, or a
    /// Claude Code or DeepSeek Harness session whose plugin checked in and
    /// takes one. Read from the snapshot, so a send still finds out for
    /// itself (a headless Harness, for one, refuses it then).
    fn steerable(
        &self,
        client: &str,
        id: &str,
        session: &Value,
        loaded: &std::collections::BTreeSet<String>,
        language: Language,
    ) -> (bool, String) {
        let Some(provider) = Provider::parse(client).filter(|p| p.takes_steer()) else {
            return (false, words::steer_unsupported(language, client));
        };
        match state(session) {
            "waitingForApproval" => return (false, words::steer_waiting(language)),
            "idle" => return (false, words::steer_idle(language)),
            _ => {}
        }
        let enabled = match provider {
            Provider::Claude => self.preferences().claude && loaded.contains(id),
            Provider::DeepSeek => self.preferences().deepseek && loaded.contains(id),
            _ => true,
        };
        let open = enabled
            && self.preferences().takes_agents(client)
            && self
                .clients()
                .turn_controls_for(provider, id, By::Agent)
                .steer;
        if open {
            (true, words::steer_ready(language))
        } else {
            (false, words::steer_closed(language, client))
        }
    }

    /// Whether `client`'s session `id` takes messages but has no Agent HUD
    /// tools to reply with, while agents message each other: a DeepSeek
    /// Harness session whose host's entry for them is turned off, failed or
    /// never connected.
    fn without_tools(&self, client: &str, id: &str) -> bool {
        client == "deepseek"
            && self.preferences().enabled
            && self.preferences().deepseek
            && self.clients().deepseek_without_tools(id)
    }

    /// Why Agent HUD does not use `client` for `what` when `by` asks, where
    /// it has closed that (`delivery::Access`). `client` is the session's own
    /// source, so TRAE and TRAE CN are told apart.
    fn closed(&self, client: &str, what: Use, by: By, language: Language) -> Option<String> {
        // Another agent's message, wake or start: by the brand's own rule
        // and what the person chose for it.
        let between = matches!(what, Use::Messages | Use::Wake | Use::Starts);
        let agent = agent_hud_platform::brand::agent_of(client);
        if by == By::Agent && between && !self.preferences().takes_agents(agent) {
            return Some(words::agents_off(language, client));
        }
        let asked = Asked {
            by,
            agent: Some(client),
        };
        let access = self.clients().access();
        delivery::closed(access, Provider::parse(client)?, what, asked)
            .map(|rule| words::closed(language, access.why(rule), what, client))
    }

    /// Whether the session takes a message from `by` now, and why not or how.
    /// `rows` is the session's snapshot row and the snapshot itself.
    fn reachable(
        &self,
        (client, id): (&str, &str),
        by: By,
        loaded: &std::collections::BTreeSet<String>,
        rows: (&Value, &Value),
        language: Language,
    ) -> (Value, String) {
        let (available, _, why) = self.route((client, id), by, loaded, rows, language);
        (available, why)
    }

    /// Discovery and sending share the same refusal and routing checks.
    fn route(
        &self,
        (client, id): (&str, &str),
        by: By,
        loaded: &std::collections::BTreeSet<String>,
        rows: (&Value, &Value),
        language: Language,
    ) -> (Value, &'static str, String) {
        if let Some(reason) = self.closed(client, Use::Messages, by, language) {
            return (json!(false), reason::CLOSED, reason);
        }
        if client == "antigravity"
            && self.clients().antigravity_refusal(id)
                == Some(delivery::undelivered::LANGUAGE_SERVER_OFF)
        {
            return (json!(false), delivery::undelivered::LANGUAGE_SERVER_OFF, agent_hud_core::l10n::tr_in(language, "Interacting with Antigravity Desktop or IDE requires Language Server. Enable it in Settings → Agents → Antigravity."));
        }
        // One engine alone chosen, which cannot take it: as a send says.
        let engine = rows.0["clientId"].as_str();
        let chosen =
            Provider::parse(client).and_then(|p| self.clients().refused_by_choice(p, id, engine));
        if let Some(why) = chosen {
            return (
                json!(false),
                reason::UNREACHABLE,
                agent_hud_core::l10n::tr_in(language, why),
            );
        }
        let (available, why) = self.client_route((client, id), by, loaded, rows, language);
        let code = if available.is_null() {
            "unconfirmed"
        } else {
            reason::UNREACHABLE
        };
        (available, code, why)
    }

    fn client_route(
        &self,
        (client, id): (&str, &str),
        by: By,
        loaded: &std::collections::BTreeSet<String>,
        rows: (&Value, &Value),
        language: Language,
    ) -> (Value, String) {
        match client {
            "cursor" if self.clients().grok_build_session(id) => (json!(true), "Grok Build".into()),
            "grok-cli" => match self.clients().grok_route(id) {
                Some(agent_hud_platform::brand::model::Means::Hooks) => (json!(true), words::hook_running(language)),
                Some(_) => (json!(true), "Grok CLI · ACP".into()),
                None => (json!(false), words::grok_unavailable(language)),
            },
            "gemini" => (json!(self.clients().takes_words(Provider::Gemini,id)), "Gemini Desktop Chat · macOS Accessibility".into()),
            "claude" if !self.preferences().claude => (json!(false), CLAUDE_MESSAGES_OFF.into()),
            "claude" if loaded.contains(id) => (json!(true), words::claude_ready(language)),
            // The person's own message takes it over first.
            "claude" if by != By::Agent && self.clients().would_take_over(Provider::Claude, id) => {
                (json!(true), words::claude_ready(language))
            }
            "claude" if self.clients().asleep(Provider::Claude, id) => (
                Value::Null,
                agent_hud_core::l10n::tr_in(language, "Claude Desktop is waiting for your first message in this session. Queued messages will follow it."),
            ),
            "claude" => (json!(false), words::claude_not_loaded(language)),
            "deepseek" if !self.preferences().deepseek => {
                (json!(false), DEEPSEEK_MESSAGES_OFF.into())
            }
            // Words go in, but no tool is there to reply with.
            "deepseek"
                if loaded.contains(id) && by == By::Agent && self.without_tools(client, id) =>
            {
                let ready = words::deepseek_ready(language);
                (
                    json!(true),
                    format!("{ready} {}", words::deepseek_no_tools(language)),
                )
            }
            "deepseek" if loaded.contains(id) => (json!(true), words::deepseek_ready(language)),
            "deepseek" => (json!(false), words::deepseek_not_loaded(language)),
            "antigravity" if self.clients().gemini_antigravity(id) => {
                (json!(true), "Gemini Desktop · Antigravity · macOS Accessibility".into())
            }
            "antigravity" if self.clients().antigravity_out_of_reach(id, by) => {
                (json!(false), words::antigravity_command_line(language))
            }
            "antigravity" if by != By::Agent && self.clients().would_take_over(Provider::Antigravity, id) => {
                (json!(true), "Antigravity CLI · ACP".into())
            }
            // One Agent HUD started goes to its agy server, whatever the
            // language server's switch says.
            "antigravity" if self.clients().to_server(Provider::Antigravity, id) => {
                let ready = self.clients().managed_antigravity_ready(id);
                let reason = match ready {
                    Some(false) => agent_hud_core::l10n::tr_in(
                        language,
                        "Agent HUD does not drive Antigravity CLI here",
                    ),
                    _ => words::antigravity_started(language),
                };
                (json!(ready), reason)
            }
            // On its command line's route only its ACP server can say
            // whether it started the session.
            "antigravity" if self.clients().to_started_alone(Provider::Antigravity) => {
                (Value::Null, words::antigravity_started(language))
            }
            "antigravity" => (Value::Null, words::antigravity_waits(language)),
            // Pi and OpenCode: Agent HUD's observer in the client takes it.
            _ if Provider::parse(client).is_some_and(Provider::uses_observer) => {
                let name = words::client_name(client);
                if Provider::parse(client).is_some_and(|p| self.clients().hook_waiting(p, id)) {
                    (json!(true), words::observer_ready(language, name))
                } else {
                    (Value::Null, words::observer_closed(language, name))
                }
            }
            _ if Provider::parse(client).is_some_and(Provider::uses_hook_channel) => {
                let provider = provider(client);
                let waiting = self.clients().hook_waiting(provider, id);
                let prompted = wake::prompted(rows.0);
                let opens = wake::idle_folder(rows.0).is_some()
                    && self.clients().may_wake(provider, id, &prompted, by);
                let over_kap = self.clients().over_kap(provider);
                let way = opens.then_some(if over_kap { Way::Kap } else { Way::Acp });
                let (reachable, reason) = hook_reachable(client, rows, waiting, way, language);
                // Over KAP, what stops it is the route or a Kimi Code that
                // does not run, whoever asks.
                if over_kap {
                    return match self.clients().kap_off(provider) {
                        Some(off) if reachable.is_null() => {
                            let off = words::kap_off(language, off);
                            (reachable, words::acp_off(language, "Kimi Code", &off))
                        }
                        _ => (reachable, reason),
                    };
                }
                // Closed to whoever asks, it is not for a proof or the
                // helper to open: the message waits for the next turn's end.
                let closed = self.clients().wake_closed(provider, by);
                if !provider.over_acp() || !reachable.is_null() || closed {
                    return (reachable, reason);
                }
                // Idle, and not opened over ACP: the session is not proven
                // to be one that may be, or it cannot be now.
                let name = delivery::acp::name(provider);
                let client = self.clients().proven_client(provider, id, &prompted);
                match (client, self.clients().acp_off(provider)) {
                    (delivery::Client::Cli, Some(off)) => {
                        (reachable, words::acp_off(language, name, &off))
                    }
                    (delivery::Client::Other, None) if self.clients().wakes_over_acp(provider) => {
                        (reachable, words::acp_unproven(language, name))
                    }
                    _ => (reachable, reason),
                }
            }
            // Codex.
            _ => self.places().codex_reachable(id, rows.0, language),
        }
    }
}

/// A client whose own stop hook takes a message (`Provider::uses_hook_channel`):
/// it does so when one of the session's turns ends, and only once the
/// client is seen running Agent HUD's hooks (`hooks.at`), for this session or another of
/// the same client in the last week. Only a rewake hook waiting in the
/// session (`waiting`, Qoder CLI's) starts a turn in an idle one, or Agent
/// HUD itself, which opens an idle session proven to be the command line's
/// over its ACP server (`acp`, which says it may now; `wake`).
/// How Agent HUD opens an idle session of a hook client: its KAP server
/// (Kimi Code) or its ACP server.
#[derive(Clone, Copy)]
enum Way {
    Kap,
    Acp,
}

fn hook_reachable(
    client: &str,
    (session, snapshot): (&Value, &Value),
    waiting: bool,
    way: Option<Way>,
    language: Language,
) -> (Value, String) {
    if waiting {
        return (json!(true), words::hook_waiting(language));
    }
    let name = discovery::split_client(session, client)
        .map_or_else(|| words::client_name(client), |engine| engine.name);
    // Not "no hooks seen", which reads as a setup gone wrong (Open #115).
    if !agent_hud_platform::hooks::launches_here(client) {
        let system = agent_hud_platform::hooks::system_name();
        return (
            json!(false),
            words::hook_unsupported(language, name, system),
        );
    }
    // The state the hooks saw: a client's live status may be off for display.
    let running = session["hooks"]["state"] == "running" || session["state"] == "running";
    match way {
        Some(Way::Kap) if !running => return (json!(true), words::kap_ready(language)),
        Some(Way::Acp) if !running => {
            let name = delivery::acp::name(provider(client));
            return (json!(true), words::acp_ready(language, name));
        }
        _ => {}
    }
    let week_ago = chrono::Utc::now() - chrono::Duration::days(7);
    let recent = |row: &Value| {
        row["hooks"]["at"]
            .as_str()
            .and_then(|at| chrono::DateTime::parse_from_rfc3339(at).ok())
            .is_some_and(|at| at >= week_ago)
    };
    let family = |source: &str| Provider::parse(source).map(Provider::as_str);
    let hooked = recent(session)
        || snapshot["sessions"].as_array().is_some_and(|rows| {
            rows.iter()
                .any(|row| row["source"].as_str().and_then(family) == family(client) && recent(row))
        });
    if !hooked {
        return (json!(false), words::hook_unseen(language, name));
    }
    if running {
        (json!(true), words::hook_running(language))
    } else if delivery::wakes_idle(client) {
        (Value::Null, words::hook_not_waiting(language, name))
    } else {
        (Value::Null, words::hook_idle(language, name))
    }
}

#[cfg(test)]
mod hook_tests {
    use super::*;

    /// Where `client`'s hooks have no launch on this system yet (Kimi's and
    /// Qoder's on Windows), its sessions say so instead of waiting for
    /// hooks: true there, after checking that answer.
    fn unsupported_here(client: &str, session: &Value, snapshot: &Value) -> bool {
        if agent_hud_platform::hooks::launches_here(client) {
            return false;
        }
        let (reachable, reason) =
            hook_reachable(client, (session, snapshot), false, None, Language::En);
        assert_eq!(reachable, json!(false));
        let system = agent_hud_platform::hooks::system_name();
        assert!(reason.contains(system), "{reason}");
        true
    }

    #[test]
    fn a_hook_client_session_is_reachable_while_its_hooks_see_a_turn_run() {
        let now = chrono::Utc::now().to_rfc3339();
        // Live status off for display: the session reads idle and has no
        // live facts, but its hooks still say what they saw.
        let running = json!({"id":"kimi:session_a:main","source":"kimi","state":"idle","liveFacts":null,"hooks":{"at":now,"pids":[1],"state":"running"}});
        let idle = json!({"id":"kimi:session_b:main","source":"kimi","state":"idle","hooks":{"at":now,"pids":[2],"state":"idle"}});
        let unseen = json!({"id":"trae:c","source":"trae","state":"idle"});
        let snapshot = json!({"sessions":[running.clone(), idle.clone(), unseen.clone()]});
        if unsupported_here("kimi", &running, &snapshot) {
            return;
        }
        assert_eq!(
            hook_reachable("kimi", (&running, &snapshot), false, None, Language::En).0,
            json!(true)
        );
        let (reachable, reason) =
            hook_reachable("kimi", (&idle, &snapshot), false, None, Language::En);
        assert_eq!(reachable, Value::Null);
        assert!(reason.contains("next turn"), "{reason}");
        // Where Agent HUD drives Kimi over ACP, it opens the idle session.
        let (reachable, reason) = hook_reachable(
            "kimi",
            (&idle, &snapshot),
            false,
            Some(Way::Acp),
            Language::En,
        );
        assert_eq!(reachable, json!(true));
        assert!(reason.contains("over ACP"), "{reason}");
        let (_, reason) = hook_reachable(
            "kimi",
            (&running, &snapshot),
            false,
            Some(Way::Acp),
            Language::En,
        );
        assert!(reason.contains("current turn ends"), "{reason}");
        let (reachable, reason) =
            hook_reachable("trae", (&unseen, &snapshot), false, None, Language::En);
        assert_eq!(reachable, json!(false));
        assert!(reason.contains("TRAE Settings → Hooks"), "{reason}");
        // Another session of the same client proves its hooks run.
        let fresh = json!({"id":"kimi:session_d:main","source":"kimi","state":"idle"});
        assert_eq!(
            hook_reachable("kimi", (&fresh, &snapshot), false, None, Language::En).0,
            Value::Null
        );
    }

    #[test]
    fn an_idle_qoder_session_is_reachable_while_a_rewake_hook_waits_in_it() {
        let now = chrono::Utc::now().to_rfc3339();
        let idle =
            json!({"id":"q1","source":"qoder","state":"idle","hooks":{"at":now,"state":"idle"}});
        let snapshot = json!({"sessions":[idle.clone()]});
        let (reachable, reason) =
            hook_reachable("qoder", (&idle, &snapshot), true, None, Language::En);
        assert_eq!(reachable, json!(true));
        assert!(reason.contains("at once"), "{reason}");
        if unsupported_here("qoder", &idle, &snapshot) {
            return;
        }
        // No waiter: it says why, and waits for the session's next turn.
        let (reachable, reason) =
            hook_reachable("qoder", (&idle, &snapshot), false, None, Language::En);
        assert_eq!(reachable, Value::Null);
        assert!(reason.contains("interactive"), "{reason}");
        assert!(reason.contains("next turn"), "{reason}");
    }

    #[test]
    fn list_sessions_capabilities_and_client_features_agree_on_hook_clients() {
        let root = std::env::temp_dir().join(format!(
            "agent-hud-listing-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let clients = agent_hud_platform::delivery::LocalClients::new(
            agent_hud_platform::delivery::LocalClientPaths {
                claude_channel: root.join("claude"),
                codex_data: root.join("codex"),
                receipts: root.join("receipts"),
            },
            Vec::new(),
        )
        .unwrap();
        let capabilities = clients.capabilities();
        let features = agent_hud_platform::client_features::client_features();
        let now = chrono::Utc::now().to_rfc3339();
        for id in [
            "cursor",
            "trae",
            "trae-cn",
            "workbuddy",
            "codebuddy",
            "zcode",
            "qoder",
            "qoder-cn",
            "qoder-work",
            "kimi",
        ] {
            let provider = Provider::parse(id).unwrap();
            let launches = agent_hud_platform::hooks::launches_here(id);
            let cap = capabilities
                .iter()
                .find(|cap| cap.provider == provider)
                .unwrap();
            // A provider's capability speaks for its own client only: CodeBuddy
            // shares WorkBuddy's provider but does not yet launch its hooks on
            // Windows, and a provider's one answer cannot say both.
            if id == provider.as_str() {
                assert_eq!(cap.supported, launches, "{id} capability");
            }
            assert_eq!(
                features[id].contains(&"talk".to_owned()),
                launches,
                "{id} client_features"
            );
            let running = json!({
                "id": format!("{id}:s1"),
                "source": id,
                "state": "running",
                "hooks": {"at": now, "state": "running"},
            });
            let snapshot = json!({"sessions": [running.clone()]});
            let (reachable, _) =
                hook_reachable(id, (&running, &snapshot), false, None, Language::En);
            assert_eq!(reachable, json!(launches), "{id} hook_reachable");
        }
        let _ = std::fs::remove_dir_all(&root);
    }
}
