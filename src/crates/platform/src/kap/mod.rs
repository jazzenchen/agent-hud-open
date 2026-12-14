//! Kimi Code's own local server, which speaks KAP (Kimi Agent Protocol
//! 1.0.0, REST under `/api/v1`), as Kimi documents it for other agents:
//! <https://github.com/MoonshotAI/kimi-code/blob/main/packages/kap-server/docs/kap.md>.
//!
//! Agent HUD only attaches to a server the person already runs, the Kimi
//! Code desktop app or `kimi web`, found as each registers itself in
//! `$KIMI_CODE_HOME/server/instances/*.json` (else `~/.kimi-code`). Only to
//! archive or restore a session, or to have Kimi Code renew its sign-in as the
//! person refreshes its quota, while none runs does it start one, `kimi web
//! --port 0 --json`, as that guide has other agents do, and ends it
//! (`Server::started`). It never starts `kimi acp` or `kimi -p`, and it names
//! no other client in its requests: it sends no client kind or client name
//! of Kimi's own.
//! The key is `server.token` beside them, or the one a started server prints;
//! it is read at each use and never kept, logged or put in an error. Only
//! loopback servers are used.
mod calls;
#[cfg(any(test, feature = "fixtures"))]
pub mod stand_in;
#[cfg(test)]
mod tests;

pub use calls::{Sent, Started};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The product name the desktop app registers with: preferred, as Kimi's
/// guide asks, so a new session shows in the window the person has open.
const DESKTOP: &str = "kimi-code-desktop";

/// How long a server has to answer whether it speaks KAP.
const PROBE: Duration = Duration::from_secs(2);

/// Why no server took a request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KapError {
    /// No Kimi Code desktop app or `kimi web` that speaks KAP runs here.
    NotRunning,
    /// The session is busy in Kimi, or held by another of its processes:
    /// nothing went in, and it can be tried again.
    InUse(String),
    /// The server turned it down, or could not be reached: nothing went in.
    Failed(String),
    /// Nobody can say whether it went in: never send it again.
    Uncertain(String),
}

impl std::fmt::Display for KapError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotRunning => f.write_str(NOT_RUNNING),
            Self::InUse(words) | Self::Failed(words) | Self::Uncertain(words) => f.write_str(words),
        }
    }
}

/// What the person reads when nothing runs to attach to.
pub const NOT_RUNNING: &str =
    "No Kimi Code desktop app or kimi web is running on this computer. Open Kimi Code first.";

/// A server that answered as one that speaks KAP, with the key it takes.
pub struct Server {
    origin: String,
    token: String,
    client: reqwest::blocking::Client,
}

impl std::fmt::Debug for Server {
    // The key stays out of every log and error.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Server")
            .field("origin", &self.origin)
            .finish_non_exhaustive()
    }
}

/// Kimi Code's own folder: `KIMI_CODE_HOME`, else `~/.kimi-code`.
pub fn kimi_home(home: &Path) -> PathBuf {
    let env = std::env::vars().collect::<crate::os::Environment>();
    crate::os::variable(&env, "KIMI_CODE_HOME").unwrap_or_else(|| home.join(".kimi-code"))
}

/// One registered server, as its file says.
#[derive(Debug, PartialEq)]
struct Instance {
    pid: i64,
    origin: String,
    desktop: bool,
    started_at: f64,
}

/// The servers registered in `kimi_home`, the desktop app's first, then the
/// newest; only those on this computer's loopback, whose process still runs.
fn registered(kimi_home: &Path) -> Vec<Instance> {
    let folder = kimi_home.join("server").join("instances");
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut found = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .filter_map(|path| instance(&std::fs::read_to_string(path).ok()?))
        .filter(|instance| crate::os::process_runs(instance.pid as i32, None))
        .collect::<Vec<_>>();
    found.sort_by(|a, b| {
        b.desktop
            .cmp(&a.desktop)
            .then(b.started_at.total_cmp(&a.started_at))
    });
    found
}

