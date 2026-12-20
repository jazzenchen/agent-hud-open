//! Finding the running services: each language server's ports, kept once one
//! answers `GetUserStatus` with its token.
use super::{running, Endpoint, Service};
use agent_hud_core::l10n::tr;
use reqwest::header::HeaderValue;
use serde_json::json;
use std::{
    sync::PoisonError,
    time::{Duration, Instant},
};

impl Service {
    pub(super) fn discover(&self, fresh: bool, strict: bool) -> Result<Vec<Endpoint>, String> {
        let _guard = self.resolve.lock().unwrap_or_else(PoisonError::into_inner);
        if !fresh {
            let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            if !state.endpoints.is_empty() && (!strict || state.complete) {
                return Ok(state.endpoints.clone());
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
        let servers = running::servers()?;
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
        Ok(found)
    }

    pub(super) fn verify_servers(&self, servers: Vec<running::Server>) -> Vec<Endpoint> {
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut found = Vec::new();
        for server in servers {
            if Instant::now() >= deadline {
                break;
            }
            let ports = crate::os::listening_ports(server.pid).unwrap_or_default();
            let (plain, others): (Vec<u16>, Vec<u16>) =
                ports.into_iter().partition(|port| server.http == Some(*port));
            let mut candidates = Vec::new();
            if !server.token.is_empty() {
                candidates.extend(plain.into_iter().map(|port| ("http", port, server.token.clone())));
                candidates.extend(others.into_iter().map(|port| ("https", port, server.token.clone())));
            }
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
