//! Settings signs in through the provider's CLI, then registers the finished
//! home with the same quota reader used for manually imported homes.
use crate::{l10n, Runtime};
use serde_json::{json, Value};

fn homes_key(provider: &str) -> Result<&'static str, String> {
    match provider {
        "claude" => Ok("claudeHomes"),
        "codex" => Ok("codexHomes"),
        _ => Err("Unknown CLI account provider".into()),
    }
}

impl Runtime {
    pub(super) fn account_profile_request(
        &mut self,
        method: &str,
        mut params: Value,
    ) -> Result<Value, String> {
        let provider = params["provider"].as_str().unwrap_or_default();
        let key = homes_key(provider)?;
        if self.is_demo() {
            return match method {
                "account_profile_sign_in_status" => Ok(json!({
                    "state":"idle", "provider":provider, "profiles":[], "signInAvailable":false
                })),
                _ => Err(l10n::tr("The demo leaves this setting alone.")),
            };
        }
        if method == "account_profile_sign_in_status" {
            let added = match self.register_completed_profile(Some(provider)) {
                Ok(added) => added,
                Err(error) => {
                    return Ok(json!({
                        "provider":provider, "state":"completed", "error":error,
                        "signInAvailable":true,
                    }));
                }
            };
            params["homes"] = self.core.profile_homes(key)?;
            let mut status = self
                .accounts
                .as_ref()
                .ok_or("Account service is unavailable")?
                .profile_sign_in_status(&params)?;
            status["added"] = json!(added);
            return Ok(status);
        }
        let accounts = self
            .accounts
            .as_ref()
            .ok_or("Account service is unavailable")?;
        match method {
            "account_profile_sign_in_start" => {
                accounts.profile_sign_in_start(&json!({"provider":provider}))
            }
            "account_profile_sign_in_cancel" => Ok(accounts.profile_sign_in_cancel(provider)),
            "account_profile_launch_command" => accounts.profile_launch_command(&params),
            _ => Err("Unknown CLI account action".into()),
        }
    }

    /// The collector registers a finished login even if Settings was closed
    /// while the person was in the browser. A failed save can be retried.
    pub(super) fn register_completed_profile(
        &mut self,
        requested_provider: Option<&str>,
    ) -> Result<bool, String> {
        let Some(accounts) = self.accounts.as_ref() else {
            return Ok(false);
        };
        let Some((provider, home)) = accounts.completed_profile() else {
            return Ok(false);
        };
        if requested_provider.is_some_and(|requested| requested != provider) {
            return Ok(false);
        }
        let key = homes_key(provider)?;
        let mut homes = self.core.profile_homes(key)?;
        let paths = homes
            .as_array_mut()
            .ok_or("Account sources must be a list of paths")?;
        let home = json!(home);
        if !paths.contains(&home) {
            paths.push(home);
            accounts.validate_account_homes(&homes)?;
            let snapshot = self
                .core
                .request("set_setting", json!({"key":key,"value":homes}))?;
            accounts.update_sources(&snapshot);
        }
        accounts.finish_profile_sign_in();
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_profile_requests_never_start_a_live_login() {
        let dir = tempfile::tempdir().unwrap();
        let mut demo = Runtime::demo(dir.path().join("demo"), None).unwrap();
        for provider in ["claude", "codex"] {
            let params = json!({"provider":provider});
            let status = demo
                .request("account_profile_sign_in_status", params.clone())
                .unwrap();
            assert_eq!(status["signInAvailable"], false);
            assert!(demo
                .request("account_profile_sign_in_start", params)
                .is_err());
        }
        assert!(demo
            .request(
                "account_profile_sign_in_status",
                json!({"provider":"antigravity"})
            )
            .is_err());
    }
}
