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
            // The plain HTTP port the server's own file names first (since
            // Antigravity 2.42 it serves no HTTPS at all), then HTTPS on the
            // others, as `conversations::doors` does.
            let mut candidates = crate::os::listening_ports(server.pid)
                .unwrap_or_default()
                .into_iter()
                .filter(|_| !server.token.is_empty())
                .map(|port| match server.http == Some(port) {
                    true => ("http", port, server.token.clone()),
                    false => ("https", port, server.token.clone()),
                })
                .collect::<Vec<_>>();
            candidates.sort_by_key(|(scheme, ..)| *scheme != "http");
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
