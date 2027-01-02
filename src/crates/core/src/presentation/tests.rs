//! Ways back to a session: the desktop app's index, hook origins and the
//! session's log, and Claude Code's background jobs.
use crate::AgentHudCore;
use agent_hud_agents::HookEvent;
use chrono::Utc;
use serde_json::{json, Value};
use std::{fs, path::Path};

fn write(path: &Path, value: Value) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, serde_json::to_vec(&value).unwrap()).unwrap();
}
/// A fresh UUID-shaped session ID.
fn session_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u64;
    format!(
        "{:08x}-{:04x}-4{:03x}-8{:03x}-{:012x}",
        (t >> 32) as u32,
        (t >> 16) as u16,
        n & 0xfff,
        (t >> 4) & 0xfff,
        t & 0xffff_ffff_ffff
    )
}
fn core(home: &Path) -> AgentHudCore {
    let mut core = AgentHudCore::new(vec![], home.join("app"));
    core.provider_roots = vec![(home.join(".claude/projects"), "claude")];
    core
}
/// A Claude log whose lines name these clients, a second apart, the last now.
fn transcript(home: &Path, id: &str, entrypoints: &[&str]) {
    let now = Utc::now();
    let lines = entrypoints
        .iter()
        .enumerate()
        .map(|(i, entrypoint)| {
            let at = now - chrono::Duration::seconds((entrypoints.len() - 1 - i) as i64);
            json!({"sessionId":id,"timestamp":at.to_rfc3339(),"type":"assistant","entrypoint":entrypoint,
                "message":{"id":format!("m{i}"),"role":"assistant","model":"claude-sonnet-4-6","usage":{"input_tokens":10,"output_tokens":5}}})
            .to_string()
        })
        .collect::<Vec<_>>()
        .join("\n");
    let path = home
        .join(".claude/projects/work")
        .join(format!("{id}.jsonl"));
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, lines + "\n").unwrap();
}
fn desktop_tab(home: &Path, id: &str) -> String {
    let local = format!("local_{}", session_id());
    write(
        &home
            .join("Library/Application Support/Claude/claude-code-sessions/org/account")
            .join(format!("{local}.json")),
        json!({"sessionId":local,"cliSessionId":id,"isArchived":false}),
    );
    local
}
fn origin(id: &str, host: &str, target: Value, ago_ms: i64) -> HookEvent {
    HookEvent {
        source: "claude".into(),
        session_id: id.into(),
        at_ms: Utc::now().timestamp_millis() - ago_ms,
        kind: "origin".into(),
        data: json!({"hostVerified":true,"host":host,"navigationTarget":target}),
    }
}
fn target(core: &mut AgentHudCore, id: &str) -> Value {
    core.read_projection_sources();
    let snapshot = core.request("snapshot", json!({})).unwrap();
    snapshot["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|session| session["id"] == id)
        .map(|session| session["navigationTarget"].clone())
        .expect("the session is listed")
}

#[test]
fn a_newer_desktop_log_keeps_the_desktop_target_a_stale_cli_origin_would_clear() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let mut core = core(home);

    // Started in a terminal with hooks on, then resumed in the desktop app.
    let resumed = session_id();
    let local = desktop_tab(home, &resumed);
    transcript(home, &resumed, &["cli", "claude-desktop"]);
    core.ingest_hook_events(vec![origin(&resumed, "cli", Value::Null, 60_000)]);
    assert_eq!(
        target(&mut core, &resumed),
        json!({"kind":"claude-desktop","id":local})
    );

    // The origin is newer than the log: it stands, and names no destination.
    let fresh = session_id();
    desktop_tab(home, &fresh);
    transcript(home, &fresh, &["cli", "claude-desktop"]);
    core.ingest_hook_events(vec![origin(&fresh, "cli", Value::Null, -30_000)]);
    assert_eq!(target(&mut core, &fresh), Value::Null);

    // Desktop origin, later resumed in a terminal: no pane can be guessed.
    let left = session_id();
    desktop_tab(home, &left);
    transcript(home, &left, &["claude-desktop", "cli"]);
    core.ingest_hook_events(vec![origin(
        &left,
        "desktop",
        json!({"kind":"claude-desktop","id":left}),
        60_000,
    )]);
    assert_eq!(target(&mut core, &left), Value::Null);
}

