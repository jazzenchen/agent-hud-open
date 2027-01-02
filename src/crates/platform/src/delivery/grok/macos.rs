//! Grok Build's local Agents Window service. Its native client chooses the
//! session id at creation. Only SendMessage acknowledges a turn.
use super::{home, Failure, Result, StartConfig};
use crate::delivery::{valid_uuid, StartReceipt, StartRequest};
use agent_hud_agents::brand::Means;
use reqwest::blocking::Client;
use serde_json::{json, Value};
use std::{
    os::unix::fs::FileTypeExt,
    path::{Path, PathBuf},
    time::Duration,
};

#[path = "catalog.rs"]
mod catalog;

pub(in crate::delivery) fn models(
    config: &StartConfig,
    session: Option<&str>,
) -> Result<crate::delivery::models::Models> {
    let host = Host::connect(config)?;
    let current = match session {
        Some(session) => catalog::current(native_id(session)?, &mut |method, body| {
            host.call(method, body)
        })?,
        None => Value::Null,
    };
    catalog::list(&host.call("ListModels", json!({}))?, &current)
}

fn native_id(session: &str) -> Result<&str> {
    session
        .strip_prefix("cursor:")
        .filter(|id| valid_uuid(id))
        .ok_or_else(|| Failure::InvalidInput("Invalid Grok Build session".into()))
}

fn socket(config: &StartConfig) -> PathBuf {
    home(config).join("agent-host-daemon/daemon.sock")
}

pub(in crate::delivery) fn available(config: &StartConfig) -> bool {
    socket(config)
        .symlink_metadata()
        .is_ok_and(|m| m.file_type().is_socket())
}

struct Host(Client);

impl Host {
    fn connect(config: &StartConfig) -> Result<Self> {
        // Connect RPC over HTTP/2 on the user's local socket only.
        Client::builder()
            .unix_socket(socket(config))
            .http2_prior_knowledge()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .timeout(Duration::from_secs(12))
            .build()
            .map(Self)
            .map_err(|e| Failure::Unavailable(e.to_string()))
    }

    fn call(&self, method: &str, payload: Value) -> Result<Value> {
        let reply = self
            .0
            .post(format!(
                "http://localhost/agent.v1.AgentHostService/{method}"
            ))
            .header("connect-protocol-version", "1")
            .json(&payload)
            .send()
            .map_err(|error| {
                if error.is_connect() {
                    Failure::Unavailable("Open Grok Build to start a session".into())
                } else {
                    Failure::AcceptanceUncertain
                }
            })?;
        let status = reply.status();
        let data = reply
            .json::<Value>()
            .map_err(|_| Failure::AcceptanceUncertain)?;
        if !status.is_success() {
            return Err(Failure::Rejected(format!(
                "Grok Build {method} ({status}) {}",
                data["message"].as_str().unwrap_or_default()
            )));
        }
        Ok(data)
    }
}

fn send_turn(
    id: &str,
    message_id: &str,
    text: &str,
    model: Option<Value>,
    mut call: impl FnMut(&str, Value) -> Result<Value>,
) -> Result<String> {
    let mut body = json!({
        "sessionId": id,
        "messageId": message_id,
        "text": text,
        "turnOptions": {"hostFiresTurnHooks": true},
    });
    if let Some(model) = model {
        body["requestedModel"] = model;
    }
    let reply = call("SendMessage", body)?;
    reply["turnId"]
        .as_str()
        .filter(|id| valid_uuid(id))
        .map(str::to_owned)
        .ok_or(Failure::AcceptanceUncertain)
}

pub(in crate::delivery) fn send(
    config: &StartConfig,
    request: &crate::delivery::SendRequest,
) -> Result<String> {
    let id = native_id(&request.session_id)?;
    if !request.images.is_empty() {
        return Err(Failure::Unsupported(
            "Grok Build accepts a text prompt here".into(),
        ));
    }
    let host = Host::connect(config)?;
    follow_up(id, request, |method, body| host.call(method, body))
}

fn follow_up(
    id: &str,
    request: &crate::delivery::SendRequest,
    mut call: impl FnMut(&str, Value) -> Result<Value>,
) -> Result<String> {
    let current = catalog::current(id, &mut call)?;
    let model = catalog::requested(
        request.model.as_ref(),
        request.reasoning_effort.as_deref(),
        current,
        &mut call,
    )?;
    send_turn(id, &request.request_id, &request.text, model, call)
}

pub(in crate::delivery) fn start(
    config: &StartConfig,
    folder: &Path,
    request: &StartRequest,
) -> Result<StartReceipt> {
    if !request.images.is_empty() {
        return Err(Failure::Unsupported(
            "Grok Build accepts a text prompt here".into(),
        ));
    }
    let host = Host::connect(config)?;
    create(folder, request, |method, body| host.call(method, body))
}

fn create(
    folder: &Path,
    request: &StartRequest,
    mut call: impl FnMut(&str, Value) -> Result<Value>,
) -> Result<StartReceipt> {
    let model = catalog::requested(
        request.model.as_ref(),
        request.reasoning_effort.as_deref(),
        Value::Null,
        &mut call,
    )?;
    let id = uuid::Uuid::new_v4().to_string();
    call(
        "CreateSession",
        json!({
            "sessionId": id,
            "local": {},
            // SURFACE_TO_USER, the Agents Window's interactive policy.
            "sessionOptions": {"workspacePaths": [folder], "interactionPolicy": 3},
        }),
    )?;
    let title = request.session_title();
    if !title.is_empty() {
        // A cosmetic failure must not prevent delivery or cause a resend.
        let _ = call("SetSessionTitle", json!({"sessionId": id, "title": title}));
    }
    let mut receipt = StartReceipt {
        channel: Some(Means::AgentHost),
        session_id: Some(format!("cursor:{id}")),
        state: "started".into(),
        ..StartReceipt::blank(request.session_provider(), request.request_id.clone())
    };
    // Creation succeeded even if the first turn did not. Keep the native
    // id so the person can return to that same session in Agent HUD.
    match send_turn(&id, &request.request_id, &request.text, model, call) {
        Ok(turn) => receipt.turn_id = Some(turn),
        Err(error) => {
            receipt.state = if error == Failure::AcceptanceUncertain {
                "uncertain"
            } else {
                "rejected"
            }
            .into();
            receipt.words = Some(crate::delivery::starts::failure_words(&error));
            receipt.reason = Some(error.to_string());
        }
    }
    Ok(receipt)
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