fn instance(text: &str) -> Option<Instance> {
    let value: Value = serde_json::from_str(text).ok()?;
    let port = value["port"]
        .as_u64()
        .filter(|port| (1..=65535).contains(port))?;
    let pid = value["pid"].as_i64().filter(|pid| *pid > 0)?;
    let host = match value["host"].as_str()? {
        "0.0.0.0" | "localhost" => "127.0.0.1".to_owned(),
        "::" | "::1" | "[::1]" => "[::1]".to_owned(),
        host if host.starts_with("127.") && host.parse::<std::net::Ipv4Addr>().is_ok() => {
            host.to_owned()
        }
        // Never a server on another address: the key would leave this
        // computer's loopback.
        _ => return None,
    };
    Some(Instance {
        pid,
        origin: format!("http://{host}:{port}"),
        desktop: value["product"] == DESKTOP,
        started_at: value["started_at"].as_f64().unwrap_or(0.0),
    })
}

/// The key the person's Kimi Code servers take, as Kimi keeps it.
fn token(kimi_home: &Path) -> Option<String> {
    let text = std::fs::read_to_string(kimi_home.join("server.token")).ok()?;
    let token = text.split_whitespace().collect::<String>();
    (!token.is_empty()).then_some(token)
}

fn client(timeout: Duration) -> Option<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder()
        // Loopback only: no proxy the system names may see the key.
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(PROBE)
        .timeout(timeout)
        .user_agent(concat!("agent-hud/", env!("CARGO_PKG_VERSION")))
        .build()
        .ok()
}

impl Server {
    /// The first registered server in `kimi_home` that answers its guide,
    /// `GET /api/v1/kap.md`, with the key: older ones, which speak no KAP,
    /// do not. `timeout` is how long each later request may take.
    pub fn find(kimi_home: &Path, timeout: Duration) -> Result<Self, KapError> {
        let instances = registered(kimi_home);
        if instances.is_empty() {
            return Err(KapError::NotRunning);
        }
        let token = token(kimi_home).ok_or(KapError::NotRunning)?;
        let probe = client(PROBE).ok_or(KapError::NotRunning)?;
        let speaks = |origin: &str| {
            probe
                .get(format!("{origin}/api/v1/kap.md"))
                .bearer_auth(&token)
                .send()
                .is_ok_and(|response| response.status().is_success())
        };
        let origin = instances
            .into_iter()
            .map(|instance| instance.origin)
            .find(|origin| speaks(origin))
            .ok_or(KapError::NotRunning)?;
        Ok(Self {
            origin,
            client: client(timeout).ok_or(KapError::NotRunning)?,
            token,
        })
    }

    /// The server that printed `line` as it was ready (`kimi web --json`):
    /// where it is on this computer's loopback, and the key made for it
    /// alone. None for any other line.
    pub fn started(line: &str, timeout: Duration) -> Option<Self> {
        let ready: Value = serde_json::from_str(line).ok()?;
        let port = ready["origin"]
            .as_str()?
            .strip_prefix("http://127.0.0.1:")?;
        let port: u16 = port.trim_end_matches('/').parse().ok()?;
        let token = ready["token"].as_str().filter(|token| !token.is_empty())?;
        Some(Self {
            origin: format!("http://127.0.0.1:{port}"),
            client: client(timeout)?,
            token: token.to_owned(),
        })
    }

    pub fn origin(&self) -> &str {
        &self.origin
    }
}

/// Kimi's id of the HUD's session `kimi:<id>:main`, or of a bare one.
pub fn server_session(session: &str) -> &str {
    let bare = session.strip_prefix("kimi:").unwrap_or(session);
    bare.strip_suffix(":main").unwrap_or(bare)
}

/// The HUD's id of Kimi's session `id`, as its reader names it.
pub fn hud_session(id: &str) -> String {
    format!("kimi:{id}:main")
}