#[test]
fn a_background_job_returns_by_moving_into_the_desktop_app() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let config = home.join(".claude");
    let mut core = core(home);
    let id = session_id();
    let job = id[..8].to_owned();
    transcript(home, &id, &["cli", "cli"]);
    write(
        &config.join("jobs").join(&job).join("state.json"),
        json!({"state":"blocked","sessionId":id,"template":"bg"}),
    );
    write(
        &config.join("sessions/101.json"),
        json!({"pid":101,"sessionId":id,"kind":"bg","status":"idle","entrypoint":"cli"}),
    );
    // The job's own hooks: the command line, no destination.
    core.ingest_hook_events(vec![origin(&id, "cli", Value::Null, 30_000)]);
    assert_eq!(
        target(&mut core, &id),
        json!({"kind":"claude-background-job","id":id,"job":job})
    );

    // Moved: the job's process went, the desktop app took the session in,
    // before the desktop app wrote anything to its log.
    fs::remove_file(config.join("sessions/101.json")).unwrap();
    write(
        &config.join("sessions/202.json"),
        json!({"pid":202,"sessionId":id,"kind":"interactive","entrypoint":"claude-desktop"}),
    );
    let local = desktop_tab(home, &id);
    assert_eq!(
        target(&mut core, &id),
        json!({"kind":"claude-desktop","id":local})
    );

    // A terminal resumed it later: hooks decide, and that one named no pane.
    write(
        &config.join("sessions/303.json"),
        json!({"pid":303,"sessionId":id,"kind":"interactive","entrypoint":"cli"}),
    );
    core.ingest_hook_events(vec![origin(&id, "cli", Value::Null, 0)]);
    assert_eq!(target(&mut core, &id), Value::Null);
}

/// The session row as the snapshot lists it.
fn row(core: &mut AgentHudCore, id: &str) -> Value {
    core.read_projection_sources();
    let snapshot = core.request("snapshot", json!({})).unwrap();
    snapshot["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|session| session["id"] == id)
        .cloned()
        .expect("the session is listed")
}

#[test]
fn a_waiting_job_with_no_request_here_names_the_question_its_own_prompt_asks() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let config = home.join(".claude");
    let mut core = core(home);
    let id = session_id();
    let job = id[..8].to_owned();
    transcript(home, &id, &["cli", "cli"]);
    let state = config.join("jobs").join(&job).join("state.json");
    write(
        &state,
        json!({"sessionId":id,"tempo":"blocked","block":{"questions":[
            {"question":"Red or blue?","options":[{"label":"Red"},{"label":"Blue"}]}]}}),
    );
    write(
        &config.join("sessions/101.json"),
        json!({"pid":101,"sessionId":id,"kind":"bg","status":"idle","entrypoint":"cli"}),
    );
    core.ingest_hook_events(vec![origin(&id, "cli", Value::Null, 30_000)]);
    // Not waiting yet: nothing to say.
    assert!(row(&mut core, &id)["liveFacts"]["clientQuestion"].is_null());

    // Claude Code's notification says it waits, and no request came here.
    core.ingest_hook_events(vec![HookEvent {
        source: "claude".into(),
        session_id: id.clone(),
        at_ms: Utc::now().timestamp_millis() + 1_000,
        kind: "attention".into(),
        data: json!({"message":"Claude needs your permission"}),
    }]);
    let session = row(&mut core, &id);
    assert_eq!(session["state"], "waiting");
    assert_eq!(
        session["liveFacts"]["clientQuestion"],
        json!({"job":job,"questions":[{"question":"Red or blue?","options":["Red","Blue"]}]})
    );

    // Answered in the job: it works again and asks nothing.
    write(&state, json!({"sessionId":id,"tempo":"active"}));
    assert!(row(&mut core, &id)["liveFacts"]["clientQuestion"].is_null());
}

