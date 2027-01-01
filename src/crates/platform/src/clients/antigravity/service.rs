//! Shared acquisition of an already-running Antigravity service. Account and
//! approval adapters share discovery; no app/server is launched or signed in.
use agent_hud_core::l10n::tr;
use reqwest::{blocking::Client, header::HeaderValue};
use serde_json::{json, Value};
use std::{
    sync::{Mutex, PoisonError},
    time::Instant,
};

mod answers;
mod conversations;
mod discovery;
mod kept;
mod message;
mod running;
mod start;

pub(crate) use start::app_start_endpoint;

use answers::answer_error;
pub(crate) use conversations::{Conversations, Outcome};
pub use kept::follow_routes;
use kept::{check_open, service};

pub use message::{message_session, MessageError, MessageSession};

/// The explicitly chosen GUI client, if the person pinned either app.
pub(crate) fn selected_gui_client(choice: agent_hud_agents::brand::Choice) -> Option<&'static str> {
    use agent_hud_agents::{antigravity, brand::Choice, split};
    match choice {
        Choice::Desktop => Some(antigravity::AGENT.id),
        Choice::Ide => Some(split::ANTIGRAVITY_IDE),
        Choice::Smart | Choice::Cli => None,
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Endpoint {
    scheme: &'static str,
    port: u16,
    pid: u32,
    csrf: HeaderValue,
    /// The client the server belongs to (`running::Server::client`).
    client: &'static str,
}
impl Endpoint {
    pub fn identity(&self) -> String {
        use sha2::{Digest, Sha256};
        let mut hash = Sha256::new();
        hash.update(self.pid.to_be_bytes());
        hash.update(self.scheme.as_bytes());
        hash.update(self.port.to_be_bytes());
        hash.update(self.csrf.as_bytes());
        format!("antigravity:{:x}", hash.finalize())
    }
    pub fn call(&self, method: &str, params: &Value) -> Result<Value, String> {
        self.ask(method, params).map_err(Unanswered::words)
    }
    /// One request to this service, never repeated here or on another.
    pub fn ask(&self, method: &str, params: &Value) -> Result<Value, Unanswered> {
        allowed(method).map_err(Unanswered::NotSent)?;
        service()
            .map_err(Unanswered::NotSent)?
            .ask(self, method, params)
    }
}
/// How a request that brought no answer ended. Only `NotSent` proves the
/// service never had it: a write that ends `Unconfirmed` may have been taken,
/// so it is never sent again, to this service or another.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unanswered {
    /// Stopped before it left, or no connection was made.
    NotSent(String),
    /// The service answered with an error of its own.
    Refused(String),
    /// It left, and no readable answer came back.
    Unconfirmed(String),
}
impl Unanswered {
    pub fn words(self) -> String {
        match self {
            Self::NotSent(words) | Self::Refused(words) | Self::Unconfirmed(words) => words,
        }
    }
}
struct State {
    endpoints: Vec<Endpoint>,
    complete: bool,
    failed_at: Option<Instant>,
}
struct Service {
    http: Client,
    state: Mutex<State>,
    resolve: Mutex<()>,
}
/// The requests that change something. Each goes to one chosen service, once
/// (`Endpoint::ask`, `MessageSession`), and never through `call`, which asks
/// one service after another.
fn writes(method: &str) -> bool {
    matches!(
        method,
        "HandleCascadeUserInteraction"
            | "StartCascade"
            | "SendUserCascadeMessage"
            | "SendAgentMessage"
            | "CancelCascadeInvocation"
    )
}
fn allowed(method: &str) -> Result<(), String> {
    if matches!(
        method,
        "GetUserStatus"
            | "RetrieveUserQuotaSummary"
            | "GetAllCascadeTrajectories"
            | "GetConversationMetadata"
            | "GetTrajectoryTurns"
            | "HandleCascadeUserInteraction"
            | "StartCascade"
            | "SendUserCascadeMessage"
            | "SendAgentMessage"
            | "CancelCascadeInvocation"
    ) {
        Ok(())
    } else {
        Err("Unsupported public Antigravity service operation".into())
    }
}
impl Service {
    fn send(&self, endpoint: &Endpoint, method: &str, params: &Value) -> Result<Value, String> {
        self.ask(endpoint, method, params)
            .map_err(Unanswered::words)
    }
    fn ask(&self, endpoint: &Endpoint, method: &str, params: &Value) -> Result<Value, Unanswered> {
        check_open().map_err(Unanswered::NotSent)?;
        let request = self
            .http
            .post(format!(
                "{}://127.0.0.1:{}/exa.language_server_pb.LanguageServerService/{method}",
                endpoint.scheme, endpoint.port
            ))
            .header("Connect-Protocol-Version", "1")
            .header("X-Codeium-Csrf-Token", endpoint.csrf.clone())
            .json(params);
        // A cold workspace can take longer than the local discovery and status reads.
        let request = match method {
            "StartCascade" | "SendUserCascadeMessage" | "SendAgentMessage" => {
                request.timeout(crate::delivery::DELIVERY_TIMEOUT)
            }
            _ => request,
        };
        let response = request.send().map_err(|error| {
            let words = tr!("Antigravity local service request failed");
            // No connection: nothing of the request reached the service.
            if error.is_connect() {
                Unanswered::NotSent(words)
            } else {
                Unanswered::Unconfirmed(words)
            }
        })?;
        if !response.status().is_success() {
            return Err(Unanswered::Refused(service_error(response)));
        }
        crate::accounts::http::read_json(response)
            .map_err(|failure| Unanswered::Unconfirmed(answer_error(failure)))
    }
    fn cached(&self) -> Vec<Endpoint> {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .endpoints
            .clone()
    }
}
/// Complete discovery is required by the permissions observer. Endpoint identity
/// includes the exact process, address and CSRF credential; none is exposed.
pub fn endpoints(fresh: bool) -> Result<Vec<Endpoint>, String> {
    service()?.discover(fresh, true)
}

