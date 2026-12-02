//! Isolated sign-ins run the provider's installed CLI in a new private folder.
//! Its exit status is the sign-in result. Its credentials stay with the CLI.
use super::{
    homes,
    profile_login::{self, Provider},
    AccountService,
};
use agent_hud_core::l10n::tr;
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Child,
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

pub(super) struct Run {
    provider: Provider,
    home: PathBuf,
    state: &'static str,
    error: Option<String>,
    auth_url: Option<String>,
    child: Option<Child>,
}

impl Run {
    pub(super) fn set_url(&mut self, url: String) {
        if self.state == "signing_in" && self.auth_url.is_none() {
            self.auth_url = Some(url);
        }
    }
    fn finish(&mut self, state: &'static str, error: Option<String>) {
        if self.state != "signing_in" {
            return;
        }
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.state = state;
        self.error = error;
        self.auth_url = None;
        if state != "completed" {
            // Only our fresh folder, only while it is still empty.
            let _ = fs::remove_dir(&self.home);
        }
    }

    fn status(&self, profiles: &[Value]) -> Value {
        let home = matches!(self.state, "signing_in" | "completed").then_some(&self.home);
        json!({
            "provider": self.provider.cli(), "state": self.state, "signInAvailable": true,
            "home": home, "authUrl": self.auth_url, "error": self.error,
            "profiles": profiles,
        })
    }
}

type SignIn = Arc<Mutex<Run>>;
pub(super) type Active = Mutex<Option<SignIn>>;

impl AccountService {
    pub fn profile_sign_in_start(&self, params: &Value) -> Result<Value, String> {
        let provider = Provider::from_params(params)?;
        if params["path"].as_str().is_some_and(|p| !p.is_empty()) {
            return Err("A new sign-in creates its own account folder".into());
        }
        let mut active = self
            .profile_sign_in
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(run) = active.as_ref() {
            let run = run.lock().unwrap_or_else(PoisonError::into_inner);
            if matches!(run.state, "signing_in" | "completed") {
                return if run.provider == provider {
                    Ok(run.status(&[]))
                } else {
                    Err(tr!("Finish or cancel the current account sign-in first."))
                };
            }
        }
        if self
            .context
            .cancelled
            .load(std::sync::atomic::Ordering::Acquire)
        {
            return Err(tr!("Account reading was stopped"));
        }
        let executable =
            crate::os::find_engine(&self.context.home, &self.context.env, provider.cli())
                .ok_or_else(|| match provider {
                    Provider::Claude => tr!("Install Claude Code before signing in to an account."),
                    Provider::Codex => tr!("Install Codex CLI before signing in to an account."),
                })?;
        let home = create_home(&self.context.data_dir, provider)?;
        let mut child = profile_login::spawn(&self.context, provider, &executable, &home)
            .inspect_err(|_| {
                let _ = fs::remove_dir(&home);
            })?;
        let stdout = child.stdout.take().expect("login stdout piped");
        let stderr = child.stderr.take().expect("login stderr piped");
        let run = Arc::new(Mutex::new(Run {
            provider,
            home,
            state: "signing_in",
            error: None,
            auth_url: None,
            child: Some(child),
        }));
        // The caller starts polling after receiving signing_in, even when a fast
        // CLI has already exited by the time this request returns.
        let status = run
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .status(&[]);
        let watch = Arc::clone(&run);
        let shared = Arc::clone(&self.shared);
        let result = profile_login::read_url(stdout, &run, provider)
            .and_then(|()| profile_login::read_url(stderr, &run, provider))
            .and_then(|()| {
                std::thread::Builder::new()
                    .name("agenthud-profile-login".into())
                    .spawn(move || {
                        if watch_login(watch) {
                            let wake = shared
                                .state
                                .lock()
                                .unwrap_or_else(PoisonError::into_inner)
                                .waker
                                .clone();
                            if let Some(wake) = wake {
                                wake();
                            }
                        }
                    })
                    .map(|_| ())
            });
        if result.is_err() {
            run.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .finish("failed", None);
            return Err(tr!("Account sign-in could not start."));
        }
        *active = Some(run);
        Ok(status)
    }

