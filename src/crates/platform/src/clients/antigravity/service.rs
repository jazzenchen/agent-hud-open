//! Shared acquisition of an already-running Antigravity service. Account and
//! approval adapters share discovery; no app/server is launched or signed in.
use agent_hud_core::l10n::tr;
use reqwest::{blocking::Client, header::HeaderValue};
use serde_json::{json, Value};
use std::{
    sync::{Mutex, OnceLock, PoisonError},
    time::{Duration, Instant},
};

mod answers;
mod message;
mod running;
#[cfg(windows)]
mod start_windows;

#[cfg(windows)]
pub(crate) use start_windows::desktop_start_endpoint;

use answers::{answer_error, service_error};

pub use message::{message_session, MessageError, MessageSession};

#[derive(Clone, PartialEq, Eq)]
pub struct Endpoint {
    scheme: &'static str,
    port: u16,
    pid: u32,
    csrf: HeaderValue,
    /// The client the server belongs to (`running::Server::client`).
    client: &'static str,
    /// Configured `antigravityHomes` directory bound to this server, if any.
    home: Option<std::path::PathBuf>,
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
        allowed(method)?;
        service()?.send(self, method, params)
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
static SERVICE: OnceLock<Result<Service, String>> = OnceLock::new();

/// Stops while the local service is closed (`agents::access`). Asked before
/// every request (`service`) and before the search for a running service
/// reads its credentials (`running::servers_for`), so every caller is covered.
fn check_open() -> Result<(), String> {
    use agent_hud_agents::access::{Access, Use};
    match Access::BUILT_IN
        .closed_for_all(agent_hud_agents::antigravity::AGENT.id, Use::LocalService)
    {
        Some(_) => Err("Agent HUD does not use Antigravity's local service".into()),
        None => Ok(()),
    }
}
fn service() -> Result<&'static Service, String> {
    check_open()?;
    SERVICE
        .get_or_init(|| {
            let http = Client::builder()
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .danger_accept_invalid_certs(true)
                .connect_timeout(Duration::from_secs(1))
                .timeout(Duration::from_secs(2))
                .build()
                .map_err(|_| "Antigravity loopback client could not start".to_owned())?;
            Ok(Service {
                http,
                state: Mutex::new(State {
                    endpoints: Vec::new(),
                    complete: false,
                    failed_at: None,
                }),
                resolve: Mutex::new(()),
            })
        })
        .as_ref()
        .map_err(Clone::clone)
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
        let response = self
            .http
            .post(format!(
                "{}://127.0.0.1:{}/exa.language_server_pb.LanguageServerService/{method}",
                endpoint.scheme, endpoint.port
            ))
            .header("Connect-Protocol-Version", "1")
            .header("X-Codeium-Csrf-Token", endpoint.csrf.clone())
            .json(params)
            .send()
            .map_err(|_| tr!("Antigravity local service request failed"))?;
        if !response.status().is_success() {
            return Err(service_error(response));
        }
        crate::accounts::http::read_json(response).map_err(answer_error)
    }
    fn cached(&self) -> Vec<Endpoint> {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .endpoints
            .clone()
    }
    fn discover(&self, fresh: bool, strict: bool) -> Result<Vec<Endpoint>, String> {
        self.discover_for(fresh, strict, &[])
            .map(|(found, _)| found)
    }

    fn discover_for(
        &self,
        fresh: bool,
        strict: bool,
        extra_homes: &[std::path::PathBuf],
    ) -> Result<(Vec<Endpoint>, Vec<std::path::PathBuf>), String> {
        let _guard = self.resolve.lock().unwrap_or_else(PoisonError::into_inner);
        if !fresh && extra_homes.is_empty() {
            let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            if !state.endpoints.is_empty() && (!strict || state.complete) {
                return Ok((state.endpoints.clone(), Vec::new()));
            }
            if state
                .failed_at
                .is_some_and(|at| at.elapsed() < Duration::from_secs(5))
            {
                return Err(tr!(
                    "Start and sign in to Antigravity to use its local service"
                ));
            }
        }
        let (servers, active_homes) = running::servers_for(extra_homes)?;
        let expected = servers.len();
        let found = self.verify_servers(servers);
        let complete = found.len() == expected;
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.endpoints = found.clone();
        state.complete = complete;
        state.failed_at = found.is_empty().then(Instant::now);
        if strict && !complete {
            return Err(tr!(
                "Not every running Antigravity service could be verified"
            ));
        }
        Ok((found, active_homes))
    }

    fn verify_servers(&self, servers: Vec<running::Server>) -> Vec<Endpoint> {
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut found = Vec::new();
        for server in servers {
            if Instant::now() >= deadline {
                break;
            }
            let mut candidates = crate::os::listening_ports(server.pid)
                .unwrap_or_default()
                .into_iter()
                .filter(|_| !server.token.is_empty())
                .map(|port| ("https", port, server.token.clone()))
                .collect::<Vec<_>>();
            if let Some((port, token)) = server.extension {
                candidates.push(("http", port, token));
            }
            for (scheme, port, token) in candidates {
                if Instant::now() >= deadline {
                    break;
                }
                let Ok(mut csrf) = HeaderValue::from_str(&token) else {
                    continue;
                };
                csrf.set_sensitive(true);
                let endpoint = Endpoint {
                    scheme,
                    port,
                    pid: server.pid,
                    csrf,
                    client: server.client,
                    home: server.home.clone(),
                };
                let handshake = json!({"metadata":{"ideName":"antigravity","extensionName":"antigravity","locale":"en","ideVersion":"unknown"}});
                if self
                    .send(&endpoint, "GetUserStatus", &handshake)
                    .is_ok_and(|body| body["userStatus"].is_object())
                {
                    found.push(endpoint);
                    break;
                }
            }
        }
        found
    }
}
/// Complete discovery is required by the permissions observer. Endpoint identity
/// includes the exact process, address and CSRF credential; none is exposed.
pub fn endpoints(fresh: bool) -> Result<Vec<Endpoint>, String> {
    service()?.discover(fresh, true)
}

/// Read every currently running service, serially.
pub fn read_accounts(params: &Value) -> Result<Value, String> {
    read_accounts_for(params, &[])
}

pub fn read_accounts_for(
    params: &Value,
    extra_homes: &[std::path::PathBuf],
) -> Result<Value, String> {
    let service = service()?;
    let (endpoints, active_homes) = service.discover_for(true, false, extra_homes)?;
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
                if let Some(ref home) = endpoint.home {
                    entry["home"] = json!(home.to_string_lossy());
                }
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
    let active: Vec<String> = active_homes
        .into_iter()
        .map(|path| path.to_string_lossy().into_owned())
        .collect();
    Ok(json!({"accounts":accounts,"partial":partial,"cliExecutable":cli,"activeHomes":active}))
}

/// Quota reads may use the first readable service. Pending permissions instead
/// retain and revalidate an explicit Endpoint through `endpoints(true)`.
pub fn call(method: &str, params: &Value) -> Result<Value, String> {
    allowed(method)?;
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

#[cfg(all(test, target_os = "windows"))]
#[path = "service_tests_windows.rs"]
mod windows_live_test;

#[cfg(test)]
mod closed_tests {
    /// Both ways in stop before anything is looked for, so no caller finds a
    /// running service or reads its credentials.
    #[test]
    fn the_closed_service_is_neither_looked_for_nor_called() {
        let closed = super::check_open().unwrap_err();
        assert_eq!(super::service().err(), Some(closed.clone()));
        assert_eq!(super::running::servers_for(&[]).err(), Some(closed));
    }
}
