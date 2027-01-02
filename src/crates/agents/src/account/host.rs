//! What a reader asks of the host: its answers, HTTP requests (`http`),
//! engines it starts, and web sign-ins.
use super::{DatabaseFailure, HttpFailure, HttpRequest};
use crate::{Base, Os};
use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// What a host found, or why it found nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer<T> {
    Found(T),
    /// Nothing is there: no such file or stored item.
    Missing,
    /// This operating system has no such store or facility.
    Unsupported,
    /// The system or the user refused access.
    Denied,
    /// It is there but could not be read.
    Failed,
}
impl<T> Answer<T> {
    pub fn found(self) -> Option<T> {
        match self {
            Answer::Found(value) => Some(value),
            _ => None,
        }
    }
}

/// What the file system says about a path, without following a final link.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileInfo {
    pub len: u64,
    /// Last modified, in milliseconds since 1970, where the system keeps it.
    pub modified_ms: Option<i64>,
    pub symlink: bool,
}

/// What starts a client's program as a JSON-lines engine.
pub struct EngineStart<'a> {
    pub executable: &'a Path,
    pub args: &'a [&'a str],
    /// The engine's working folder, by name, under Agent HUD's own folder
    /// for account engines.
    pub folder: &'a str,
    /// Environment the engine gets on top of the user's.
    pub env: &'a [(&'a str, String)],
}

/// A client's program speaking JSON lines on stdin and stdout, started by
/// the host. It is never sent a prompt. Dropping it ends the process.
pub trait Engine {
    fn send(&mut self, value: &Value) -> Result<(), String>;
    /// The next stdout line that is JSON; lines that are not are skipped.
    /// None at the deadline or when the output ends.
    fn next(&mut self, deadline: Instant) -> Option<Value>;
    /// Whether the output has ended (the engine exited or closed stdout),
    /// rather than the wait running out.
    fn ended(&self) -> bool;
    /// Every stdout line until the output ends or the deadline, joined and
    /// read as one JSON value, for a command that prints JSON across lines.
    fn joined(&mut self, deadline: Instant) -> Option<Value>;
    /// The start of what the engine wrote to stderr, at most `limit`
    /// characters; None when it wrote nothing.
    fn stderr_preview(&self, limit: usize) -> Option<String>;
}

/// A quota the vendor shows only on its own site, read with a sign-in the
/// user makes there inside Agent HUD's own window. The user starts it, from
/// the agent's block or its settings; Agent HUD never opens it by itself,
/// never reads a browser's or another app's session, and keeps only the
/// session the window ends with, on this computer.
pub struct WebSignIn {
    /// The sites an account can be on, such as an international and a China
    /// one; each keeps its own session.
    pub sites: &'static [WebSite],
}
pub struct WebSite {
    /// The host whose session is kept, such as `qoder.com`.
    pub host: &'static str,
    /// What the sign-in names, such as "Qoder" or "Qoder CN".
    pub name: &'static str,
    /// The page the window opens to sign in.
    pub sign_in: &'static str,
}
/// The session the user signed in with in Agent HUD's window: the cookies
/// the site set for its host, as one `Cookie` header, and the browser
/// identity they were set for, which some sites bind them to.
#[derive(Clone, Debug, PartialEq)]
pub struct WebSession {
    pub host: String,
    pub cookie: String,
    pub user_agent: String,
}
/// A browser identity for a web session in tests. A real session carries the
/// identity its sign-in window presented (the host's `web_sign_in`).
pub const WEB_USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36";

/// Why an account is read now, for a reader whose source must not be asked on
/// a timer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Occasion {
    /// The person asked: Refresh in the panel, the menu or Settings.
    Asked,
    /// Any other: the first since Agent HUD started, the interval, a turn that ended, a client's callback or a
    /// changed setting.
    #[default]
    Schedule,
}