    pub fn profile_sign_in_status(&self, params: &Value) -> Result<Value, String> {
        let provider = Provider::from_params(params)?;
        let paths = params["homes"].as_array().map(Vec::as_slice).unwrap_or(&[]);
        let identities = {
            let state = self
                .shared
                .state
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            state
                .entries
                .get(provider.cli())
                .into_iter()
                .filter(|entry| !entry.failed)
                .flat_map(|entry| {
                    entry
                        .reading
                        .account
                        .iter()
                        .chain(&entry.reading.additional_accounts)
                })
                .filter(|row| row["stale"] != true)
                .filter_map(|row| {
                    Some((
                        PathBuf::from(row["home"].as_str()?),
                        row["label"].as_str().unwrap_or_default().to_owned(),
                    ))
                })
                .collect::<Vec<_>>()
        };
        // Account readers already canonicalize their added homes. Only match
        // an existing path with a single reported identity.
        let mut profiles = Vec::new();
        for item in paths {
            let resolved = homes::paths(&self.context.home, &json!([item]))?;
            let home = &resolved[0];
            let label = home.canonicalize().ok().and_then(|canonical| {
                let mut accounts = identities.iter().filter(|(path, _)| *path == canonical);
                let (_, label) = accounts.next()?;
                (accounts.next().is_none() && !label.is_empty()).then_some(label)
            });
            profiles.push(json!({"settingPath": item, "label": label}));
        }
        let active = self
            .profile_sign_in
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(run) = active.as_ref() {
            let run = run.lock().unwrap_or_else(PoisonError::into_inner);
            if run.provider == provider {
                return Ok(run.status(&profiles));
            }
        }
        Ok(json!({
            "provider": provider.cli(), "state": "idle", "signInAvailable": true,
            "home": null, "authUrl": null, "error": null, "profiles": profiles,
        }))
    }

    pub fn profile_sign_in_cancel(&self, provider: &str) -> Value {
        let active = self
            .profile_sign_in
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(run) = active.as_ref() {
            let mut run = run.lock().unwrap_or_else(PoisonError::into_inner);
            if run.provider.cli() == provider {
                if run.state == "completed" {
                    // The CLI succeeded but this profile may still be waiting for
                    // a settings write. Abandon registration and keep its files.
                    run.state = "cancelled";
                } else {
                    run.finish("cancelled", None);
                }
                return run.status(&[]);
            }
        }
        json!({"state": "idle", "provider": provider})
    }

    /// A successful CLI may need binding after Settings has closed.
    pub fn completed_profile(&self) -> Option<(&'static str, PathBuf)> {
        let active = self
            .profile_sign_in
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let run = active
            .as_ref()?
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        (run.state == "completed").then(|| (run.provider.cli(), run.home.clone()))
    }
    pub fn finish_profile_sign_in(&self) {
        if let Some(run) = self
            .profile_sign_in
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
        {
            run.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .finish("cancelled", None);
        }
    }
    pub fn profile_launch_command(&self, params: &Value) -> Result<Value, String> {
        super::launch_cmd::build(&self.context, params)
    }
}

fn watch_login(run: SignIn) -> bool {
    let deadline = Instant::now() + Duration::from_secs(180);
    loop {
        {
            let mut run = run.lock().unwrap_or_else(PoisonError::into_inner);
            let Some(child) = run.child.as_mut() else {
                return false;
            };
            match child.try_wait() {
                Ok(Some(status)) if status.success() => run.finish("completed", None),
                Ok(None) if Instant::now() < deadline => {}
                Ok(None) => run.finish("failed", Some(tr!("Account sign-in timed out."))),
                _ => run.finish("failed", Some(tr!("The CLI did not finish signing in."))),
            }
            if run.child.is_none() {
                return run.state == "completed";
            }
        }
        std::thread::sleep(Duration::from_millis(150));
    }
}

fn create_home(data_dir: &Path, provider: Provider) -> Result<PathBuf, String> {
    let profiles = data_dir.join("account-homes");
    let root = profiles.join(provider.cli());
    let path = root.join(format!("profile-{}", uuid::Uuid::new_v4()));
    for directory in [&profiles, &root, &path] {
        crate::os::private_directory(directory)
            .map_err(|_| tr!("The account profile folder could not be prepared."))?;
    }
    Ok(path)
}

#[cfg(test)]
#[path = "managed_profiles_tests.rs"]
mod tests;
