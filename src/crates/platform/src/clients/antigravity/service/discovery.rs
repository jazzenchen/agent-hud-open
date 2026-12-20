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
            for endpoint in candidates(&server, &ports) {
                if Instant::now() >= deadline {
                    break;
                }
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

fn endpoint(
    server: &running::Server,
    scheme: &'static str,
    port: u16,
    token: &str,
) -> Option<Endpoint> {
    if token.is_empty() {
        return None;
    }
    let mut csrf = HeaderValue::from_str(token).ok()?;
    csrf.set_sensitive(true);
    Some(Endpoint {
        scheme,
        port,
        pid: server.pid,
        csrf,
        client: server.client,
    })
}

/// The 2.42 desktop Hub can serve HTTP alone. Use the daemon's HTTP port
/// only if this process owns it. Other listeners still require TLS.
pub(super) fn doors(server: &running::Server, ports: &[u16]) -> Vec<Endpoint> {
    let (plain, others): (Vec<u16>, Vec<u16>) =
        ports.iter().partition(|port| server.http == Some(**port));
    let plain = plain
        .into_iter()
        .filter_map(|port| endpoint(server, "http", port, &server.token));
    let others = others
        .into_iter()
        .filter_map(|port| endpoint(server, "https", port, &server.token));
    plain.chain(others).collect()
}

fn candidates(server: &running::Server, ports: &[u16]) -> Vec<Endpoint> {
    let mut found = doors(server, ports);
    if let Some((port, token)) = &server.extension {
        found.extend(endpoint(server, "http", *port, token));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hub_without_https_and_older_extension_servers() {
        let mut server = running::Server::of(7, "hub", Some(54335));
        let hub = candidates(&server, &[54335]);
        assert_eq!(hub.len(), 1);
        assert_eq!((hub[0].scheme, hub[0].port), ("http", 54335));
        assert_eq!(hub[0].csrf, "hub");
        assert!(hub[0].csrf.is_sensitive());
        assert!(candidates(&server, &[]).is_empty());
        server.extension = Some((5678, "extension".into()));
        let old = candidates(&server, &[1234]);
        assert_eq!((old[0].scheme, old[0].port), ("https", 1234));
        assert_eq!((old[1].scheme, old[1].port), ("http", 5678));
        assert_eq!(old[1].csrf, "extension");
    }
}
