use super::PAYLOAD_LIMIT;
use crate::os::ProcessAncestor;
use agent_hud_agents::antigravity;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    io::{Read, Write},
    path::{Path, PathBuf},
};
fn hook_flag(flag: &str) -> bool {
    flag.starts_with("--") && flag.ends_with("-hook")
}

/// The stop preview, inbox event and collector reminder refer to one stream,
/// even when Antigravity's callback names its compact copy.
fn transcript_path(source: &str, payload: &Value) -> Option<PathBuf> {
    let path = payload["transcript_path"]
        .as_str()
        .or_else(|| payload["transcriptPath"].as_str())
        .filter(|p| !p.is_empty() && p.len() <= 32 * 1024 && !p.contains('\0'))?;
    if source == antigravity::AGENT.id {
        return Some(antigravity::transcript::preferred_path(
            Path::new(path),
            |full| full.symlink_metadata().is_ok_and(|m| m.is_file()),
        ));
    }
    Some(path.into())
}

fn unavailable_installer(arguments: &[String]) -> Option<&'static str> {
    arguments.iter().skip(1).find_map(|argument| match argument.as_str() {
        "--install-completion-hook" | "--install-pi-observer" => Some(
            "Open Agent HUD and go to Settings > Hooks & Plugins to manage integrations. This command made no changes.\n",
        ),
        _ => None,
    })
}
/// Must run before Runtime/UI/account construction. Unknown future hook flags
/// exit successfully and silently instead of accidentally launching an app.
pub fn entry(arguments: &[String]) -> Option<i32> {
    if arguments
        .get(1)
        .is_some_and(|flag| flag == super::statusline::FLAG)
    {
        return Some(super::statusline::entry(arguments));
    }
    if let Some(message) = unavailable_installer(arguments) {
        let _ = std::io::stderr().lock().write_all(message.as_bytes());
        return Some(1);
    }
    let flag = arguments.get(1)?;
    if flag != "hook" && !hook_flag(flag) {
        return None;
    }
    if arguments.len() != 3
        || (flag != "hook" && agent_hud_agents::configuration(&arguments[2], flag).is_err())
    {
        return Some(0);
    }
    let platform = match crate::NativePlatform::new() {
        Ok(p) => p,
        Err(_) => return Some(0),
    };
    if flag == "hook" && super::custom::registered(&platform.data_dir(), &arguments[2]).is_none() {
        return Some(0);
    }
    let mut input = Vec::new();
    if crate::os::read_stdin(&mut input, PAYLOAD_LIMIT).is_err() {
        return Some(0);
    }
    Some(handle_payload(
        arguments,
        &platform.data_dir(),
        &input,
        &mut std::io::stdout().lock(),
    ))
}
/// What a hook answers when Agent HUD has nothing to add: the completion
/// reply its client expects, else an empty object.
fn default_reply(flag: &str, source: &str) -> Value {
    (flag == "--completion-hook")
        .then(|| agent_hud_agents::hooks::hooks_of(source).ok())
        .flatten()
        .and_then(|(_, hooks)| hooks.completion.as_ref())
        .and_then(|completion| completion.reply)
        .and_then(|text| serde_json::from_str::<Value>(text).ok())
        .unwrap_or_else(|| json!({}))
}
/// Same early entry with injected I/O/data directory for isolated integrations.
/// It never creates a Runtime and never installs a hook.
pub fn handle_with_io(
    arguments: &[String],
    data: &Path,
    input: &mut dyn Read,
    output: &mut dyn Write,
) -> Option<i32> {
    if arguments
        .get(1)
        .is_some_and(|flag| flag == super::statusline::FLAG)
    {
        return Some(super::statusline::handle_with_io(arguments, input));
    }
    // An unsupported explicit installer is a failure, never a successful
    // no-op or a reason to fall through into the desktop application.
    if unavailable_installer(arguments).is_some() {
        return Some(1);
    }
    let flag = arguments.get(1)?;
    if flag != "hook" && !hook_flag(flag) {
        return None;
    }
    if arguments.len() != 3
        || (flag != "hook" && agent_hud_agents::configuration(&arguments[2], flag).is_err())
    {
        return Some(0);
    }
    if flag == "hook" && super::custom::registered(data, &arguments[2]).is_none() {
        return Some(0);
    }
    let mut bytes = Vec::new();
    if input
        .take((PAYLOAD_LIMIT + 1) as u64)
        .read_to_end(&mut bytes)
        .is_err()
        || bytes.len() > PAYLOAD_LIMIT
    {
        return Some(0);
    }
    Some(handle_payload(arguments, data, &bytes, output))
}
/// What a hook learns of where it runs, which a test makes up.
pub(super) struct Around<'a> {
    pub env: HashMap<String, String>,
    pub home: Option<PathBuf>,
    /// The processes above the hook, nearest first.
    pub parents: &'a dyn Fn() -> Vec<ProcessAncestor>,
}

