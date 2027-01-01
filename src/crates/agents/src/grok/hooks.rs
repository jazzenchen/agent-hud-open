//! Native Grok callbacks carry both the legacy Claude names and Grok's
//! promptId. The same session/close also emits a Stop without a prompt.
use crate::hooks::{Began, Begin, Completed, Completion, Hooks, Layout, POSIX_ONLY};
use crate::naming::surfaces::{Category, AGENT_HUD};
use crate::process::{Caller, Imported, Origin};
use crate::{text, Location};
use serde_json::Value;

pub static HOOKS: Hooks = Hooks {
    settings: Some(Location::home(
        &["GROK_HOME"],
        &[".grok"],
        "hooks/agent-hud.json",
    )),
    aliases: &[],
    environment: &[],
    layout: Layout::Groups,
    permission: None,
    completion: Some(Completion {
        event: "Stop",
        timeout: 5,
        read: completed,
        enrich: None,
        reply: None,
        begin: Some(Begin {
            events: &[
                "UserPromptSubmit",
                "Notification",
                "StopFailure",
                "StopCancelled",
            ],
            read: began,
        }),
    }),
    origin: Some(origin),
    call_note: None,
    attention: false,
    compaction: None,
    rewake: None,
    prefixed_sessions: false,
    session: Some(session),
    launch: POSIX_ONLY,
};

fn session(payload: &Value) -> Option<String> {
    if payload["subagentType"].is_string() || payload["agent_type"].is_string() {
        return None;
    }
    let raw = text(&payload["session_id"])?;
    if !crate::claude::transcript::uuid(raw) {
        return None;
    }
    Some(super::acp::session(raw))
}

fn began(payload: &Value) -> Option<Began> {
    if !matches!(
        payload["hook_event_name"].as_str(),
        Some("UserPromptSubmit" | "Stop")
    ) {
        return None;
    }
    Some(Began {
        session: session(payload)?,
        turn: text(&payload["promptId"])?.into(),
        workspace: text(&payload["cwd"]).map(str::to_owned),
        waiting: false,
    })
}

fn completed(payload: &Value, _now: i64) -> Option<Completed> {
    if payload["hook_event_name"] != "Stop" {
        return None;
    }
    let start = began(payload)?;
    Some(Completed {
        session: start.session,
        turn: start.turn,
        workspace: start.workspace,
        model: None,
        transcript_path: None,
        usage: None,
    })
}

/// Interrupts and errors replace Stop. They are observations only:
/// never let one take a queued message or announce a successful reply.
pub(crate) fn observation(source: &str, payload: &Value, now: i64) -> Option<crate::HookEvent> {
    let (state, outcome) = match text(&payload["hook_event_name"])? {
        "StopFailure" => ("ended", Some("failed")),
        "StopCancelled" => ("ended", Some("interrupted")),
        "Notification" => match text(&payload["notificationType"])
            .or_else(|| text(&payload["notification_type"]))?
        {
            "permission_prompt" | "elicitation_dialog" => ("waiting", None),
            "idle_prompt" => ("ended", None),
            _ => return None,
        },
        _ => return None,
    };
    let id = session(payload)?;
    Some(crate::HookEvent {
        source: source.to_owned(),
        session_id: id,
        at_ms: now,
        kind: "session-observation".into(),
        data: serde_json::json!({"turnId":text(&payload["promptId"]),"state":state,
            "workspace":text(&payload["cwd"]),"outcome":outcome,"observedAtMs":now}),
    })
}

fn grok(caller: &Caller) -> bool {
    caller.nearest("grok").is_some()
        || caller.ancestors.iter().any(|p| {
            p.executable
                .file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|s| {
                    s.starts_with("grok-") && s.as_bytes().get(5).is_some_and(u8::is_ascii_digit)
                })
        })
}

fn origin(caller: &Caller, _session: &str) -> Origin {
    if !grok(caller)
        && !caller
            .ancestors
            .iter()
            .any(|p| (caller.installed)(&p.executable))
    {
        return Origin::unsupported();
    }
    let hud = caller
        .ancestors
        .iter()
        .any(|p| caller.system.packaged("agent-hud-acp", &p.executable));
    Origin {
        host: if hud { "unknown" } else { "cli" },
        target: Value::Null,
        interactive: !hud
            && caller
                .ancestors
                .first()
                .and_then(|p| p.pid)
                .is_some_and(|pid| caller.system.terminal(pid)),
        ask_channel: false,
        category: Some(if hud {
            Category::Desktop
        } else {
            Category::Cli
        }),
        app: hud.then_some(AGENT_HUD),
    }
}

/// Grok can run both vendors' hooks as well as its own.
pub static IMPORTS: Imported = Imported {
    by: "grok-cli",
    from: &["claude", "cursor"],
    rule: |caller, payload| payload["hookEventName"].is_string() && grok(caller),
};