/// A Codex rollout this client wrote, with one token count, now.
fn codex_rollout(home: &Path, id: &str, source: &str, originator: &str) {
    let at = Utc::now().to_rfc3339();
    let lines = [
        json!({"timestamp":at,"type":"session_meta","payload":{"id":id,"timestamp":at,"cwd":"/w/repo","source":source,"originator":originator}}),
        json!({"timestamp":at,"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":10,"output_tokens":0}}}}),
    ];
    let path = home
        .join(".codex/sessions/2026/10/26")
        .join(format!("rollout-{id}.jsonl"));
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
    fs::write(path, text).unwrap();
}

#[test]
fn another_app_server_clients_codex_thread_opens_in_codex() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let mut core = core(home);
    core.provider_roots = vec![(home.join(".codex/sessions"), "codex")];

    // A wrapper script's own app-server client: Codex lists its thread.
    let asked = session_id();
    codex_rollout(home, &asked, "vscode", "codex_ask");
    assert_eq!(
        target(&mut core, &asked),
        json!({"kind":"codex-thread","id":asked})
    );

    // Its hooks ran under an app-server outside Codex Desktop, which names
    // no way back; the thread still opens in Codex.
    let hooked = session_id();
    codex_rollout(home, &hooked, "vscode", "codex_ask");
    core.ingest_hook_events(vec![HookEvent {
        source: "codex".into(),
        ..origin(&hooked, "daemon", Value::Null, 30_000)
    }]);
    assert_eq!(
        target(&mut core, &hooked),
        json!({"kind":"codex-thread","id":hooked})
    );

    // The IDE extension's and the CLI's threads belong to their own windows.
    let ide = session_id();
    codex_rollout(home, &ide, "vscode", "codex_vscode");
    assert_eq!(target(&mut core, &ide), Value::Null);
    let cli = session_id();
    codex_rollout(home, &cli, "cli", "codex_cli_rs");
    assert_eq!(target(&mut core, &cli), Value::Null);
}

#[test]
fn a_harness_session_gets_the_discovered_app_fallback_and_loses_it_on_refresh() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let mut core = core(home);
    let source = agent_hud_agents::deepseek::AGENT.id;
    core.provider_roots = vec![(home.join(".dsh/sessions"), source)];
    let header =
        json!({"type":"session","version":4,"id":"main","createdAt":Utc::now().to_rfc3339()});
    let path = home.join(".dsh/sessions/main/session.jsonl");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, format!("{header}\n")).unwrap();
    let id = "deepseek:main";
    let found = crate::ProviderDiscovery {
        id: source.into(),
        installed: true,
        ..Default::default()
    };
    // A CLI or a sessions folder does not prove a desktop link is available.
    core.set_provider_discovery(vec![found.clone()]);
    assert_eq!(target(&mut core, id), Value::Null);
    let revision = core.sessions_revision;

    let app = json!({"kind":"deepseek-app"});
    core.set_provider_discovery(vec![crate::ProviderDiscovery {
        navigation_target: Some(app.clone()),
        ..found.clone()
    }]);
    let snapshot = core
        .request("snapshot", json!({"changesOnly":true}))
        .unwrap();
    assert_eq!(snapshot["sessions"][0]["navigationTarget"], app);
    assert!(core.sessions_revision > revision);
    let detail = core.request("session_detail", json!({"id":id})).unwrap();
    assert_eq!(detail["session"]["navigationTarget"], app);
    let page = core.request("sessions", json!({})).unwrap();
    assert_eq!(page["items"][0]["navigationTarget"], app);

    core.set_provider_discovery(vec![found]);
    let snapshot = core
        .request("snapshot", json!({"changesOnly":true}))
        .unwrap();
    assert_eq!(snapshot["sessions"][0]["navigationTarget"], Value::Null);
}

#[test]
fn an_app_fallback_preserves_specific_targets_and_belongs_only_to_its_source() {
    let temp = tempfile::tempdir().unwrap();
    let mut core = core(temp.path());
    let source = agent_hud_agents::deepseek::AGENT.id;
    core.set_provider_discovery(vec![crate::ProviderDiscovery {
        id: source.into(),
        navigation_target: Some(json!({"kind":"deepseek-app"})),
        ..Default::default()
    }]);
    let pane = json!({"kind":"iterm-session","id":"pane"});
    let mut session = json!({"source":source,"id":"deepseek:main","navigationTarget":pane});
    let presentation = core.presentation(Utc::now().timestamp_millis());
    presentation.overlay(&mut session, None, None, &Default::default());
    assert_eq!(session["navigationTarget"], pane);

    let mut other = json!({"source":agent_hud_agents::codex::AGENT.id,"id":"other"});
    presentation.overlay(&mut other, None, None, &Default::default());
    assert_eq!(other["navigationTarget"], Value::Null);
}

