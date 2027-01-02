//! TRAE CN desktop can submit into a different session than the one its
//! extension saw. Only UserPromptSubmit in the intended session can redeem
//! a reference. The extension never puts a message in a chat input.
use crate::claude_plugin::{valid_name, ClaudeChannel};
use crate::delivery::{hook_session_key, Provider};
use serde_json::{json, Value};
use std::{fs, path::Path, time::SystemTime};

const PREFIX: &str = "Agent HUD wake ";
const TTL: i64 = 30_000;

fn valid(token: &str) -> bool {
    token.len() == 32 && token.bytes().all(|b| b.is_ascii_hexdigit())
}

pub(super) fn reference<'a>(source: &str, flag: &str, payload: &'a Value) -> Option<&'a str> {
    if source != agent_hud_agents::trae::TRAE_CN.id
        || flag != "--completion-hook"
        || payload["hook_event_name"] != "UserPromptSubmit"
    {
        return None;
    }
    payload["prompt"]
        .as_str()?
        .trim()
        .strip_prefix(PREFIX)
        .filter(|t| valid(t))
}

fn reject() -> Value {
    json!({"decision":"block", "reason":"Agent HUD could not confirm this delivery. No message was handed over."})
}

pub(super) fn checked_reply(response: Option<Value>) -> Value {
    response
        .filter(|reply| {
            let fields = &reply["hookSpecificOutput"];
            fields["hookEventName"] == "UserPromptSubmit"
                && fields["additionalContext"]
                    .as_str()
                    .is_some_and(|s| !s.is_empty())
                && reply.get("decision").is_none()
        })
        .unwrap_or_else(reject)
}

pub(super) fn receive(data: &Path, payload: &Value) -> Value {
    redeem(data, payload).unwrap_or_else(reject)
}

fn redeem(data: &Path, payload: &Value) -> Option<Value> {
    let token = payload["traeWake"].as_str().filter(|s| valid(s))?;
    let root = data.join("hook-channel");
    let file = root.join("trae-wake").join(format!("{token}.json"));
    let metadata = fs::symlink_metadata(&file).ok()?;
    if !metadata.is_file() || metadata.len() > 4096 || !crate::os::owned_by_user(&file, &metadata) {
        return None;
    }
    let ticket: Value = serde_json::from_slice(&fs::read(&file).ok()?).ok()?;
    let now = super::now_ms();
    if !(0..=TTL).contains(&now.saturating_sub(ticket["at"].as_i64()?)) {
        return None;
    }
    let session = ticket["sessionId"].as_str()?;
    let raw = session.strip_prefix("trae-cn:")?;
    let workspace = ticket["workspace"].as_str()?;
    if !valid_name(raw) || workspace.is_empty() {
        return None;
    }
    let event = super::handed_event(agent_hud_agents::trae::TRAE_CN.id, payload);
    let same_session = event.as_ref().is_some_and(|e| {
        e.kind == "session-observation" && e.session_id == session && e.data["state"] == "running"
    });
    let same_project = event
        .as_ref()
        .and_then(|e| e.data["workspace"].as_str())
        .is_some_and(|actual| {
            actual
                .replace('/', "\\")
                .eq_ignore_ascii_case(&workspace.replace('/', "\\"))
        });
    let register = ticket["register"] == true;
    // A single callback owns the ticket, even on a mismatch. A diagnostic
    // always stops before inference and records only the two comparisons.
    let used = file.with_extension("used");
    let _exclusive = crate::os::private_file(&used, true).ok()?;
    if ticket["probe"] == true {
        let actual = event.as_ref().filter(|e| {
            e.kind == "session-observation"
                && e.data["state"] == "running"
                && e.session_id
                    .strip_prefix("trae-cn:")
                    .is_some_and(valid_name)
        });
        let expected = ticket["expectedSessionId"].as_str();
        let expected_new = register
            && expected.is_some_and(|id| {
                id != session && id.strip_prefix("trae-cn:").is_some_and(valid_name)
            });
        let mut registered = false;
        let mut registered_id: Option<String> = None;
        if expected_new && same_project {
            if let Some(event) = actual.filter(|e| Some(e.session_id.as_str()) == expected) {
                // Register only the real native session that answered this
                // one-use ticket. Keep no random prompt, hand over no body,
                // and never invent a completion or a turn end.
                let mut session = event.clone();
                if let Some(data) = session.data.as_object_mut() {
                    data.remove("prompt");
                    data.remove("title");
                    data.remove("delivered");
                    data.insert("state".into(), json!("idle"));
                    data.insert("registered".into(), json!(true));
                }
                if super::record_event(data, &session).is_ok() {
                    registered = true;
                    registered_id = expected.map(str::to_owned);
                }
            }
        }
        let result = if register {
            json!({
                "session":same_session,"project":same_project,"registered":registered,
                "sessionId":registered_id,"at":now
            })
        } else {
            // Ordinary probes keep their old answer and never reveal an
            // unknown actual id; an id is only reported after registration.
            json!({"session":same_session,"project":same_project,"at":now})
        };
        let _ = crate::delivery::atomic_json(&file.with_extension("result"), &result);
        return None;
    }
    if !(same_session && same_project) {
        return None;
    }
    let mut event = event?;
    let id = ticket["requestId"].as_str().filter(|s| valid_name(s))?;
    let key = hook_session_key(Provider::Trae, session)?;
    let channel = ClaudeChannel::new(root);
    let pending = channel.outcome(&key, id).ok()??;
    if pending["targetSession"] != session
        || pending["id"] != id
        || pending["text"].as_str()?.is_empty()
        || pending["expiresAt"].as_i64()? <= now
    {
        return None;
    }
    // claim() shares the exclusive file with the normal Stop handler, checks
    // withdrawal and expiry, and never takes a second message as a substitute.
    let text = channel.claim(&key, id, SystemTime::now()).ok()??;
    channel.started(&key, id, SystemTime::now()).ok()?;
    event.data["delivered"] = json!(id);
    event.data["prompt"] = json!(super::completion::bounded(
        &text,
        super::completion::PROMPT_LIMIT
    ));
    let _ = super::record_event(data, &event);
    Some(
        json!({"hookSpecificOutput":{"hookEventName":"UserPromptSubmit","additionalContext":text}}),
    )
}

#[cfg(test)]
mod tests;
