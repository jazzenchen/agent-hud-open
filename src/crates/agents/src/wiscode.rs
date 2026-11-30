//! WisCode's own append-only visible lifecycle records. The internal Codex
//! runtime is a model backend here; these sessions belong to WisCode.
use crate::discovery::AppNavigation;
use crate::transcript::{live, metering};
use crate::{Agent, Discovery, Location, Log, PerOs, Source, Support};
use serde::Deserialize;
use serde_json::json;
use std::path::Path;

pub mod account;
mod usage;
mod words;

pub use words::message_turn;

/// Version 2 adds native turn usage to previously indexed WisCode sessions.
pub const READER_VERSION: u16 = 2;

pub fn usage_observed(log: &Log) -> bool {
    log.source_state[usage::OBSERVED] == true
}

pub fn reported_context(log: &Log) -> Option<[u64; 2]> {
    let value = &log.source_state[usage::CONTEXT];
    Some([value[0].as_u64()?, value[1].as_u64()?])
}

const LIFECYCLE: Location = Location::home(&[], &[".wiscode"], "runtime/canonical/codex");
static SOURCES: [Source; 1] = [Source {
    reads_as: "wiscode",
    location: LIFECYCLE,
}];
static APP_NAVIGATION: AppNavigation = AppNavigation {
    kind: "wiscode-app",
    url: PerOs {
        macos: Support::Verified("wiscode://open"),
        windows: Support::Unsupported("The installed WisCode build registers this route on macOS."),
        linux: Support::Unsupported("The installed WisCode build registers this route on macOS."),
    },
};
static DISCOVERY: Discovery = Discovery {
    storage: &[LIFECYCLE],
    sessions: &[LIFECYCLE],
    apps: &["WisCode"],
    bundles: &["com.qihoo.coding.wiscode"],
    app_navigation: Some(&APP_NAVIGATION),
    commands: &["wiscode"],
    ..Discovery::NONE
};

pub static AGENT: Agent = Agent {
    id: "wiscode",
    name: "WisCode",
    sessions: true,
    hooks: None,
    observer: None,
    channel: None,
    program: None,
    replies: None,
    turns: None,
    items: Some(&words::ITEMS),
    sources: PerOs {
        macos: Support::Verified(&SOURCES),
        windows: Support::Unsupported("WisCode session files have only been observed on macOS."),
        linux: Support::Unsupported("WisCode session files have only been observed on macOS."),
    },
    discovery: &DISCOVERY,
};

/// Match the WisCode-owned visible journal only. The neighboring raw journal
/// and lineage sidecars are not inputs to the HUD.
pub fn accepts(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.strip_suffix(".jsonl.wiscode-visible.jsonl"))
        .is_some_and(|name| name.len() == 40 && name.bytes().all(|byte| byte.is_ascii_hexdigit()))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Event<'a> {
    #[serde(rename = "type")]
    kind: &'a str,
    provider: &'a str,
    logical_session_id: &'a str,
    generation: u64,
    sequence: u64,
    occurred_at: &'a str,
    phase: Option<&'a str>,
    client_task_id: Option<&'a str>,
    turn_ref: Option<usage::TurnRef<'a>>,
    usage: Option<usage::NativeUsage>,
    context_usage: Option<usage::NativeContext>,
}

fn valid_task_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_:.".contains(&byte))
}

/// Deserialize only lifecycle metadata. Prompt, tool output and account
/// fields in the journal are skipped and never enter the HUD's session store.
pub fn ingest(log: &mut Log, bytes: &[u8]) {
    let Ok(event) = serde_json::from_slice::<Event<'_>>(bytes) else {
        return;
    };
    if !matches!(
        event.kind,
        "runtime.turn"
            | "runtime.status"
            | "runtime.content"
            | "runtime.item"
            | "runtime.thinking"
            | "runtime.tool"
            | "runtime.context_usage"
            | "runtime.token"
    ) {
        return;
    }
    let session = event.logical_session_id;
    let generation = event.generation;
    let sequence = event.sequence;
    if event.provider != "codex"
        || generation == 0
        || sequence == 0
        || !crate::claude::transcript::uuid(session)
    {
        return;
    }
    let Some(time) = metering::date_ms(event.occurred_at) else {
        return;
    };
    if log
        .live
        .session_id
        .as_deref()
        .is_some_and(|observed| observed != session)
    {
        return;
    }
    let cursor = &log.source_state["wiscode"];
    let prior_generation = cursor["generation"].as_u64().unwrap_or(0);
    let prior_sequence = cursor["sequence"].as_u64().unwrap_or(0);
    if (generation, sequence) <= (prior_generation, prior_sequence) {
        return;
    }

    if event.kind == "runtime.turn" {
        let Some(task) = event.client_task_id.filter(|id| valid_task_id(id)) else {
            return;
        };
        let turn_id = format!("{generation}:{task}");
        match event.phase {
            Some("started") => {
                if log
                    .live
                    .turns
                    .iter()
                    .any(|turn| turn.id.as_deref() == Some(turn_id.as_str()))
                {
                    return;
                }
                log.live
                    .observe_source(&turn_id, true, Some(time), time, None);
                log.mark(Some(time), metering::MarkKind::Prompt);
                usage::new_turn(log);
            }
            Some("completed" | "failed" | "aborted" | "cancelled") => {
                // A late terminal for a different turn cannot close the current
                // turn, even when it was appended later to the same journal.
                if log.live.turns.back().is_some_and(|turn| {
                    turn.id.as_deref() != Some(turn_id.as_str()) && generation == prior_generation
                }) {
                    return;
                }
                let outcome = match event.phase {
                    Some("completed") => "completed",
                    Some("failed") => "failed",
                    _ => "interrupted",
                };
                log.live.terminal(Some(&turn_id), time, Some(outcome), None);
                usage::close_turn(log, session, &turn_id);
            }
            _ => return,
        }
        if !log.observed {
            log.own_id(session);
            log.live.session_id = Some(session.into());
            log.client = Some("wiscode".into());
            log.naming.fallback(format!("WisCode · {}", &session[..8]));
        }
        if log.live.started_at.is_none() {
            log.live.started_at = log.live.turns.front().and_then(|turn| turn.started);
        }
        log.clock(time);
    } else if generation == prior_generation && log.observed {
        if matches!(event.kind, "runtime.token" | "runtime.context_usage") {
            usage::observe(log, &event, time);
        }
        log.live.touch_running(time);
        if event.kind == "runtime.content" {
            live::newer(&mut log.live.last_message_at, time);
        }
        log.clock(time);
    } else {
        return;
    }
    log.source_state["wiscode"] = json!({"generation": generation, "sequence": sequence});
}

#[cfg(test)]
mod tests;