#[test]
fn a_harness_session_opens_its_own_window_while_other_ids_keep_the_app_fallback() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let mut core = core(home);
    let source = agent_hud_agents::deepseek::AGENT.id;
    core.provider_roots = vec![(home.join(".dsh/sessions"), source)];
    let own = "session-1456302e-07b2-4280-a8a6-986236e9094f";
    for id in [own, "main"] {
        let header =
            json!({"type":"session","version":4,"id":id,"createdAt":Utc::now().to_rfc3339()});
        let path = home.join(".dsh/sessions").join(id).join("session.jsonl");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, format!("{header}\n")).unwrap();
    }
    core.set_provider_discovery(vec![crate::ProviderDiscovery {
        id: source.into(),
        installed: true,
        navigation_target: Some(json!({"kind":"deepseek-app"})),
        ..Default::default()
    }]);
    core.read_projection_sources();
    core.request("snapshot", json!({})).unwrap();
    let page = core.request("sessions", json!({})).unwrap();
    let items = page["items"].as_array().unwrap();
    let target_of = |id: &str| {
        items
            .iter()
            .find(|session| session["id"] == json!(format!("deepseek:{id}")))
            .unwrap()["navigationTarget"]
            .clone()
    };
    assert_eq!(target_of(own), json!({"kind":"deepseek-session","id":own}));
    assert_eq!(target_of("main"), json!({"kind":"deepseek-app"}));
    // Where the desktop app's link does not open, neither session has a
    // way back, as before session links: the log is shown instead.
    core.set_provider_discovery(vec![crate::ProviderDiscovery {
        id: source.into(),
        installed: true,
        ..Default::default()
    }]);
    core.request("snapshot", json!({})).unwrap();
    let page = core.request("sessions", json!({})).unwrap();
    for id in [own, "main"] {
        let session = page["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|session| session["id"] == json!(format!("deepseek:{id}")))
            .unwrap();
        assert_eq!(session["navigationTarget"], Value::Null, "{id}");
    }
    let detail = core
        .request("session_detail", json!({"id":format!("deepseek:{own}")}))
        .unwrap();
    assert_eq!(detail["session"]["navigationTarget"], Value::Null);
}

#[test]
fn a_session_lists_where_its_first_and_latest_prompts_were_typed() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let mut core = core(home);
    let id = session_id();
    let now = Utc::now();
    let at = |ago_s: i64| now - chrono::Duration::seconds(ago_s);
    let prompt = |ago_s: i64, entrypoint: &str, text: &str, plugin: bool| {
        let mut line = json!({"sessionId":id,"timestamp":at(ago_s).to_rfc3339(),"type":"user","entrypoint":entrypoint,
            "message":{"role":"user","content":text}});
        if plugin {
            line["origin"] = json!({"kind":"plugin","name":"agent-hud"});
        }
        line.to_string()
    };
    let path = home
        .join(".claude/projects/work")
        .join(format!("{id}.jsonl"));
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(
        &path,
        [
            prompt(600, "cli", "start in the terminal", false),
            prompt(10, "cli", "sent from the phone", true),
        ]
        .join("\n")
            + "\n",
    )
    .unwrap();
    let ms = |ago_s: i64| at(ago_s).timestamp_millis();
    core.ingest_hook_events(vec![
        // The terminal's hook ran at the session's start; its record keeps
        // that first surface when the hook runs again for the phone's prompt.
        HookEvent {
            data: json!({"hostVerified":true,"host":"cli","navigationTarget":null,"surface":"cli:iterm",
                "first":{"surface":"cli:iterm","at":ms(620)}}),
            ..origin(&id, "cli", Value::Null, 0)
        },
        HookEvent {
            source: "claude".into(),
            session_id: id.clone(),
            at_ms: ms(40),
            kind: "delivery".into(),
            data: json!({"surface":"mobile:iphone"}),
        },
    ]);
    core.read_projection_sources();
    let snapshot = core.request("snapshot", json!({})).unwrap();
    let session = snapshot["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|session| session["id"] == id)
        .cloned()
        .expect("the session is listed");
    assert_eq!(
        session["origins"],
        json!({"init":"cli:iterm","latest":"mobile:iphone"})
    );
    // It still runs in the terminal's Claude Code, where the phone's prompt
    // went in.
    assert_eq!(session["surface"], "cli:others");
}

