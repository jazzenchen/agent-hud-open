use agent_hud_agents::HookEvent;
use std::path::Path;

/// StopCancelled can be delivered after the next UserPromptSubmit. Grok's
/// permission/idle notifications can omit promptId: only renew a known turn.
pub(super) fn current(data: &Path, event: &mut HookEvent) -> bool {
    if !matches!(event.kind.as_str(), "session-observation" | "completion")
        || event.data["state"] == "running"
    {
        return true;
    }
    let Some(old) = super::inbox::last(data, event, "session-observation") else {
        return event.data["turnId"].is_string();
    };
    if event.data["turnId"].is_string()
        && old.data["turnId"].is_string()
        && event.data["turnId"] != old.data["turnId"]
    {
        return false;
    }
    // A delayed Stop must never be allowed to take the new turn's queue.
    // A follow-up handed to Stop uses the same promptId, but its synthetic
    // running observation carries the delivery id instead.
    if event.kind == "completion" {
        return old.data["state"] != "ended" || old.data["outcome"].is_null();
    }
    if old.data["state"] == "ended" {
        return false;
    }
    if super::inbox::last(data, event, "completion")
        .is_some_and(|done| done.at_ms >= old.at_ms && done.data["turnId"] == old.data["turnId"])
    {
        return false;
    }
    if event.data["turnId"].is_null() {
        event.data["turnId"] = old.data["turnId"].clone();
    }
    for field in ["startedAtMs", "prompt", "delivered"] {
        if !old.data[field].is_null() {
            event.data[field] = old.data[field].clone();
        }
    }
    true
}