/// Read every currently running service, serially. Each response keeps the
/// identity of its own endpoint so anonymous services cannot be conflated.
/// The account reader uses the CLI fallback only when no native quota is usable.
pub fn read_accounts(params: &Value) -> Result<Value, String> {
    let service = service()?;
    let endpoints = service.discover(true, false)?;
    let mut partial = !service
        .state
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .complete;
    let mut accounts = Vec::new();
    for endpoint in endpoints {
        match service.send(&endpoint, "GetUserStatus", params) {
            Ok(status) => {
                let mut entry =
                    json!({"source":endpoint.identity(),"client":endpoint.client,"status":status});
                if let Ok(summary) = service.send(
                    &endpoint,
                    "RetrieveUserQuotaSummary",
                    &json!({"forceRefresh": false}),
                ) {
                    entry["summary"] = summary;
                }
                accounts.push(entry);
            }
            Err(_) => partial = true,
        }
    }
    let cli = match running::cli_executable() {
        Ok(cli) => cli,
        Err(error) if accounts.is_empty() => return Err(error),
        Err(_) => {
            partial = true;
            None
        }
    };
    Ok(json!({"accounts":accounts,"partial":partial,"cliExecutable":cli}))
}

/// A read from the first service that answers it: quota and status reads may
/// use any. A write is refused here, as asking one service after another
/// could carry it out twice. Pending permissions instead retain and
/// revalidate an explicit Endpoint through `endpoints(true)`.
pub fn call(method: &str, params: &Value) -> Result<Value, String> {
    allowed(method)?;
    if writes(method) {
        return Err(WRITE_NEEDS_ONE_SERVICE.into());
    }
    if !crate::clients::runs(&agent_hud_agents::antigravity::LOCAL_SERVICE) {
        return Err(format!(
            "Antigravity local service acquisition is unsupported on {}",
            std::env::consts::OS
        ));
    }
    let service = service()?;
    for endpoint in service.cached() {
        if let Ok(value) = service.send(&endpoint, method, params) {
            return Ok(value);
        }
        let mut state = service.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.endpoints.retain(|old| old != &endpoint);
        state.complete = false;
    }
    let mut last = None;
    for endpoint in service.discover(true, false)? {
        match service.send(&endpoint, method, params) {
            Ok(value) => return Ok(value),
            Err(error) => last = Some(error),
        }
    }
    // A service that answered with its own error is reachable; say what it said.
    Err(last.unwrap_or_else(|| {
        tr!("No authenticated already-running Antigravity service is available")
    }))
}

const WRITE_NEEDS_ONE_SERVICE: &str = "An Antigravity write goes to one chosen service";

/// The service's own Connect error (`{"code","message"}`), limited in size.
/// These come from the loopback service and hold no credentials.
fn service_error(response: reqwest::blocking::Response) -> String {
    use std::io::Read;
    let status = response.status().as_u16();
    let mut bytes = Vec::new();
    let _ = response.take(4096).read_to_end(&mut bytes);
    let message = serde_json::from_slice::<Value>(&bytes)
        .ok()
        .and_then(|body| body["message"].as_str().map(str::to_owned))
        .filter(|text| !text.is_empty());
    match message {
        Some(text) => format!(
            "Antigravity: {}",
            text.chars().take(300).collect::<String>()
        ),
        None => format!("Antigravity local service returned HTTP {status}"),
    }
}

#[cfg(all(test, target_os = "windows"))]
#[path = "service_tests_windows.rs"]
mod windows_live_test;

#[cfg(test)]
mod tests;
