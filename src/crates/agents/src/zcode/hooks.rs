//! ZCode's permission and completion hooks, in its nested settings layout.
//! Its plans stay with the client.
use crate::hooks::{
    stop, Began, Begin, CallNote, Completed, Completion, Hooks, Launch, Layout, Permission, Reply,
    CALL_NOTE_MATCHER,
};
use crate::{text, Location, PerOs, Support};
use serde_json::Value;

pub static HOOKS: Hooks = Hooks {
    settings: Some(Location::home(&[], &[".zcode/cli"], "config.json")),
    aliases: &[],
    environment: &[],
    layout: Layout::NestedGroups,
    permission: Some(Permission {
        timeout: 86_400,
        unanswerable: &["ExitPlanMode"],
        rules: true,
        plans: false,
        reviewer_gate: false,
        settles_in_transcript: false,
        unattended: None,
        policy: None,
        opt_in: false,
        reply: Reply::HookSpecificOutput,
    }),
    completion: Some(Completion {
        event: "Stop",
        timeout: 5,
        read: completed,
        enrich: None,
        reply: None,
        begin: Some(Begin {
            events: &["UserPromptSubmit", "PostToolUse"],
            read: began,
        }),
    }),
    origin: None,
    call_note: Some(CallNote {
        begin: "PreToolUse",
        // ZCode ends a failed call with its own event, so the note goes.
        end: &["PostToolUse", "PostToolUseFailure"],
        matcher: CALL_NOTE_MATCHER,
        timeout: 10,
    }),
    attention: false,
    compaction: None,
    rewake: None,
    prefixed_sessions: true,
    session: None,
    launch: PerOs {
        macos: Support::Verified(Launch::Command),
        // ZCode starts a `process` handler from its argument list with no
        // shell (ZCode Docs, Hooks: Runners), so Windows takes the same
        // executable and arguments. Run end to end on ZCode 4.2.0, Windows 11.
        windows: Support::Verified(Launch::Process),
        linux: Support::Unverified(Launch::Command),
    },
};

fn began(payload: &Value) -> Option<Began> {
    let session = text(&payload["session_id"])?;
    Some(Began {
        session: session.into(),
        turn: session.into(),
        workspace: text(&payload["cwd"]).map(str::to_owned),
        waiting: false,
    })
}

fn completed(payload: &Value, now_ms: i64) -> Option<Completed> {
    stop(payload, now_ms, false)
}
