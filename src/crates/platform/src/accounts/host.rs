//! The `Host` the agents' account readers read through: this machine's files,
//! credential store, saved credentials, consents and HTTP client.
use super::{credentials, engine, http, web, AccountContext};
use agent_hud_agents::account::{
    Answer, DatabaseFailure, Engine, EngineStart, FileInfo, Host, HttpFailure, HttpRequest,
    WebSession,
};
use agent_hud_agents::{Base, Os};
use reqwest::header::HeaderValue;
use serde_json::Value;
use std::{
    fs,
    io::{ErrorKind, Read},
    path::{Path, PathBuf},
    sync::{atomic::Ordering, PoisonError},
    time::{Duration, UNIX_EPOCH},
};

fn answer<T>(error: std::io::Error) -> Answer<T> {
    match error.kind() {
        ErrorKind::NotFound => Answer::Missing,
        ErrorKind::PermissionDenied => Answer::Denied,
        _ => Answer::Failed,
    }
}

impl Host for AccountContext {
    fn os(&self) -> Os {
        crate::os::OS
    }
    fn home(&self) -> &Path {
        &self.home
    }
    fn folder(&self, base: Base) -> PathBuf {
        crate::os::folder(&self.home, &self.env, base)
    }
    fn env(&self, name: &str) -> Option<&str> {
        crate::os::environment_value(&self.env, name)
    }
    fn account_homes(&self, agent: &str) -> Vec<PathBuf> {
        self.account_homes.get(agent).cloned().unwrap_or_default()
    }
    fn account_reports(&self, agent: &str) -> Vec<Value> {
        let key = if agent == agent_hud_agents::antigravity::AGENT.id {
            super::homes::ANTIGRAVITY_CLI_KEY
        } else {
            agent
        };
        crate::hooks::account_reports(&self.data_dir, agent, &self.account_homes(key))
    }
    fn read_file(&self, path: &Path, limit: u64) -> Answer<Vec<u8>> {
        let mut bytes = Vec::new();
        match fs::File::open(path).and_then(|file| file.take(limit + 1).read_to_end(&mut bytes)) {
            Ok(_) => Answer::Found(bytes),
            Err(error) => answer(error),
        }
    }
    fn read_tail(&self, path: &Path, limit: u64) -> Answer<Vec<u8>> {
        use std::io::{Seek, SeekFrom};
        let mut bytes = Vec::new();
        let read = fs::File::open(path).and_then(|mut file| {
            let len = file.metadata()?.len();
            file.seek(SeekFrom::Start(len.saturating_sub(limit)))?;
            file.take(limit).read_to_end(&mut bytes)
        });
        match read {
            Ok(_) => Answer::Found(bytes),
            Err(error) => answer(error),
        }
    }
    fn canonical(&self, path: &Path) -> Option<PathBuf> {
        fs::canonicalize(path).ok()
    }
    fn file_info(&self, path: &Path) -> Answer<FileInfo> {
        match fs::symlink_metadata(path) {
            Ok(meta) => Answer::Found(FileInfo {
                len: meta.len(),
                modified_ms: meta
                    .modified()
                    .ok()
                    .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                    .map(|since| since.as_millis() as i64),
                symlink: meta.file_type().is_symlink(),
            }),
            Err(error) => answer(error),
        }
    }
    fn list_dir(&self, path: &Path) -> Answer<Vec<PathBuf>> {
        match fs::read_dir(path) {
            Ok(entries) => Answer::Found(entries.flatten().map(|entry| entry.path()).collect()),
            Err(error) => answer(error),
        }
    }
    fn secret(&self, service: &str) -> Answer<String> {
        crate::os::stored_secret(service)
    }
    fn app_cookie(&self, app: &str, site: &str, name: &str) -> Answer<String> {
        crate::os::app_cookie(&self.folder(Base::AppData), app, site, name)
    }
    fn app_data(&self, app: &str) -> PathBuf {
        let usual = self.folder(Base::AppData).join(app);
        if app != "Claude" {
            return usual;
        }
        // The one of its folders whose sign-in was written last: a folder it
        // moved out of keeps no config.json.
        crate::os::claude_desktop_bases(&self.home, &self.env)
            .into_iter()
            .filter_map(|base| {
                let written = fs::metadata(base.join("config.json"))
                    .ok()?
                    .modified()
                    .ok()?;
                Some((written, base))
            })
            .max_by_key(|(written, _)| *written)
            .map_or(usual, |(_, base)| base)
    }
    fn unseal_safe_storage(&self, app: &str, encrypted: &[u8]) -> Answer<String> {
        // The key is kept beside the data, so a moved folder is read where it is.
        let data = self.app_data(app);
        let usual = self.folder(Base::AppData);
        match (
            data.parent(),
            data.file_name().and_then(|name| name.to_str()),
        ) {
            (Some(parent), Some(name)) if data != usual.join(app) => {
                crate::os::unseal_safe_storage(parent, name, encrypted)
            }
            _ => crate::os::unseal_safe_storage(&usual, app, encrypted),
        }
    }
    fn app_secret(&self, service: &str, account: &str) -> Answer<String> {
        crate::os::app_secret(service, account)
    }
    fn saved_credential(&self, agent: &str) -> Result<Option<Value>, String> {
        if agent == agent_hud_agents::relays::MANUAL {
            return credentials::relay_sources(self).map(Some);
        }
        credentials::read(self, agent)
    }
    fn web_session(&self, provider: &str, host: &str) -> Option<WebSession> {
        // A sign-in being tried is the only session that reading sees.
        if let Some((trying, session)) = &self.trial_web {
            return (trying == provider && session.host == host).then(|| session.clone());
        }
        web::read(self, provider, host)
    }
    fn consented(&self, setting: &str) -> bool {
        if let Some(relay) = setting
            .strip_prefix(agent_hud_agents::relays::CONSENT)
            .and_then(|rest| rest.strip_prefix(':'))
        {
            return self
                .relay_consent
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .contains(relay);
        }
        setting == agent_hud_agents::copilot::account::CONSENT
            && self.copilot_consent.load(Ordering::Acquire)
    }
    fn quota_reading(&self, agent: &str) -> agent_hud_agents::account::QuotaReading {
        self.quota_levels
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(agent)
            .copied()
            .unwrap_or(agent_hud_agents::account::QuotaReading::Full)
    }
    fn http_json(&self, request: &HttpRequest) -> Result<Value, HttpFailure> {
        let mut builder = match request.body {
            Some(body) => self.http.post(request.url).json(body),
            None => self.http.get(request.url),
        }
        .timeout(request.timeout);
        for (name, value) in request.secrets {
            let mut value = HeaderValue::from_str(value).map_err(|_| HttpFailure::BadHeader)?;
            value.set_sensitive(true);
            builder = builder.header(*name, value);
        }
        for (name, value) in request.headers {
            builder = builder.header(*name, *value);
        }
        let response = builder.send().map_err(|_| HttpFailure::Unreachable)?;
        http::read_json(response)
    }
    fn sqlite_rows(
        &self,
        path: &Path,
        sql: &str,
        params: &[&str],
        wait: Duration,
    ) -> Result<Vec<Vec<Value>>, DatabaseFailure> {
        agent_hud_agents::sqlite::rows(path, sql, params, wait)
    }
    fn read_own(&self, name: &str, limit: u64) -> Answer<Vec<u8>> {
        self.read_file(&self.data_dir.join(name), limit)
    }
    fn write_own(&self, name: &str, bytes: &[u8]) -> Result<(), String> {
        fs::create_dir_all(&self.data_dir).map_err(|error| error.to_string())?;
        fs::write(self.data_dir.join(name), bytes).map_err(|error| error.to_string())
    }
    fn executable(&self, name: &str) -> Option<PathBuf> {
        crate::os::find_engine(&self.home, &self.env, name)
    }
    fn start_engine(&self, start: &EngineStart) -> Result<Box<dyn Engine>, String> {
        let mut rewritten: Vec<(&str, String)> = start.env.to_vec();
        let mut work_dir = self.data_dir.join("account-engines").join(start.folder);
        if start.folder == agent_hud_agents::antigravity::AGENT.id {
            if let Some(raw_home) = start
                .env
                .iter()
                .find(|(key, _)| *key == "HOME")
                .map(|(_, value)| value.as_str())
            {
                let sandbox = super::homes::sandbox_home(&self.data_dir, Path::new(raw_home))?;
                work_dir = sandbox.clone();
                let sandbox_str = sandbox.to_string_lossy().into_owned();
                for (key, value) in &mut rewritten {
                    if matches!(*key, "HOME" | "USERPROFILE") {
                        *value = sandbox_str.clone();
                    }
                }
            }
        }
        Ok(Box::new(engine::Engine::start(
            self,
            start.executable,
            start.args,
            &work_dir,
            &rewritten,
        )?))
    }
    fn cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }
    fn native(&self, agent: &str, method: &str, params: &Value) -> Result<Value, String> {
        if agent == agent_hud_agents::antigravity::AGENT.id {
            if method == "ReadAccounts" {
                crate::clients::antigravity::service::read_accounts_for(
                    params,
                    &self.account_homes(agent),
                )
            } else {
                crate::clients::antigravity::service::call(method, params)
            }
        } else {
            Err(format!("{agent} has no native channel"))
        }
    }
}