fn handle_payload(arguments: &[String], data: &Path, input: &[u8], output: &mut dyn Write) -> i32 {
    let around = Around {
        env: std::env::vars().collect(),
        home: crate::os::home_dir().ok(),
        parents: &crate::os::parent_processes,
    };
    handle_around(arguments, data, input, output, around)
}

pub(super) fn handle_around(
    arguments: &[String],
    data: &Path,
    input: &[u8],
    output: &mut dyn Write,
    around: Around,
) -> i32 {
    let flag = &arguments[1];
    let source = &arguments[2];
    let Ok(mut payload) = serde_json::from_slice::<Value>(input) else {
        return 0;
    };
    if !payload.is_object() {
        return 0;
    }
    if flag == "hook" {
        super::custom::send(data, source, &payload, output, around.parents);
        return 0;
    }
    let Around { env, home, parents } = around;
    let session = payload["session_id"]
        .as_str()
        .or_else(|| payload["conversationId"].as_str())
        .unwrap_or("")
        .to_owned();
    let called = (source.as_str(), session.as_str());
    // A wake contains a one-use reference, never the sender's instructions.
    // Do not treat a mismatched or rejected reference as a running turn. The
    // reference is answered by the platform's own channel (`transport`).
    if let Some(reply) = super::transport::wake_reference(
        data,
        source,
        flag,
        &payload,
        called,
        home.as_deref(),
        &env,
        parents,
    ) {
        let _ = serde_json::to_writer(&mut *output, &reply);
        let _ = output.write_all(b"\n");
        return 0;
    }
    // Another client running this one's hooks from its own import of them
    // (TRAE or Devin running Claude Code's) is no session of this client: no
    // opinion, nothing recorded.
    if super::origins::imported_by(source, home.as_deref(), &env, &payload).is_some() {
        return 0;
    }
    // A client the person turned off in Settings asks and reports nothing
    // through Agent HUD; its client hears what it would with Agent HUD gone.
    if super::switches::turned_off(data, called, home.as_deref(), &env) {
        if flag != "--permission-hook" && flag != "--rewake-hook" {
            let _ = serde_json::to_writer(&mut *output, &default_reply(flag, source));
            let _ = output.write_all(b"\n");
        }
        return 0;
    }
    // A call note says which session is about to call one of the messaging
    // tools, or that such a call ended. It answers nothing and never
    // blocks: a call's end event only prunes the note its beginning left.
    if flag == "--call-note-hook" {
        if let Some(note) = agent_hud_agents::hooks::hooks_of(source)
            .ok()
            .and_then(|(_, hooks)| hooks.call_note.as_ref())
        {
            let event = payload["hook_event_name"].as_str();
            if event == Some(note.begin) {
                super::call_note::record(
                    data,
                    source,
                    &payload,
                    parents,
                    std::time::SystemTime::now(),
                );
            } else if event.is_some_and(|name| note.end.contains(&name)) {
                super::call_note::clear(data, source, &payload);
            }
        }
        let _ = serde_json::to_writer(&mut *output, &json!({}));
        let _ = output.write_all(b"\n");
        return 0;
    }
    // A rewake hook waits for a message for its session; it reports nothing.
    if flag == "--rewake-hook" {
        return super::rewake::wait(data, source, &payload, &env);
    }
    if flag == "--permission-hook" {
        if home
            .as_ref()
            .is_some_and(|home| super::origins::unattended(source, home, &env))
        {
            return 0;
        }
        // A call the user's own rules in the client settle stays with it, as
        // does every call of a client whose requests are not answered here.
        if !super::policy::screen(source, &mut payload, home.as_deref(), &env)
            || super::switches::answers_off(data, called, home.as_deref(), &env)
        {
            return 0;
        }
        // Approving automatically can be off for one client of an agent: the
        // app is told which one asks, when this hook can tell.
        if super::switches::auto_approve_on(data) {
            if let Some(client) = super::origins::caller_client(called, home.as_deref(), &env) {
                payload[super::CLIENT_KEY] = json!(client);
            }
        }
        if let Some(response) = super::held::ask_app(data, source, flag, &payload) {
            let _ = serde_json::to_writer(&mut *output, &response);
            let _ = output.write_all(b"\n");
        }
        return 0;
    }
    // What the client's payloads leave out, from the environment it ran the
    // hook in (the folder of the Hermes profile that fired it).
    agent_hud_agents::hooks::add_environment(source, &mut payload, &|name| env.get(name).cloned());
    let mut claimed: Option<Value> = None;
    if let Ok(Some(mut event)) =
        agent_hud_agents::parse_event(source, flag, &payload, super::now_ms())
    {
        let transcript = transcript_path(&event.source, &payload);
        super::completion::enrich(&mut event, &payload, transcript.as_deref());
        super::completion::bound(&mut event);
        let turn = matches!(event.kind.as_str(), "session-observation" | "completion")
            && crate::delivery::Provider::parse(source).is_some_and(|p| p.uses_hook_channel());
        let parents = if turn { parents() } else { Vec::new() };
        super::completion::mark_stop(&mut event, &parents);
        // The processes the client ran this hook from: the one that also
        // starts Agent HUD's MCP relay names the session of an MCP call
        // (`host::tools`), for clients whose calls carry no session.
        if turn {
            let pids = ancestor_pids(&parents);
            if !pids.is_empty() {
                event.data["pids"] = json!(pids);
            }
        }
        if let Some(path) = &transcript {
            event.data["transcriptPath"] = json!(path);
        }
        if event.kind == "origin" {
            let origin = home
                .as_ref()
                .map(|home| super::origins::origin(source, &session, home, &env))
                .unwrap_or_else(
                    || json!({"hostVerified":false,"host":"unsupported","navigationTarget":null}),
                );
            if let (Some(data), Some(origin)) = (event.data.as_object_mut(), origin.as_object()) {
                data.extend(origin.clone());
                if let Some(cwd) = data.get("cwd").and_then(Value::as_str).map(str::to_owned) {
                    if let Some(target) = data
                        .get_mut("navigationTarget")
                        .and_then(Value::as_object_mut)
                    {
                        target.entry("cwd").or_insert_with(|| json!(cwd));
                    }
                }
            }
            // Where the session's calls go; a local server is asked what it
            // is only when the session starts.
            if source == "claude" {
                let starting = payload["hook_event_name"] == "SessionStart";
                let model = payload["model"]
                    .as_str()
                    .or_else(|| payload["model"]["id"].as_str());
                event.data["endpoint"] = super::endpoint::claude(&env, model, starting);
            }
        }
        super::origins::note_turn(data, &event, &session, home.as_deref(), &env, &parents);
        let recorded = super::record_event(data, &event).is_ok();
        if recorded {
            claimed = super::completion::claim_prompt(data, &event);
        }
        // A turn's tokens, for a client that keeps them nowhere else (Cursor).
        let _ = super::turn_log::append(data, &event);
        let mut nudge = json!({"transcript_path":transcript});
        // A client that runs its hooks where Agent HUD's folder is read-only
        // (TRAE's sandbox) hands the event to the running app instead.
        if !recorded {
            nudge["event"] = json!(event);
        }
        if let Ok(Some(reply)) = super::transport::send(data, source, flag, &nudge) {
            if claimed.is_none() && reply.as_object().is_some_and(|obj| !obj.is_empty()) {
                claimed = Some(reply);
            }
        }
    }
    let response = claimed.unwrap_or_else(|| default_reply(flag, source));
    let _ = serde_json::to_writer(&mut *output, &response);
    let _ = output.write_all(b"\n");
    0
}