/// The surface the snapshot gives session `id`.
fn surface(core: &mut AgentHudCore, id: &str) -> String {
    core.read_projection_sources();
    let snapshot = core.request("snapshot", json!({})).unwrap();
    snapshot["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|session| session["id"] == id)
        .and_then(|session| session["surface"].as_str())
        .expect("the session is listed")
        .to_owned()
}

/// A session is marked by who has it: the program with it open, else the
/// Claude app where its list has it, else what its log says.
#[test]
fn a_claude_session_is_in_the_program_that_has_it() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let id = session_id();
    // Started on the command line, and nothing written to it since.
    transcript(home, &id, &["cli"]);
    let mut core = core(home);
    assert_eq!(surface(&mut core, &id), "cli:others");

    // Moved into the Claude app, which has not written to it yet.
    let tab = desktop_tab(home, &id);
    assert_eq!(surface(&mut core, &id), "desktop:claude");

    // Going on as a background job of the command line's.
    let process = home.join(".claude/sessions/7.json");
    write(
        &process,
        json!({"pid":std::process::id(),"sessionId":id,"kind":"bg","entrypoint":"cli","status":"idle"}),
    );
    assert_eq!(surface(&mut core, &id), "cli:others");
    fs::remove_file(&process).unwrap();
    assert_eq!(surface(&mut core, &id), "desktop:claude");

    // No longer in the app's list, as one it deleted.
    fs::remove_file(
        home.join("Library/Application Support/Claude/claude-code-sessions/org/account")
            .join(format!("{tab}.json")),
    )
    .unwrap();
    assert_eq!(surface(&mut core, &id), "cli:others");
}