/// What an account reader may ask of the machine it runs on. Platform
/// implements it once per operating system.
pub trait Host {
    /// Read an opted-in desktop usage page on the serial account worker.
    /// Headless hosts have no browser and return no observation.
    fn usage_page(
        &self,
        _provider: &str,
        _script: &'static str,
        _cancel: &dyn Fn() -> bool,
    ) -> Option<Value> {
        None
    }
    /// The operating system the engine runs on.
    fn os(&self) -> Os;
    /// The user's home folder.
    fn home(&self) -> &Path;
    /// A base folder on this machine: home, or application data.
    fn folder(&self, base: Base) -> PathBuf;
    /// An environment variable of the user's session.
    fn env(&self, name: &str) -> Option<&str>;
    /// Additional client homes selected in Agent HUD for subscription readings.
    fn account_homes(&self, _agent: &str) -> Vec<PathBuf> {
        Vec::new()
    }
    /// Sanitized subscription reports supplied by a connected client's callback.
    fn account_reports(&self, _agent: &str) -> Vec<Value> {
        Vec::new()
    }
    /// Session ids Agent HUD's own hook evidence already knows for `agent`.
    /// Account readers may scope fetched per-session facts to these ids only.
    fn known_sessions(&self, _agent: &str) -> Vec<String> {
        Vec::new()
    }
    /// A file's first `limit + 1` bytes, so the caller can tell a file over
    /// its limit from one that fits.
    fn read_file(&self, path: &Path, limit: u64) -> Answer<Vec<u8>>;
    /// A file's last `limit` bytes, all of a smaller one. The default reads
    /// the file whole, up to 64 MiB; a host that can seek reads only the end.
    fn read_tail(&self, path: &Path, limit: u64) -> Answer<Vec<u8>> {
        match self.read_file(path, 64 * 1024 * 1024) {
            Answer::Found(bytes) => {
                let start = bytes.len().saturating_sub(limit as usize);
                Answer::Found(bytes[start..].to_vec())
            }
            other => other,
        }
    }
    /// The path with links resolved, when it exists.
    fn canonical(&self, path: &Path) -> Option<PathBuf>;
    /// A path's size, time and kind, without following a final link.
    fn file_info(&self, path: &Path) -> Answer<FileInfo>;
    /// The paths in a folder, in no particular order.
    fn list_dir(&self, path: &Path) -> Answer<Vec<PathBuf>>;
    /// The folder the desktop app named `app` keeps its data in: usually the
    /// one of its name under the app data folder, but an app may have moved
    /// it (the Claude desktop app's Windows package did).
    fn app_data(&self, app: &str) -> PathBuf {
        self.folder(Base::AppData).join(app)
    }
    /// A secret a client keeps in the system's credential store, by service
    /// name. `Unsupported` where this OS's store is not read yet.
    fn secret(&self, service: &str) -> Answer<String>;
    /// A cookie a desktop app built on Chromium keeps for `site`, decrypted:
    /// the Claude desktop app keeps its claude.ai sign-in this way. `app`
    /// names the app's data folder. The first read may ask the user to allow
    /// it; `Unsupported` where this OS's apps are not read yet.
    fn app_cookie(&self, _app: &str, _site: &str, _name: &str) -> Answer<String> {
        Answer::Unsupported
    }
    /// Opens what Electron's `safeStorage.encryptString` wrote for `app`.
    /// The first read may ask the user to allow it; `Unsupported` where this
    /// OS can't open it yet.
    fn unseal_safe_storage(&self, _app: &str, _encrypted: &[u8]) -> Answer<String> {
        Answer::Unsupported
    }
    /// The password an app keeps in the system's credential store under
    /// `service` and `account`. The first read may ask the user to allow it,
    /// and a refusal holds until Agent HUD restarts; `Unsupported` where this
    /// OS's store is not read yet.
    fn app_secret(&self, _service: &str, _account: &str) -> Answer<String> {
        Answer::Unsupported
    }
    /// The API credential the user saved in Agent HUD for this agent, if any.
    fn saved_credential(&self, agent: &str) -> Result<Option<Value>, String>;
    /// The session the user signed in with on `host` in Agent HUD's window
    /// for `provider` (`WebSignIn`), if any.
    fn web_session(&self, _provider: &str, _host: &str) -> Option<WebSession> {
        None
    }
    /// Whether the user turned on a reading that needs their consent, by its
    /// setting key. Checked again during a reading, since it can change.
    fn consented(&self, setting: &str) -> bool;
    /// Why this reading is made. A host that does not say is on its schedule.
    fn occasion(&self) -> Occasion {
        Occasion::Schedule
    }
    /// How far the user lets Agent HUD go to read `agent`'s quota
    /// (`quota_reading::SETTING`). Checked again during a reading, since it
    /// can change; `Full`, as before the setting, unless the user chose.
    fn quota_reading(&self, _agent: &str) -> super::QuotaReading {
        super::QuotaReading::Full
    }
    /// How often the user lets `clock` read on its own (`pace::SETTING`):
    /// a provider's id, or a way's clock (`pace::WAY_CLOCKS`). Checked again
    /// during a reading, since it can change; its default unless chosen.
    fn pace(&self, clock: &str) -> super::Pace {
        super::pace::default(clock)
    }
    /// The way the user chose to read `provider`'s quota through
    /// (`ways::SETTING`), by its id; none for the provider's own order.
    fn quota_source(&self, _provider: &str) -> Option<String> {
        None
    }
    /// A JSON document over HTTPS, at most `MAX_BODY` long.
    fn http_json(&self, request: &HttpRequest) -> Result<Value, HttpFailure>;
    /// Rows of a read-only query on a client's SQLite database, waiting at
    /// most `wait` for a writer (see `sqlite::rows`).
    fn sqlite_rows(
        &self,
        path: &Path,
        sql: &str,
        params: &[&str],
        wait: Duration,
    ) -> Result<Vec<Vec<Value>>, DatabaseFailure>;
    /// A file of Agent HUD's own in its data folder, by plain file name:
    /// what a reader remembers between readings. At most `limit + 1` bytes.
    fn read_own(&self, name: &str, limit: u64) -> Answer<Vec<u8>>;
    /// Replace a file of Agent HUD's own.
    fn write_own(&self, name: &str, bytes: &[u8]) -> Result<(), String>;
    /// An installed client's program, by name, from the places the client
    /// installs it on this OS.
    fn executable(&self, name: &str) -> Option<PathBuf>;
    /// Every copy of it [`Host::executable`] could take, in the order it
    /// would, for a reader that has to pass over one that is not the client.
    fn executables(&self, name: &str) -> Vec<PathBuf> {
        self.executable(name).into_iter().collect()
    }
    /// Version of this particular program, which may differ from the one on PATH.
    fn executable_version(&self, _program: &Path) -> Option<String> {
        None
    }
    /// A successful client hook report is independent of the quota response.
    fn report_hook_review(&self, _home: &Path, _events: &[String]) {}
    /// Start a client's program as an engine. It fails when the reading is
    /// being stopped.
    fn start_engine(&self, start: &EngineStart) -> Result<Box<dyn Engine>, String>;
    /// Whether the engine is stopping the reading: a reader that asks
    /// several services checks it between them.
    fn cancelled(&self) -> bool;
    /// Has `agent`'s own program renew the sign-in it keeps, where only that
    /// program may (`kimi::sign_in`). One that runs is asked; none is started
    /// for it unless `start`. No token comes back: the reader reads the
    /// agent's file again.
    fn renew_sign_in(&self, agent: &str, _start: bool) -> Result<(), String> {
        Err(format!("{agent} is not asked to renew its sign-in here"))
    }
    /// One call on a client's native channel, which platform runs per OS:
    /// Antigravity's local language server, for one. An agent without a
    /// channel here gets an error.
    fn native(&self, agent: &str, method: &str, params: &Value) -> Result<Value, String>;
}