/// The processes the client ran this hook from: its nearest ancestors, and
/// its own processes above the nearest ones of the same application bundle
/// (a desktop app may run its hooks and its MCP servers from different
/// helpers, TRAE). The nearest process any session's hooks ran from — or a
/// call note came from — decides.
pub(super) fn ancestor_pids(parents: &[ProcessAncestor]) -> Vec<u32> {
    let mut pids = parents
        .iter()
        .take(3)
        .filter_map(|parent| parent.pid)
        .collect::<Vec<_>>();
    if let Some(app) = parents
        .iter()
        .take(3)
        .rev()
        .find_map(|parent| crate::os::outer_bundle(&parent.executable))
    {
        pids.extend(
            parents
                .iter()
                .skip(3)
                .take_while(|parent| {
                    crate::os::outer_bundle(&parent.executable).as_ref() == Some(&app)
                })
                .filter_map(|parent| parent.pid),
        );
    }
    pids
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(data: &Path, flag: &str, source: &str, payload: Value) -> Vec<Value> {
        let arguments = ["agent-hud".to_owned(), flag.to_owned(), source.to_owned()];
        let bytes = serde_json::to_vec(&payload).unwrap();
        let mut output = Vec::new();
        assert_eq!(
            handle_with_io(&arguments, data, &mut bytes.as_slice(), &mut output),
            Some(0)
        );
        let Ok(entries) = std::fs::read_dir(data.join("hooks/inbox")) else {
            return vec![];
        };
        entries
            .flatten()
            .filter_map(|entry| std::fs::read(entry.path()).ok())
            .filter_map(|bytes| serde_json::from_slice(&bytes).ok())
            .collect()
    }

    #[test]
    fn antigravity_stop_uses_one_transcript_for_preview_and_reminder() {
        let root = tempfile::tempdir().unwrap();
        let compact = root.path().join(antigravity::transcript::COMPACT);
        let full = root.path().join(antigravity::transcript::FULL);
        // The preview requires user-owned files even when the default
        // owner on Windows is the Administrators group.
        let write_response = |path: &Path, text: &str| {
            let file = crate::os::private_file(path, true).unwrap();
            let response =
                json!({"type":"PLANNER_RESPONSE","status":"DONE","step_index":111,"content":text});
            serde_json::to_writer(file, &response).unwrap();
        };
        let stop = |data: &str, path: &Path| {
            let records = run(
                &root.path().join(data),
                "--completion-hook",
                antigravity::AGENT.id,
                json!({"conversationId":"s1","fullyIdle":true,"terminationReason":"NO_TOOL_CALL","transcriptPath":path}),
            );
            let event = records.iter().find(|r| r["kind"] == "completion").unwrap();
            assert_eq!(event["data"]["turnId"], "step-111");
            event["data"].clone()
        };
        write_response(&compact, "<truncated 123 bytes>");
        write_response(&full, &"文".repeat(5000));
        let preview = stop("both", &compact);
        assert_eq!(preview["transcriptPath"], json!(full));
        assert_eq!(preview["message"], "文".repeat(4096));
        std::fs::remove_file(&full).unwrap();
        let fallback = stop("fallback", &full);
        assert_eq!(fallback["transcriptPath"], json!(compact));
        assert_eq!(fallback["message"], "<truncated 123 bytes>");
    }

    #[test]
    fn a_trae_prompt_is_kept_as_its_session_running() {
        let root = tempfile::tempdir().unwrap();
        let prompt = json!({"session_id": "c1", "cwd": "/w", "hook_event_name": "UserPromptSubmit", "prompt": "Fix the login", "workspace_roots": ["/w"]});
        let records = run(
            &root.path().join("data"),
            "--completion-hook",
            "trae",
            prompt,
        );
        assert_eq!(records.len(), 1);
        assert_eq!(records[0]["kind"], "session-observation");
        assert_eq!(records[0]["sessionId"], "trae:c1");
        assert_eq!(records[0]["data"]["title"], "Fix the login");
    }

    /// Both hooks that report a Kimi turn say who ran it, with no origin
    /// hook; those of the origin hook say nothing of it. No command line
    /// runs these, so one that says it takes the session's proof away. The
    /// session's name is none a lock can have, so none is looked for.
    #[test]
    fn the_hooks_that_report_a_kimi_turn_note_who_ran_it() {
        use super::super::{note_turn, now_ms, standing};
        use agent_hud_agents::acp::standing::{Event, Hook, Prompted, Runner};
        let root = tempfile::tempdir().unwrap();
        for (flag, name, notes) in [
            ("--session-origin-hook", "SessionStart", false),
            ("--session-origin-hook", "UserPromptSubmit", false),
            ("--completion-hook", "UserPromptSubmit", true),
            ("--completion-hook", "Stop", true),
        ] {
            let data = root.path().join(format!("{flag} {name}"));
            let session = ("kimi", "kimi:session_a.b:main");
            let cli = Event::Ended(Hook {
                id: None,
                runner: Some(Runner::Cli),
                process: None,
            });
            let at = now_ms();
            note_turn(&data, session, cli, at).unwrap();
            let prompted = Prompted {
                at: Some(at),
                desktop_at: None,
            };
            assert!(standing(&data, session).proven(&prompted));
            let payload =
                json!({"hook_event_name":name,"session_id":"session_a.b","cwd":"/w","prompt":"hi"});
            let records = run(&data, flag, "kimi", payload);
            assert_eq!(records.len(), 2, "{flag} {name}: its own and this one");
            let proven = standing(&data, session).proven(&prompted);
            assert_eq!(proven, !notes, "{flag} {name}");
        }
    }

    #[test]
    fn trae_running_claude_codes_imported_hooks_records_nothing() {
        let root = tempfile::tempdir().unwrap();
        let data = root.path().join("data");
        let trae = json!({"session_id": "c1", "cwd": "/w", "hook_event_name": "Notification", "notification_type": "permission_prompt", "message": "Allow?", "workspace_roots": ["/w"]});
        assert!(run(&data, "--attention-hook", "claude", trae).is_empty());
        let claude = json!({"session_id": "s1", "transcript_path": "/u/.claude/projects/p/s1.jsonl", "cwd": "/w", "hook_event_name": "Notification", "message": "Allow?"});
        let records = run(&data, "--attention-hook", "claude", claude);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0]["sessionId"], "s1");
    }

    #[test]
    fn completion_hooks_claim_queued_prompts_for_cursor_and_stop_block_clients() {
        use crate::delivery::{
            DeliveryState, LocalClientPaths, LocalClients, Operation, PromptForm, Provider,
            SendRequest, SessionTarget,
        };
        let root = tempfile::tempdir().unwrap();
        let data = root.path().join("data");
        let clients = LocalClients::new(
            LocalClientPaths {
                claude_channel: data.join("claude-channel"),
                codex_data: data.join("codex"),
                receipts: data.join("receipts"),
            },
            vec![
                SessionTarget {
                    provider: Provider::Cursor,
                    session_id: "cursor:conv-1".into(),
                    thread_id: None,
                    parent_id: None,
                },
                SessionTarget {
                    provider: Provider::Trae,
                    session_id: "trae:conv-2".into(),
                    thread_id: None,
                    parent_id: None,
                },
                SessionTarget {
                    provider: Provider::WorkBuddy,
                    session_id: "workbuddy:conv-3".into(),
                    thread_id: None,
                    parent_id: None,
                },
                SessionTarget {
                    provider: Provider::ZCode,
                    session_id: "zcode:conv-4".into(),
                    thread_id: None,
                    parent_id: None,
                },
                SessionTarget {
                    provider: Provider::Qoder,
                    session_id: "qoder:conv-5".into(),
                    thread_id: None,
                    parent_id: None,
                },
            ],
        )
        .unwrap()
        .recording_deliveries(Some(data.clone()));

        let cursor_send = clients
            .send(SendRequest {
                provider: Provider::Cursor,
                session_id: "cursor:conv-1".into(),
                request_id: "req-cursor".into(),
                text: "Continue in Cursor".into(),
                form: PromptForm::Own,
                operation: Operation::Enqueue,
                expected_turn_id: None,
                model: None,
                images: Vec::new(),
                permission: None,
                reasoning_effort: None,
            })
            .unwrap();
        assert_eq!(cursor_send.state, DeliveryState::Waiting);

        let args = [
            "agent-hud".to_owned(),
            "--completion-hook".to_owned(),
            "cursor".to_owned(),
        ];
        let stop = serde_json::to_vec(&json!({
            "conversation_id": "conv-1",
            "generation_id": "gen-1",
            "status": "completed",
            "hook_event_name": "stop",
            "workspace_roots": ["/w"]
        }))
        .unwrap();
        let mut out = Vec::new();
        assert_eq!(
            handle_with_io(&args, &data, &mut stop.as_slice(), &mut out),
            Some(0)
        );
        let reply: Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(reply, json!({"followup_message":"Continue in Cursor"}));
        let refreshed = clients
            .receipt(Provider::Cursor, "cursor:conv-1", "req-cursor")
            .unwrap()
            .unwrap();
        assert_eq!(refreshed.state, DeliveryState::Started);

        for (provider, source, session_id, raw_id) in [
            (Provider::Trae, "trae", "trae:conv-2", "conv-2"),
            (
                Provider::WorkBuddy,
                "workbuddy",
                "workbuddy:conv-3",
                "conv-3",
            ),
            (Provider::ZCode, "zcode", "zcode:conv-4", "conv-4"),
            (Provider::Qoder, "qoder", "qoder:conv-5", "conv-5"),
        ] {
            let req_id = format!("req-{source}");
            let text = format!("Follow up for {source}");
            let sent = clients
                .send(SendRequest {
                    provider,
                    session_id: session_id.into(),
                    request_id: req_id.clone(),
                    text: text.clone(),
                    form: PromptForm::Own,
                    operation: Operation::Enqueue,
                    expected_turn_id: None,
                    model: None,
                    images: Vec::new(),
                    permission: None,
                    reasoning_effort: None,
                })
                .unwrap();
            if !crate::delivery::takes_messages_on(source, crate::os::OS) {
                assert_eq!(sent.state, DeliveryState::Failed, "{source}");
                continue;
            }
            assert_eq!(sent.state, DeliveryState::Waiting, "{source}");
            let args = [
                "agent-hud".to_owned(),
                "--completion-hook".to_owned(),
                source.to_owned(),
            ];
            let stop = serde_json::to_vec(
                &json!({"session_id":raw_id,"hook_event_name":"Stop","cwd":"/w","workspace_roots":["/w"]}),
            )
            .unwrap();
            let mut out = Vec::new();
            assert_eq!(
                handle_with_io(&args, &data, &mut stop.as_slice(), &mut out),
                Some(0)
            );
            let reply: Value = serde_json::from_slice(&out).unwrap();
            let decision = if source == "qoder" { "deny" } else { "block" };
            assert_eq!(
                reply,
                json!({"decision":decision,"reason":text}),
                "{source}"
            );
            let refreshed = clients
                .receipt(provider, session_id, &req_id)
                .unwrap()
                .unwrap();
            assert_eq!(refreshed.state, DeliveryState::Started, "{source}");
        }
    }

    #[test]
    fn a_stop_hook_carries_a_turn_on_no_more_often_than_its_client_allows() {
        use crate::delivery::{
            LocalClientPaths, LocalClients, Operation, PromptForm, Provider, SendRequest,
            SessionTarget,
        };
        let root = tempfile::tempdir().unwrap();
        let data = root.path().join("data");
        let target = |provider, id: &str| SessionTarget {
            provider,
            session_id: id.into(),
            thread_id: None,
            parent_id: None,
        };
        let clients = LocalClients::new(
            LocalClientPaths {
                claude_channel: data.join("claude-channel"),
                codex_data: data.join("codex"),
                receipts: data.join("receipts"),
            },
            vec![
                target(Provider::Cursor, "cursor:c1"),
                target(Provider::ZCode, "zcode:z1"),
            ],
        )
        .unwrap()
        .recording_deliveries(Some(data.clone()));
        let queue = |provider, session: &str, n: usize| {
            for i in 0..n {
                clients
                    .send(SendRequest {
                        provider,
                        session_id: session.into(),
                        request_id: format!("r-{session}-{i}").replace(':', "-"),
                        text: format!("message {i}"),
                        form: PromptForm::Own,
                        operation: Operation::Enqueue,
                        expected_turn_id: None,
                        model: None,
                        images: Vec::new(),
                        permission: None,
                        reasoning_effort: None,
                    })
                    .unwrap();
            }
        };
        let stop = |source: &str, payload: Value| {
            let args = [
                "agent-hud".to_owned(),
                "--completion-hook".to_owned(),
                source.to_owned(),
            ];
            let input = serde_json::to_vec(&payload).unwrap();
            let mut out = Vec::new();
            handle_with_io(&args, &data, &mut input.as_slice(), &mut out);
            serde_json::from_slice::<Value>(&out).unwrap()
        };

        // Cursor counts its own continuations: none is asked for at the
        // fourth, so the last one's stop still reaches Agent HUD.
        queue(Provider::Cursor, "cursor:c1", 2);
        let cursor = |loops: u64| {
            stop(
                "cursor",
                json!({"conversation_id":"c1","generation_id":format!("g{loops}"),"status":"completed","hook_event_name":"stop","loop_count":loops}),
            )
        };
        assert!(cursor(4).get("followup_message").is_none());
        assert_eq!(cursor(0), json!({"followup_message":"message 0"}));
        assert_eq!(cursor(1), json!({"followup_message":"message 1"}));

        // ZCode says only whether a stop follows a stop hook: Agent HUD
        // counts its own, three in a row, then the fourth waits for a stop
        // that ends a turn the user began.
        queue(Provider::ZCode, "zcode:z1", 4);
        let zcode = |active: bool| {
            stop(
                "zcode",
                json!({"session_id":"z1","hook_event_name":"Stop","cwd":"/w","stop_hook_active":active}),
            )
        };
        assert_eq!(zcode(false)["reason"], "message 0");
        assert_eq!(zcode(true)["reason"], "message 1");
        assert_eq!(zcode(true)["reason"], "message 2");
        assert_eq!(zcode(true), json!({}));
        assert_eq!(zcode(false)["reason"], "message 3");
    }

    #[test]
    fn cursor_call_note_hook_always_replies_neutral_empty_json_without_permission() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("data");
        let args = [
            "agent-hud".to_owned(),
            "--call-note-hook".to_owned(),
            "cursor".to_owned(),
        ];
        let run = |payload: Value| {
            let input = serde_json::to_vec(&payload).unwrap();
            let mut out = Vec::new();
            handle_with_io(&args, &data, &mut input.as_slice(), &mut out);
            serde_json::from_slice::<Value>(&out).unwrap()
        };
        let valid_args = json!({"to":"codex:1","text":"hi"}).to_string();
        for payload in [
            // 1) Valid agent-hud beforeMCPExecution
            json!({
                "hook_event_name": "beforeMCPExecution",
                "conversation_id": "11111111-1111-4111-8111-111111111111",
                "mcp_server_name": "agent-hud",
                "tool_use_id": "call-1",
                "tool_name": "send_message",
                "tool_input": valid_args,
            }),
            // 2) Unmatched tool / missing fields
            json!({
                "hook_event_name": "beforeMCPExecution",
                "conversation_id": "11111111-1111-4111-8111-111111111111",
                "mcp_server_name": "agent-hud",
                "tool_name": "list_sessions",
                "tool_input": "{}",
            }),
            // 3) Unrelated third-party MCP server
            json!({
                "hook_event_name": "beforeMCPExecution",
                "conversation_id": "11111111-1111-4111-8111-111111111111",
                "mcp_server_name": "other-mcp",
                "tool_use_id": "call-2",
                "tool_name": "send_message",
                "tool_input": "{}",
            }),
        ] {
            let reply = run(payload);
            assert_eq!(reply, json!({}));
            assert!(reply.get("permission").is_none());
        }
    }
}