#[test]
fn anomalous_future_session_timestamp_does_not_outrank_current_sessions_or_pin_active_window() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let current_id = session_id();
    let future_id = session_id();
    transcript(home, &current_id, &["cli"]);

    let future = (Utc::now() + chrono::Duration::days(30)).to_rfc3339();
    let future_lines = [
        json!({"sessionId":&future_id,"timestamp":&future,"type":"user","uuid":"u1","entrypoint":"cli","message":{"role":"user","content":"Corrupted clock prompt"}}).to_string(),
        json!({"sessionId":&future_id,"timestamp":&future,"type":"assistant","entrypoint":"cli","message":{"id":"m1","role":"assistant","model":"claude-sonnet-4-6","content":[{"type":"tool_use","id":"t1","name":"Bash","input":{}}],"usage":{"input_tokens":10,"output_tokens":5}}}).to_string(),
    ]
    .join("\n");
    fs::write(
        home.join(".claude/projects/work")
            .join(format!("{future_id}.jsonl")),
        future_lines + "\n",
    )
    .unwrap();

    let mut core = core(home);
    let snapshot = core.request("snapshot", json!({})).unwrap();
    let snap_ids: Vec<&str> = snapshot["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|s| s["id"].as_str())
        .collect();
    assert_eq!(snap_ids.first().copied(), Some(current_id.as_str()));
    assert!(!snap_ids.contains(&future_id.as_str()));

    let active = core
        .request("sessions", json!({"scope": "active"}))
        .unwrap();
    let active_ids: Vec<&str> = active["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|s| s["id"].as_str())
        .collect();
    assert_eq!(active_ids, vec![current_id.as_str()]);

    let all = core.request("sessions", json!({"scope": "all"})).unwrap();
    let all_rows = all["items"].as_array().unwrap();
    let all_ids: Vec<&str> = all_rows.iter().filter_map(|s| s["id"].as_str()).collect();
    assert_eq!(
        all_ids,
        vec![current_id.as_str(), future_id.as_str()],
        "current session must sort ahead of anomalous future timestamp in scope=all"
    );
    let future_row = all_rows
        .iter()
        .find(|s| s["id"].as_str() == Some(future_id.as_str()))
        .unwrap();
    assert_eq!(future_row["state"].as_str(), Some("idle"));

    // A session with valid current activity AND a corrupted future system/tool event
    // must NOT disappear from active/snapshot lists, and must rank by its valid activity
    // behind the newer `current_id` session rather than jumping ahead via the future event.
    let mixed_id = session_id();
    let valid_earlier = (Utc::now() - chrono::Duration::seconds(45)).to_rfc3339();
    let mixed_lines = [
        json!({"sessionId":&mixed_id,"timestamp":&valid_earlier,"type":"user","uuid":"u2","entrypoint":"cli","message":{"role":"user","content":"Normal active task"}}).to_string(),
        json!({"sessionId":&mixed_id,"timestamp":&valid_earlier,"type":"assistant","entrypoint":"cli","message":{"id":"m2","role":"assistant","model":"claude-sonnet-4-6","content":[{"type":"text","text":"Still working"}],"stop_reason":"end_turn","usage":{"input_tokens":12,"output_tokens":6}}}).to_string(),
        json!({"sessionId":&mixed_id,"timestamp":&future,"type":"system","subtype":"stop_hook_summary","entrypoint":"cli"}).to_string(),
    ]
    .join("\n");
    fs::write(
        home.join(".claude/projects/work")
            .join(format!("{mixed_id}.jsonl")),
        mixed_lines + "\n",
    )
    .unwrap();

    let snapshot2 = core.request("snapshot", json!({})).unwrap();
    let snap2_ids: Vec<&str> = snapshot2["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|s| s["id"].as_str())
        .collect();
    assert_eq!(
        snap2_ids,
        vec![current_id.as_str(), mixed_id.as_str()],
        "mixed valid+future session stays visible in snapshot and ranks behind newer current session"
    );

    let active2 = core
        .request("sessions", json!({"scope": "active"}))
        .unwrap();
    let active2_ids: Vec<&str> = active2["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|s| s["id"].as_str())
        .collect();
    assert_eq!(active2_ids, vec![current_id.as_str(), mixed_id.as_str()]);
}

#[test]
fn old_session_with_newer_updated_at_keeps_existing_timestamp_precedence() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let now_dt = Utc::now();
    let now = now_dt.timestamp_millis();
    let nine_days_ago_dt = now_dt - chrono::Duration::days(9);
    let nine_days_ago = nine_days_ago_dt.timestamp_millis();
    let two_days_ago_dt = now_dt - chrono::Duration::days(2);
    let two_days_ago = two_days_ago_dt.timestamp_millis();
    let future = now + 30 * 86_400_000;

    // Direct LogHead unit check matching the maintainer reproduction:
    // live.last_event = 9 days ago, updated_at = today, child = None.
    let mut log = crate::Log::new(home.join("old-session.jsonl"), "claude");
    log.updated = now_dt.to_rfc3339();
    log.live.last_event = Some(nine_days_ago);
    let head = crate::LogHead::from_log(&log);
    assert_eq!(head.updated_at, Some(now));
    assert_eq!(head.activity_at(None), Some(nine_days_ago));
    assert_eq!(head.plausible_activity_at(now, None), Some(nine_days_ago));
    assert_eq!(head.plausible_message_at(now), Some(nine_days_ago));
    assert!(!head.listed_recent(now, 1, None));
    assert!(!head.listed_recent(now, 7, None));

    // Even when a future spike poisons live.last_event, an earlier plausible
    // live timestamp still takes precedence over today's updated_at fallback.
    let mut spiked = head.clone();
    spiked.live.started_at = Some(nine_days_ago);
    spiked.live.last_event = Some(future);
    assert_eq!(spiked.plausible_activity_at(now, None), Some(nine_days_ago));

    // A non-lifecycle log (`live.last_event() == None`) still falls back to its
    // plausible `updated_at`, even if a corrupted child timestamp is discarded.
    let mut fallback_only = crate::Log::new(home.join("db-session.jsonl"), "antigravity");
    fallback_only.updated = two_days_ago_dt.to_rfc3339();
    let fallback_head = crate::LogHead::from_log(&fallback_only);
    assert_eq!(
        fallback_head.plausible_activity_at(now, None),
        Some(two_days_ago)
    );
    assert_eq!(
        fallback_head.plausible_activity_at(now, Some(future)),
        Some(two_days_ago)
    );

    // End-to-end HUD snapshot and session lists: a 9-day-old Codex rollout whose
    // `updated` stamp advances to today via a non-lifecycle `turn_context` record
    // (leaving `live.last_event` at 9 days ago) must not enter the 1-day HUD or
    // 7-day recent list, nor outrank a 2-day-old session.
    let old_id = session_id();
    let recent_id = session_id();
    let old_iso = nine_days_ago_dt.to_rfc3339();
    let recent_iso = two_days_ago_dt.to_rfc3339();
    let today_iso = now_dt.to_rfc3339();

    let old_path = home
        .join(".codex/sessions/2026/12/20")
        .join(format!("rollout-{old_id}.jsonl"));
    fs::create_dir_all(old_path.parent().unwrap()).unwrap();
    fs::write(
        &old_path,
        [
            json!({"timestamp":&old_iso,"type":"session_meta","payload":{"id":&old_id,"timestamp":&old_iso,"cwd":"/w/repo","source":"cli","originator":"codex_cli_rs"}}).to_string(),
            json!({"timestamp":&old_iso,"type":"event_msg","payload":{"type":"user_message","message":"Nine days ago prompt"}}).to_string(),
            json!({"timestamp":&old_iso,"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":10,"output_tokens":5}}}}).to_string(),
            json!({"timestamp":&old_iso,"type":"event_msg","payload":{"type":"task_complete"}}).to_string(),
            // Non-lifecycle metadata line written today: advances `log.updated` to
            // today while leaving `live.last_event` at 9 days ago.
            json!({"timestamp":&today_iso,"type":"turn_context","payload":{"cwd":"/w/repo"}}).to_string(),
        ]
        .join("\n")
            + "\n",
    )
    .unwrap();

    let recent_path = home
        .join(".claude/projects/work")
        .join(format!("{recent_id}.jsonl"));
    fs::create_dir_all(recent_path.parent().unwrap()).unwrap();
    fs::write(
        &recent_path,
        [
            json!({"sessionId":&recent_id,"timestamp":&recent_iso,"type":"user","uuid":"u-rec","entrypoint":"cli","message":{"role":"user","content":"Two days ago prompt"}}).to_string(),
            json!({"sessionId":&recent_id,"timestamp":&recent_iso,"type":"assistant","entrypoint":"cli","message":{"id":"m-rec","role":"assistant","model":"claude-sonnet-4-6","content":[{"type":"text","text":"Two days ago reply"}],"stop_reason":"end_turn","usage":{"input_tokens":10,"output_tokens":5}}}).to_string(),
        ]
        .join("\n")
            + "\n",
    )
    .unwrap();

    let mut core = core(home);
    core.provider_roots
        .push((home.join(".codex/sessions"), "codex"));
    let snapshot = core.request("snapshot", json!({})).unwrap();
    let ingested = core.logs.get(&old_path).expect("old codex head ingested");
    assert_eq!(ingested.live.last_event, Some(nine_days_ago));
    assert_eq!(ingested.updated_at, Some(now));
    let snap_ids: Vec<&str> = snapshot["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|s| s["id"].as_str())
        .collect();
    assert!(
        !snap_ids.contains(&old_id.as_str()),
        "9-day-old session touched today must not jump into the 1-day HUD snapshot"
    );

    let active = core
        .request("sessions", json!({"scope": "active"}))
        .unwrap();
    assert!(active["items"].as_array().unwrap().is_empty());

    let recent = core
        .request("sessions", json!({"scope": "recent"}))
        .unwrap();
    let recent_ids: Vec<&str> = recent["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|s| s["id"].as_str())
        .collect();
    assert_eq!(recent_ids, vec![recent_id.as_str()]);

    let all = core.request("sessions", json!({"scope": "all"})).unwrap();
    let all_ids: Vec<&str> = all["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|s| s["id"].as_str())
        .collect();
    assert_eq!(
        all_ids,
        vec![recent_id.as_str(), old_id.as_str()],
        "2-day-old session must stay ahead of 9-day-old session even when old file updated today"
    );
}
