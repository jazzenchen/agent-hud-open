//! A single discovery surface for the live targets and the indexed session list.
use super::*;
use agent_hud_platform::brand::model;

/// A session can have a different display client from its delivery source.
pub(super) fn split_client(
    session: &Value,
    source: &str,
) -> Option<&'static agent_hud_core::split::Client> {
    agent_hud_core::split::split_off(session["clientId"].as_str()?)
        .filter(|client| client.source() == source)
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct Filters {
    client: Option<String>,
    scope: Option<String>,
    search: Option<String>,
    project: Option<String>,
    parent_id: Option<String>,
    agent_prioritized: Option<bool>,
    roots_only: Option<bool>,
    deliverable: Option<bool>,
    limit: Option<usize>,
    offset: usize,
}

impl Discovery {
    pub(super) fn list(
        &self,
        caller: Option<&Caller>,
        args: &Value,
        host: &Host<'_>,
        extras: &[Value],
    ) -> Result<Value> {
        let filters: Filters = serde_json::from_value(args.clone()).map_err(|e| e.to_string())?;
        let limit = filters.limit.unwrap_or(100);
        if !(1..=200).contains(&limit) {
            return Err("limit must be between 1 and 200".into());
        }
        // Grok Build and Cursor can refer to the same persisted id. Query
        // the shared index once, then select the requested client on each
        // page without changing the agent id used for delivery.
        let requested = filters.client.as_deref();
        let engine = requested.and_then(agent_hud_core::split::split_off);
        let source = engine.map(|e| e.source()).or(requested);
        let prioritize = filters.agent_prioritized.unwrap_or(true);
        let language = language(host.snapshot);
        let loaded = listing::loaded_plugins(
            &self.clients,
            Some(sessions_targets_with(host.snapshot, extras)),
        );
        let hosts = self.clients.session_hosts();
        let row = |session: &Value| {
            let id = session["id"].as_str()?;
            let client = session["source"].as_str()?;
            if engine.is_some_and(|e| session["clientId"] != e.id) {
                return None;
            }
            let own = caller.is_some_and(|caller| {
                same_identity((&caller.client, &caller.session_id), (client, id))
            });
            let (available, code, message) = if own {
                (json!(false), "self", words::to_self(language))
            } else if !self.preferences.enabled || !agent_on(host.snapshot, client) {
                (
                    json!(false),
                    delivery::undelivered::MESSAGES_OFF,
                    words::agents_off(language, client),
                )
            } else if !session["parentId"].is_null() {
                (json!(false), reason::SUB_AGENT, words::child(language))
            } else if session["archived"] == true && session["restores"] != true {
                (json!(false), "archived", words::still_archived(language))
            } else if self.custom_bridge_sendable(client) {
                (
                    json!(true),
                    "",
                    "Connected via Agent HUD custom bridge".into(),
                )
            } else if let Some(why) = self.never_reached(client, id, language) {
                (json!(false), reason::UNSUPPORTED, why)
            } else {
                self.route(
                    (client, id),
                    By::Agent,
                    &loaded,
                    (session, host.snapshot),
                    language,
                )
            };
            if filters
                .deliverable
                .is_some_and(|filter| available != filter)
            {
                return None;
            }
            let status = match available.as_bool() {
                Some(true) => "available",
                Some(false) => "unavailable",
                None => "unknown",
            };
            let surface = hosts
                .surface(client, id)
                .or_else(|| session["surface"].as_str());
            let owned = Provider::parse(client).is_some_and(|p| self.drivers.taken_over(p, id));
            let app = delivery::session_channel(client, surface, owned)
                .map(|v| json!(v))
                .or_else(|| {
                    // Some synthetic targets carry only an explicit engine id.
                    if client == "codex" || surface.is_some() {
                        return None;
                    }
                    let engine = session["clientId"].as_str()?;
                    model::of_engine(engine)?
                        .engine(engine)
                        .map(|e| json!(e.kind))
                });
            let (steerable, steer_reason) = if available == false {
                (false, message.clone())
            } else {
                self.steerable(client, id, session, &loaded, language)
            };
            let mut listed = json!({
                "id":id,"client":client,"app":app,"title":session["title"],
                "project":session["cwd"].as_str().or(session["project"].as_str()),
                "state":state(session),"model":session["model"].as_str().filter(|model| !model.is_empty()),
                "delivery":{"status":status,"reason":(available != true).then_some(code),"message":message},
                "steerable":steerable,"steerReason":steer_reason,
                "self":own,"updatedAt":session["updatedAt"],
            });
            if let Some(actual) = split_client(session, client) {
                listed["clientId"] = json!(actual.id);
                listed["clientName"] = json!(actual.name);
            }
            Some(listed)
        };
        let indexed = !self.preferences.enabled
            || filters.scope.as_deref().unwrap_or("recent") != "recent"
            || filters.parent_id.is_some()
            || filters.roots_only == Some(false);
        let (rows, next) = if indexed {
            if host.snapshot["settings"]["hudTools"] != true {
                return Err(
                    "Indexed sessions require HUD tools. Enable them in Agent HUD settings.".into(),
                );
            }
            let mut query = args.clone();
            let fields = query.as_object_mut().unwrap();
            fields.remove("deliverable");
            fields.insert("agentPrioritized".into(), json!(prioritize));
            fields.remove("client");
            if let Some(source) = source {
                fields.insert("source".into(), json!(source));
            }
            let page = (host.query)("sessions", query)?;
            let items = page["items"].as_array().ok_or("Missing indexed sessions")?;
            // This is the index's offset, even when no session on this page takes a message.
            (
                items.iter().filter_map(row).collect::<Vec<_>>(),
                page["nextOffset"].clone(),
            )
        } else {
            let search = filters
                .search
                .as_deref()
                .unwrap_or("")
                .trim()
                .to_lowercase();
            let project = filters
                .project
                .as_deref()
                .map(agent_hud_core::projects::normalize);
            let mut recent = sessions(host.snapshot)
                .chain(extras)
                .filter(|s| {
                    source.is_none_or(|c| s["source"] == c)
                        && (args.get("project").is_none()
                            || agent_hud_core::projects::project_id(
                                s["cwd"].as_str().or(s["project"].as_str()),
                            ) == project)
                        && (search.is_empty()
                            || [
                                "id",
                                "source",
                                "clientId",
                                "client",
                                "agentName",
                                "title",
                                "model",
                                "cwd",
                                "project",
                            ]
                            .iter()
                            .filter_map(|key| s[key].as_str())
                            .any(|value| value.to_lowercase().contains(&search)))
                })
                .collect::<Vec<_>>();
            recent.sort_by_key(|s| {
                (
                    prioritize && s["agentProject"] != true,
                    std::cmp::Reverse(s["updatedAt"].as_str()),
                )
            });
            let mut rows = recent
                .into_iter()
                .filter_map(row)
                .skip(filters.offset)
                .take(limit + 1)
                .collect::<Vec<_>>();
            let next = (rows.len() > limit).then(|| filters.offset + limit);
            rows.truncate(limit);
            (rows, json!(next))
        };
        let mut result = json!({"sessions":rows,"nextOffset":next});
        if self.preferences.enabled {
            result["startFolders"] = Value::Object(self.start_folders(host));
            result["passLimit"] = json!(self.preferences.limit);
            result["sendsAs"] = json!(if self.preferences.as_user {
                "user"
            } else {
                "labelled"
            });
        }
        Ok(result)
    }
}

