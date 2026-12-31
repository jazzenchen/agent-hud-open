use super::{Wake, PAYLOAD_LIMIT};
use agent_hud_core::requests::Requests;
use serde_json::{json, Value};
use std::{
    path::Path,
    sync::{atomic::Ordering, Arc},
    time::Duration,
};
pub(super) struct Server(crate::os::pipe::Server);
impl Server {
    pub fn start(
        data: &Path,
        requests: Requests,
        wake: Wake,
        reminders: super::reminders::Reminders,
    ) -> Result<Self, String> {
        let folder = data.to_path_buf();
        let handler = Arc::new(
            move |message: Value, active: &std::sync::atomic::AtomicBool| {
                let (Some(source), Some(flag), Some(payload)) = (
                    message["source"].as_str(),
                    message["flag"].as_str(),
                    message.get("payload"),
                ) else {
                    return None;
                };
                if !active.load(Ordering::Acquire) {
                    return None;
                }
                if flag == "hook" {
                    if super::custom::receive(&folder, source, payload, &reminders) {
                        wake();
                    }
                    return Some(json!({}));
                }
                if flag != "--permission-hook" {
                    if source == agent_hud_agents::trae::TRAE_CN.id
                        && flag == "--completion-hook"
                        && payload.get("traeWake").is_some()
                    {
                        let reply = super::trae_wake::receive(&folder, payload);
                        if reply.get("hookSpecificOutput").is_some() {
                            wake();
                        }
                        return Some(reply);
                    }
                    // The event of a callback that could not write it (`entry`).
                    let mut response = json!({});
                    if let Some(event) = super::handed_event(source, payload) {
                        let _ = super::record_event(&folder, &event);
                        if let Some(claimed) = super::completion::claim_prompt(&folder, &event) {
                            response = claimed;
                        }
                    }
                    reminders.record(source, flag, payload);
                    wake();
                    return Some(response);
                }
                let waiting = || active.load(Ordering::Acquire);
                // An app that is going away says nothing: the hook then hands
                // the request to the next app (`held`). A live app that leaves
                // it to the client says so.
                super::wait_for_answer(
                    &folder, &requests, &reminders, source, flag, payload, waiting,
                )
                .or_else(|| waiting().then(super::held::no_answer))
            },
        );
        crate::os::pipe::Server::start(data, "hooks", PAYLOAD_LIMIT, PAYLOAD_LIMIT, handler)
            .map(Self)
    }
    pub fn is_listening(&self) -> bool {
        self.0.is_listening()
    }
}
/// A report to the app, and its reply. A permission request goes through
/// `exchange` (`held::ask_app`), which can wait for the next app.
pub(super) fn send(
    data: &Path,
    source: &str,
    flag: &str,
    payload: &Value,
) -> Result<Option<Value>, String> {
    if flag == "--permission-hook" {
        return Ok(super::held::ask_app(data, source, flag, payload));
    }
    crate::os::pipe::request(
        data,
        "hooks",
        &json!({"source":source,"flag":flag,"payload":payload}),
        PAYLOAD_LIMIT,
        PAYLOAD_LIMIT,
        Duration::from_secs(3),
        || false,
    )
}

/// A completion hook that carries a TRAE CN wake's one-use reference: the
/// reference decides what it woke, and the client's hook hears the reply.
/// Only Windows runs this channel, so only this file answers one; the
/// reference's own rules stay in `trae_wake`.
pub(super) fn wake_reference(
    data: &Path,
    source: &str,
    flag: &str,
    payload: &Value,
    called: (&str, &str),
    home: Option<&Path>,
    env: &std::collections::HashMap<String, String>,
    parents: &dyn Fn() -> Vec<crate::os::ProcessAncestor>,
) -> Option<Value> {
    let token = super::trae_wake::reference(source, flag, payload)?;
    let response = if super::switches::turned_off(data, called, home, env) {
        None
    } else {
        let mut event = agent_hud_agents::parse_event(source, flag, payload, super::now_ms())
            .ok()
            .flatten();
        if let Some(event) = &mut event {
            if let Some(data) = event.data.as_object_mut() {
                data.remove("title");
            }
            event.data["pids"] = json!(super::entry::ancestor_pids(&parents()));
        }
        send(
            data,
            source,
            flag,
            &json!({"traeWake":token, "event":event}),
        )
        .ok()
        .flatten()
    };
    Some(super::trae_wake::checked_reply(response))
}

/// One permission request handed to the app, and how the app answered it.
/// An error means no app took it.
pub(super) fn exchange(
    data: &Path,
    source: &str,
    flag: &str,
    payload: &Value,
    settled: &mut dyn FnMut() -> bool,
) -> Result<super::held::Exchange, String> {
    use super::held::Exchange;
    let limit = Duration::from_secs(86405);
    let started = std::time::Instant::now();
    let mut settled_here = false;
    let response = crate::os::pipe::request(
        data,
        "hooks",
        &json!({"source":source,"flag":flag,"payload":payload}),
        PAYLOAD_LIMIT,
        PAYLOAD_LIMIT,
        limit,
        || {
            settled_here = settled();
            settled_here
        },
    )?;
    Ok(match response {
        Some(response) => super::held::reply(response),
        // Settled in the client's window, or past the deadline.
        None if settled_here || started.elapsed() >= limit => Exchange::Nothing,
        // The pipe closed with nothing: the app went away.
        None => Exchange::Gone,
    })
}

#[cfg(test)]
#[path = "held_transport_tests.rs"]
mod held_tests;
