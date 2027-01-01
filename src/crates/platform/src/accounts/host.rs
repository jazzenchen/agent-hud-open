//! The `Host` the agents' account readers read through: this machine's files,
//! credential store, saved credentials, consents and HTTP client.
use super::{credentials, engine, http, web, AccountContext};
use agent_hud_agents::account::{
    Answer, DatabaseFailure, Engine, EngineStart, FileInfo, Host, HttpFailure, HttpRequest,
    WebSession,
};
use agent_hud_agents::{kimi, Base, Os};
use reqwest::header::HeaderValue;
use serde_json::Value;
use std::{
    fs,
    io::{ErrorKind, Read},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        PoisonError,
    },
    time::{Duration, UNIX_EPOCH},
};

fn answer<T>(error: std::io::Error) -> Answer<T> {
    match error.kind() {
        ErrorKind::NotFound => Answer::Missing,
        ErrorKind::PermissionDenied => Answer::Denied,
        _ => Answer::Failed,
    }
}

// Keep the previous TRAE history intact until the replacement is durable.
// Moving within one directory avoids cross-volume copies. On Windows the
// temporary handle must be closed before replacement.
fn replace_trae_cache(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let tmp = path.with_file_name(format!(".trae-{}.tmp", uuid::Uuid::new_v4()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    let result = written.and_then(|()| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

impl AccountContext {
    /// Each consent gates one reader and is shared with reads in flight.
    pub(super) fn consents(&self) -> [(&'static str, &'static str, &AtomicBool); 2] {
        use agent_hud_agents::{copilot, grok};
        [
            (
                copilot::account::PROVIDER.id,
                copilot::account::CONSENT,
                &self.copilot_consent,
            ),
            (
                grok::account::PROVIDER.id,
                grok::account::CONSENT,
                &self.grok_bot_consent,
            ),
        ]
    }
}

impl Host for AccountContext {
    fn usage_page(
        &self,
        provider: &str,
        script: &'static str,
        cancel: &dyn Fn() -> bool,
    ) -> Option<Value> {
        (self.page_reader.get()?)(provider, script, cancel)
    }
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
        crate::hooks::account_reports(&self.data_dir, agent, &self.account_homes(agent))
    }
    fn known_sessions(&self, agent: &str) -> Vec<String> {
        crate::hooks::known_sessions(&self.data_dir, agent)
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
        self.consents()
            .into_iter()
            .any(|(_, key, flag)| setting == key && flag.load(Ordering::Acquire))
    }
    fn occasion(&self) -> agent_hud_agents::account::Occasion {
        self.occasion
    }
    fn quota_reading(&self, agent: &str) -> agent_hud_agents::account::QuotaReading {
        self.quota_levels
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(agent)
            .copied()
            .unwrap_or(agent_hud_agents::account::QuotaReading::Full)
    }
    fn pace(&self, clock: &str) -> agent_hud_agents::account::Pace {
        self.paces
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(clock)
            .copied()
            .unwrap_or_else(|| agent_hud_agents::account::pace::default(clock))
    }
    fn quota_source(&self, provider: &str) -> Option<String> {
        self.quota_sources
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(provider)
            .cloned()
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
        if matches!(
            name,
            "trae-cn-session-usage.json" | "trae-cn-session-usage.backup.json"
        ) {
            return replace_trae_cache(&self.data_dir.join(name), bytes)
                .map_err(|error| error.to_string());
        }
        fs::write(self.data_dir.join(name), bytes).map_err(|error| error.to_string())
    }
    fn executable(&self, name: &str) -> Option<PathBuf> {
        crate::os::find_engine(&self.home, &self.env, name)
    }
    fn executables(&self, name: &str) -> Vec<PathBuf> {
        crate::os::find_engines(&self.home, &self.env, name)
    }
    fn executable_version(&self, program: &Path) -> Option<String> {
        crate::installs::version(program)
    }
    fn report_hook_review(&self, home: &Path, events: &[String]) {
        self.hook_reviews
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .record(home, events);
    }
    fn start_engine(&self, start: &EngineStart) -> Result<Box<dyn Engine>, String> {
        Ok(Box::new(engine::Engine::start(
            self,
            start.executable,
            start.args,
            &self.data_dir.join("account-engines").join(start.folder),
            start.env,
        )?))
    }
    fn cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }
    fn renew_sign_in(&self, agent: &str, start: bool) -> Result<(), String> {
        if agent != kimi::AGENT.id {
            return Err(format!("{agent} is not asked to renew its sign-in here"));
        }
        crate::delivery::kap::KapDriver::new(&self.home)
            .renew_account(&self.home, start)
            .map_err(|error| error.to_string())
    }
    fn native(&self, agent: &str, method: &str, params: &Value) -> Result<Value, String> {
        if agent == agent_hud_agents::gemini::AGENT.id && method == "UsageLimits" {
            return crate::os::gemini::usage(
                self.occasion() == agent_hud_agents::account::Occasion::Asked,
            );
        }
        if agent == agent_hud_agents::antigravity::AGENT.id {
            if method == "ReadAccounts" {
                crate::clients::antigravity::service::read_accounts(params)
            } else {
                crate::clients::antigravity::service::call(method, params)
            }
        } else {
            Err(format!("{agent} has no native channel"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trae_cache_replacement_updates_a_file_and_cleans_up_after_a_failed_move() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("data");
        crate::os::private_directory(&folder).unwrap();
        let path = folder.join("cache.json");
        replace_trae_cache(&path, b"old").unwrap();
        replace_trae_cache(&path, b"new").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"new");
        let occupied = folder.join("occupied");
        crate::os::private_directory(&occupied).unwrap();
        assert!(replace_trae_cache(&occupied, b"invalid").is_err());
        assert!(occupied.is_dir());
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 2);
    }
}

#[cfg(all(test, windows))]
mod windows;