#[cfg(all(test, unix))]
mod custom_bridge_discovery_tests {
    use super::*;
    use agent_hud_platform::delivery::{fixtures::StartFixture, LocalClientPaths};
    use agent_hud_platform::hooks::{custom_bridge, Hooks};
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixStream;
    use std::time::Duration;

    #[test]
    fn list_sessions_marks_connected_sendable_custom_bridge_as_available() {
        let fixture = StartFixture::new();
        let data = fixture.root.join("data");
        let mut hooks = Hooks::start(
            data.clone(),
            agent_hud_core::requests::Requests::default(),
            Arc::new(|| {}),
        )
        .unwrap();
        hooks
            .custom_agents(&json!({"change": {"id": "custom-muse", "name": "Muse"}}))
            .unwrap();
        hooks
            .custom_agents(&json!({"change": {"id": "custom-readonly", "name": "ReadOnly"}}))
            .unwrap();
        hooks.start_custom_bridge().unwrap();
        let hub = hooks.custom_bridge();

        let connect = |agent_id: &str, send_cap: bool| {
            let mut stream = UnixStream::connect(custom_bridge::socket_path(&data)).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut bytes = serde_json::to_vec(&json!({
                "type": "hello",
                "agent_id": agent_id,
                "name": agent_id,
                "version": 1,
                "capabilities": { "send": send_cap }
            }))
            .unwrap();
            bytes.push(b'\n');
            stream.write_all(&bytes).unwrap();
            stream.flush().unwrap();
            let mut line = String::new();
            assert!(reader.read_line(&mut line).unwrap() > 0);
            stream
        };

        let _muse_conn = connect("custom-muse", true);
        let _readonly_conn = connect("custom-readonly", false);

        let clients = Arc::new(
            LocalClients::new(
                LocalClientPaths {
                    claude_channel: fixture.root.join("claude-channel"),
                    codex_data: fixture.home().join(".codex"),
                    receipts: fixture.root.join("client-receipts"),
                },
                Vec::new(),
            )
            .unwrap(),
        );
        let mut messaging = Messaging::new(
            &data,
            Places {
                codex_data: fixture.home().join(".codex"),
                applications: Vec::new(),
                codex_command: false,
            },
            clients,
            fixture.starts(),
            Arc::new(|_| {}),
            Arc::new(|_| {}),
        )
        .with_custom_bridge(Arc::clone(&hub));

        let snapshot = json!({
            "settings": {},
            "sessions": [
                {
                    "id": "custom-muse:conv-1",
                    "source": "custom-muse",
                    "title": "Muse Chat",
                    "state": "idle",
                    "parentId": null,
                    "updatedAt": "2026-12-30T10:00:00Z"
                },
                {
                    "id": "custom-readonly:conv-2",
                    "source": "custom-readonly",
                    "title": "ReadOnly Chat",
                    "state": "idle",
                    "parentId": null,
                    "updatedAt": "2026-12-30T09:00:00Z"
                },
                {
                    "id": "custom-offline:conv-3",
                    "source": "custom-offline",
                    "title": "Offline Chat",
                    "state": "idle",
                    "parentId": null,
                    "updatedAt": "2026-12-30T08:00:00Z"
                }
            ]
        });
        let query = |_: &str, _: Value| -> Result<Value> { Ok(json!({})) };
        let host = Host {
            snapshot: &snapshot,
            query: &query,
            conversations: None,
        };

        // 1. deliverable: true -> returns ONLY custom-muse:conv-1 with status "available"
        let deliverable = messaging
            .call(
                &json!({
                    "name": "list_sessions",
                    "arguments": { "deliverable": true }
                }),
                &host,
                0,
            )
            .unwrap();
        let sessions = deliverable["sessions"].as_array().unwrap();
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0]["id"], "custom-muse:conv-1");
        assert_eq!(sessions[0]["delivery"]["status"], "available");
        assert!(sessions[0]["delivery"]["reason"].is_null());

        // 2. unfiltered -> readonly & offline custom sessions are "unavailable"
        let all = messaging
            .call(
                &json!({
                    "name": "list_sessions",
                    "arguments": {}
                }),
                &host,
                0,
            )
            .unwrap();
        let all_sessions = all["sessions"].as_array().unwrap();
        assert_eq!(all_sessions.len(), 3);
        let status_of = |id: &str| {
            all_sessions.iter().find(|s| s["id"] == id).unwrap()["delivery"]["status"]
                .as_str()
                .unwrap()
                .to_owned()
        };
        assert_eq!(status_of("custom-muse:conv-1"), "available");
        assert_eq!(status_of("custom-readonly:conv-2"), "unavailable");
        assert_eq!(status_of("custom-offline:conv-3"), "unavailable");

        // 3. Even with ZERO reported sessions (e.g. right after restart),
        // connected & enabled custom-muse appears in list_sessions.startFolders.
        let empty_snapshot = json!({ "settings": {}, "sessions": [] });
        let empty_host = Host {
            snapshot: &empty_snapshot,
            query: &query,
            conversations: None,
        };
        let empty_res = messaging
            .call(
                &json!({
                    "name": "list_sessions",
                    "arguments": { "search": "muse" }
                }),
                &empty_host,
                0,
            )
            .unwrap();
        assert_eq!(empty_res["startFolders"]["custom-muse"]["app"], "plugin");
        assert_eq!(
            empty_res["startFolders"]["custom-muse"]["withoutFolder"],
            true
        );
        assert!(empty_res["startFolders"].get("custom-readonly").is_none());

        hooks.stop();
    }
}
