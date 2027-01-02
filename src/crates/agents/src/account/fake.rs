use super::*;
use crate::{Base, Os};
use std::{
    cell::RefCell,
    collections::HashMap,
    path::{Path, PathBuf},
    rc::Rc,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

#[path = "fake_engine.rs"]
mod fake_engine;
#[path = "fake_setup.rs"]
mod fake_setup;

pub struct FakeHost {
    pub os: Os,
    pub home: PathBuf,
    pub env: HashMap<String, String>,
    pub account_homes: HashMap<String, Vec<PathBuf>>,
    pub account_reports: HashMap<String, Vec<Value>>,
    /// Session ids HUD's hook evidence knows, by agent.
    pub known_sessions: HashMap<String, Vec<String>>,
    pub files: HashMap<PathBuf, Answer<Vec<u8>>>,
    /// Every file and database read, by path, and safe storage, by app.
    pub read: RefCell<Vec<PathBuf>>,
    /// Canonical targets for paths that resolve to another location.
    pub canonical_paths: HashMap<PathBuf, PathBuf>,
    pub secrets: HashMap<String, Answer<String>>,
    /// Desktop apps' cookies, by app, site and name joined with "|".
    pub cookies: HashMap<String, Answer<String>>,
    /// Electron safe-storage blobs this host can open, by exact ciphertext.
    pub sealed: HashMap<Vec<u8>, Answer<String>>,
    pub saved: Result<Option<Value>, String>,
    /// File details by path; a listed file without them is a small regular file.
    pub info: HashMap<PathBuf, FileInfo>,
    pub cancelled: bool,
    /// Stop after this many HTTP requests, when set.
    pub cancel_after_requests: Option<usize>,
    /// Native answers by agent and method.
    pub natives: HashMap<(String, String), Result<Value, String>>,
    /// Files as an agent leaves them once it was asked to renew its sign-in;
    /// with none, it could not.
    pub renewed: HashMap<PathBuf, Vec<u8>>,
    /// Every time one was asked to: the agent, and whether it may be started.
    pub renewals: RefCell<Vec<(String, bool)>>,
    pub consent: AtomicBool,
    /// Answers by URL; a URL not listed is unreachable.
    pub web: HashMap<String, Result<Value, HttpFailure>>,
    /// Sessions signed in in Agent HUD's window, by `provider|host`.
    pub web_sessions: HashMap<String, WebSession>,
    /// Answers by URL and the `Authorization` sent, before `web`.
    pub web_for: HashMap<(String, String), Result<Value, HttpFailure>>,
    /// Every request: URL and authorization.
    pub asked: RefCell<Vec<(String, Option<String>)>>,
    /// Every request's other headers.
    pub headers: RefCell<Vec<Vec<(String, String)>>>,
    /// Every request's credential headers and body.
    pub sent: RefCell<Vec<(Vec<(String, String)>, Option<Value>)>>,
    /// Real database files standing in for the paths a reader queries.
    pub databases: HashMap<PathBuf, PathBuf>,
    /// Agent HUD's own files, by name.
    pub own: RefCell<HashMap<String, Vec<u8>>>,
    /// Installed programs by name.
    pub executables: HashMap<String, PathBuf>,
    pub executable_versions: HashMap<PathBuf, String>,
    /// What every engine answers, by the id of the request it answers.
    pub engine_replies: HashMap<u64, Value>,
    /// Engine replies by the account home an engine is started with.
    pub engine_replies_by_home: HashMap<PathBuf, HashMap<u64, Value>>,
    /// What an engine prints as soon as it starts, by its first argument.
    pub engine_output: HashMap<String, Vec<Value>>,
    /// `engine_output` for a particular account home, as for replies.
    pub engine_output_by_home: HashMap<PathBuf, HashMap<String, Vec<Value>>>,
    /// Engine start failures, by the first argument.
    pub engine_start_errors: HashMap<String, String>,
    /// Whether an engine's output ends once it has nothing more to say.
    pub engine_ends: bool,
    /// Quota reading levels by agent; an agent not listed reads in full.
    pub quota_levels: HashMap<String, QuotaReading>,
    /// The way chosen for a provider's quota, by provider.
    pub quota_sources: HashMap<String, String>,
    /// Paces by clock; a clock not listed keeps its default.
    pub paces: HashMap<String, super::Pace>,
    pub occasion: Occasion,
    /// Every engine started: program, arguments, folder and environment.
    pub started: RefCell<Vec<(PathBuf, Vec<String>, String, Vec<(String, String)>)>>,
    /// Every message sent to an engine.
    pub engine_sent: Rc<RefCell<Vec<Value>>>,
    pub hook_reports: RefCell<Vec<Vec<String>>>,
}
impl FakeHost {
    pub fn new(home: &str) -> Self {
        Self {
            os: Os::MacOs,
            home: home.into(),
            env: HashMap::new(),
            account_homes: HashMap::new(),
            account_reports: HashMap::new(),
            known_sessions: HashMap::new(),
            files: HashMap::new(),
            read: RefCell::new(vec![]),
            canonical_paths: HashMap::new(),
            secrets: HashMap::new(),
            cookies: HashMap::new(),
            sealed: HashMap::new(),
            saved: Ok(None),
            info: HashMap::new(),
            cancelled: false,
            cancel_after_requests: None,
            natives: HashMap::new(),
            renewed: HashMap::new(),
            renewals: RefCell::new(vec![]),
            consent: AtomicBool::new(false),
            web: HashMap::new(),
            web_sessions: HashMap::new(),
            web_for: HashMap::new(),
            asked: RefCell::new(vec![]),
            headers: RefCell::new(vec![]),
            sent: RefCell::new(vec![]),
            databases: HashMap::new(),
            own: RefCell::new(HashMap::new()),
            executables: HashMap::new(),
            executable_versions: HashMap::new(),
            engine_replies: HashMap::new(),
            engine_replies_by_home: HashMap::new(),
            engine_output: HashMap::new(),
            engine_output_by_home: HashMap::new(),
            engine_start_errors: HashMap::new(),
            engine_ends: true,
            quota_levels: HashMap::new(),
            quota_sources: HashMap::new(),
            paces: HashMap::new(),
            occasion: Occasion::Schedule,
            started: RefCell::new(vec![]),
            engine_sent: Rc::new(RefCell::new(vec![])),
            hook_reports: Default::default(),
        }
    }
    /// Read-only quota checks use the saved access token and leave the refresh token on disk.
    #[track_caller]
    pub fn assert_read_only_access(&self, refresh: &str) {
        assert!(
            self.files.values().any(|file| match file {
                Answer::Found(bytes) => String::from_utf8_lossy(bytes).contains(refresh),
                _ => false,
            }),
            "the fixture must contain the refresh token"
        );
        for (url, _) in self.asked.borrow().iter() {
            assert!(!url.contains(refresh), "refresh token in request URL");
        }
        for (secrets, body) in self.sent.borrow().iter() {
            assert!(body.is_none(), "expected a read without a body");
            assert!(
                secrets.iter().all(|(_, value)| !value.contains(refresh)),
                "refresh token in credentials"
            );
        }
        for headers in self.headers.borrow().iter() {
            assert!(
                headers.iter().all(|(_, value)| !value.contains(refresh)),
                "refresh token in headers"
            );
        }
        assert!(self.own.borrow().is_empty(), "nothing is written");
    }
}
impl Host for FakeHost {
    fn account_homes(&self, agent: &str) -> Vec<PathBuf> {
        self.account_homes.get(agent).cloned().unwrap_or_default()
    }
    fn account_reports(&self, agent: &str) -> Vec<Value> {
        self.account_reports.get(agent).cloned().unwrap_or_default()
    }
    fn known_sessions(&self, agent: &str) -> Vec<String> {
        self.known_sessions.get(agent).cloned().unwrap_or_default()
    }
    fn os(&self) -> Os {
        self.os
    }
    fn home(&self) -> &Path {
        &self.home
    }
    fn folder(&self, base: Base) -> PathBuf {
        match base {
            Base::Home => self.home.clone(),
            Base::AppData => self.home.join("AppData"),
            Base::DataHome => self.home.join(".local/share"),
            Base::ConfigHome => self.home.join(".config"),
        }
    }
    fn file_info(&self, path: &Path) -> Answer<FileInfo> {
        if let Some(info) = self.info.get(path) {
            return Answer::Found(*info);
        }
        if self.databases.contains_key(path) {
            return Answer::Found(FileInfo {
                len: 4096,
                modified_ms: None,
                symlink: false,
            });
        }
        match self.files.get(path) {
            Some(Answer::Found(bytes)) => Answer::Found(FileInfo {
                len: bytes.len() as u64,
                modified_ms: None,
                symlink: false,
            }),
            Some(Answer::Unsupported) => Answer::Unsupported,
            Some(Answer::Denied) => Answer::Denied,
            Some(Answer::Missing) | None => Answer::Missing,
            Some(_) => Answer::Failed,
        }
    }
    /// The files and folders right under `path`, folders implied by the
    /// files below them.
    fn list_dir(&self, path: &Path) -> Answer<Vec<PathBuf>> {
        let mut entries: Vec<PathBuf> = self
            .files
            .keys()
            .filter_map(|file| {
                let rest = file.strip_prefix(path).ok()?;
                Some(path.join(rest.components().next()?))
            })
            .collect();
        entries.sort();
        entries.dedup();
        if entries.is_empty() {
            Answer::Missing
        } else {
            Answer::Found(entries)
        }
    }
    fn cancelled(&self) -> bool {
        self.cancelled
            || self
                .cancel_after_requests
                .is_some_and(|count| self.asked.borrow().len() >= count)
    }
    fn executable(&self, name: &str) -> Option<PathBuf> {
        self.executables.get(name).cloned()
    }
    fn executable_version(&self, program: &Path) -> Option<String> {
        self.executable_versions.get(program).cloned()
    }
    fn report_hook_review(&self, _: &Path, events: &[String]) {
        self.hook_reports.borrow_mut().push(events.to_vec());
    }
    fn start_engine(&self, start: &EngineStart) -> Result<Box<dyn Engine>, String> {
        fake_engine::start(self, start)
    }
    fn renew_sign_in(&self, agent: &str, start: bool) -> Result<(), String> {
        self.renewals.borrow_mut().push((agent.into(), start));
        match self.renewed.is_empty() {
            true => Err(format!("{agent} does not run")),
            false => Ok(()),
        }
    }
    fn native(&self, agent: &str, method: &str, _params: &Value) -> Result<Value, String> {
        self.natives
            .get(&(agent.to_owned(), method.to_owned()))
            .cloned()
            .unwrap_or_else(|| Err(format!("{agent} has no native {method} here")))
    }
    fn env(&self, name: &str) -> Option<&str> {
        self.env.get(name).map(String::as_str)
    }
    fn read_file(&self, path: &Path, limit: u64) -> Answer<Vec<u8>> {
        self.read.borrow_mut().push(path.into());
        let renewed = self.renewed.get(path);
        if let Some(bytes) = renewed.filter(|_| !self.renewals.borrow().is_empty()) {
            return Answer::Found(bytes.clone());
        }
        match self.files.get(path) {
            Some(Answer::Found(bytes)) => {
                Answer::Found(bytes[..bytes.len().min(limit as usize + 1)].to_vec())
            }
            Some(other) => other.clone(),
            None => Answer::Missing,
        }
    }
    fn canonical(&self, path: &Path) -> Option<PathBuf> {
        Some(
            self.canonical_paths
                .get(path)
                .cloned()
                .unwrap_or_else(|| path.into()),
        )
    }
    fn secret(&self, service: &str) -> Answer<String> {
        self.secrets
            .get(service)
            .cloned()
            .unwrap_or(Answer::Missing)
    }
    /// Listed in `secrets` as "service|account".
    fn app_secret(&self, service: &str, account: &str) -> Answer<String> {
        self.secrets
            .get(&format!("{service}|{account}"))
            .cloned()
            .unwrap_or(Answer::Missing)
    }
    fn app_cookie(&self, app: &str, site: &str, name: &str) -> Answer<String> {
        self.cookies
            .get(&format!("{app}|{site}|{name}"))
            .cloned()
            .unwrap_or(Answer::Missing)
    }
    fn unseal_safe_storage(&self, app: &str, encrypted: &[u8]) -> Answer<String> {
        self.read.borrow_mut().push(app.into());
        let mut scoped = app.as_bytes().to_vec();
        scoped.push(b'|');
        scoped.extend_from_slice(encrypted);
        self.sealed
            .get(&scoped)
            .or_else(|| self.sealed.get(encrypted))
            .cloned()
            .unwrap_or(Answer::Unsupported)
    }
    fn saved_credential(&self, _agent: &str) -> Result<Option<Value>, String> {
        self.saved.clone()
    }
    fn web_session(&self, provider: &str, host: &str) -> Option<WebSession> {
        self.web_sessions
            .get(&format!("{provider}|{host}"))
            .cloned()
    }
    fn consented(&self, _setting: &str) -> bool {
        self.consent.load(Ordering::Acquire)
    }
    fn occasion(&self) -> Occasion {
        self.occasion
    }
    fn quota_reading(&self, agent: &str) -> QuotaReading {
        *self.quota_levels.get(agent).unwrap_or(&QuotaReading::Full)
    }
    fn quota_source(&self, provider: &str) -> Option<String> {
        self.quota_sources.get(provider).cloned()
    }
    fn pace(&self, clock: &str) -> super::Pace {
        self.paces
            .get(clock)
            .copied()
            .unwrap_or_else(|| super::pace::default(clock))
    }
    fn http_json(&self, request: &HttpRequest) -> Result<Value, HttpFailure> {
        let pairs = |list: &[(&str, &str)]| {
            list.iter()
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                .collect::<Vec<_>>()
        };
        let authorization = request
            .secrets
            .iter()
            .find(|(name, _)| *name == "Authorization")
            .map(|(_, value)| (*value).to_owned());
        self.asked
            .borrow_mut()
            .push((request.url.into(), authorization.clone()));
        self.sent
            .borrow_mut()
            .push((pairs(request.secrets), request.body.cloned()));
        self.headers.borrow_mut().push(pairs(request.headers));
        authorization
            .and_then(|sent| self.web_for.get(&(request.url.to_owned(), sent)))
            .or_else(|| self.web.get(request.url))
            .cloned()
            .unwrap_or(Err(HttpFailure::Unreachable))
    }
    fn sqlite_rows(
        &self,
        path: &Path,
        sql: &str,
        params: &[&str],
        wait: Duration,
    ) -> Result<Vec<Vec<Value>>, DatabaseFailure> {
        self.read.borrow_mut().push(path.into());
        let real = self.databases.get(path).ok_or(DatabaseFailure::Missing)?;
        crate::sqlite::rows(real, sql, params, wait)
    }
    fn read_own(&self, name: &str, _limit: u64) -> Answer<Vec<u8>> {
        self.own
            .borrow()
            .get(name)
            .cloned()
            .map_or(Answer::Missing, Answer::Found)
    }
    fn write_own(&self, name: &str, bytes: &[u8]) -> Result<(), String> {
        self.own.borrow_mut().insert(name.into(), bytes.to_vec());
        Ok(())
    }
}
