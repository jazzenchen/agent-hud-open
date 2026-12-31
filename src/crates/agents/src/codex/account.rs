//! Codex's quota: its CLI's own `app-server` (account/rateLimits/read and
//! account/read), the windows Codex's own sessions recorded (the desktop
//! app's account, which its engine signs in apart from `auth.json`), and Pi's
//! ChatGPT sign-in, which spends the same plan. The
//! same app-server also says which of Agent HUD's hooks wait for the user to
//! allow them (`hook_review`).
use super::hook_review;
use super::limits::parse;
use super::pi_usage::{read_pi, PI_ROUTE};
use super::quota_ways::{CLI, PI, SESSIONS};
use super::session_limits::with_sessions;
use crate::account::{
    append_notice, client_home_key, merge, read_by, variable, ways, EngineStart, Host, Provider,
    QuotaReading, Reading, StatusPage, Unread,
};
use crate::l10n::tr;
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// Codex's plan, read through its CLI's app-server and Pi's ChatGPT
/// sign-in.
pub static PROVIDER: Provider = Provider {
    status: Some(&STATUS),
    ways: &[&CLI, &SESSIONS, &PI],
    ..Provider::new("codex", read)
};
/// OpenAI's status page names Codex by its desktop home.
static STATUS: StatusPage = StatusPage {
    url: "https://status.openai.com/api/v2/summary.json",
    components: &["Codex in ChatGPT Desktop", "Responses", "Login"],
};

pub fn read(host: &dyn Host) -> Result<Reading, Unread> {
    let level = host.quota_reading(super::AGENT.id);
    let executable = host.executable("codex");
    let native = match executable.as_deref() {
        Some(executable) => read_native(host, executable),
        // No engine, as with the desktop app moved away: its sessions' record
        // is no sign-in to ask for, and without it Codex is to install.
        None => with_sessions(
            host,
            &default_home(host),
            Err(Unread::SignedOut(String::new())),
        )
        .map_err(|_| Unread::Failed(tr!("Install and sign in to read quota"))),
    };
    // Pi's ChatGPT sign-in is another program's: only when Codex reads in
    // full and Pi's own level lets its sign-in be read.
    let pi_level = host.quota_reading(crate::pi::AGENT.id);
    let pi = if level.allows(QuotaReading::Full) && pi_level.allows(QuotaReading::Full) {
        read_pi(host)
    } else {
        Ok(None)
    };
    let pi = pi.map(|found| {
        found.map(|mut pi| {
            read_by(&mut pi, crate::pi::AGENT.id);
            ways::mark(&mut pi, &PI);
            pi
        })
    });
    let result = match (native, pi) {
        (Ok(mut native), Ok(Some(pi))) => {
            // Pi signed in to the same ChatGPT account spends the same windows.
            for row in &mut native.quotas {
                if pi
                    .quotas
                    .iter()
                    .any(|quota| quota["accountId"] == row["accountId"])
                {
                    row["consumerRoutes"] = json!([PI_ROUTE]);
                }
            }
            merge(&mut native, pi);
            Ok(native)
        }
        (Ok(mut native), Err(error)) => {
            append_notice(&mut native, error.reason().to_owned());
            ways::unread(&mut native, &PI, &error);
            Ok(native)
        }
        (Ok(native), _) => Ok(native),
        (Err(error), Ok(Some(mut pi))) => {
            // Pi can be the only client installed. A configured Codex home
            // still needs its CLI, so a missing executable matters there.
            if executable.is_some() || !host.account_homes("codex").is_empty() {
                append_notice(&mut pi, error.reason().to_owned());
            }
            ways::unread(&mut pi, &CLI, &error);
            Ok(pi)
        }
        (Err(native), Err(pi)) => Err(Unread::combined(vec![native, pi]).expect("two failures")),
        (Err(error), _) => Err(error),
    };
    result.map(|mut reading| {
        attach_subscription_routes(host, &mut reading);
        reading
    })
}

/// Records custom `[model_providers.<id>]` routes in Codex's `config.toml`
/// that still target OpenAI's official ChatGPT subscription backend so plan
/// valuation and catalog pricing count their calls toward the Codex plan.
pub(super) fn attach_subscription_routes(host: &dyn Host, reading: &mut Reading) {
    for route in super::providers::subscription_routes(host).unwrap_or_default() {
        reading.services.push(json!({
            "client": "codex",
            "provider": "OpenAI",
            "product": "subscription-route",
            "route": route,
        }));
    }
}

/// `CODEX_HOME`, else `~/.codex`.
pub(super) fn default_home(host: &dyn Host) -> std::path::PathBuf {
    variable(host, "CODEX_HOME").unwrap_or_else(|| host.home().join(".codex"))
}

/// The default home, then each home added in Settings that is another one.
pub(super) fn homes(host: &dyn Host) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    std::iter::once(default_home(host))
        .chain(host.account_homes("codex"))
        .map(|home| host.canonical(&home).unwrap_or(home))
        .filter(|home| seen.insert(home.clone()))
        .collect()
}

fn read_native(host: &dyn Host, executable: &Path) -> Result<Reading, Unread> {
    over_homes(host, |home| {
        with_sessions(host, home, read_home(host, executable, home))
    })
}

/// Every home's reading as `read` makes it, merged: each notice and failure
/// names its home where there is more than one, and the reading fails only
/// when every home does.
pub(super) fn over_homes(
    host: &dyn Host,
    read: impl Fn(&Path) -> Result<Reading, Unread>,
) -> Result<Reading, Unread> {
    let homes = homes(host);
    let mut reading = Reading::empty("codex");
    let mut succeeded = false;
    let mut failures = Vec::new();
    for home in &homes {
        if host.cancelled() {
            return Err(tr!("Account reading was stopped").into());
        }
        let prefix = if homes.len() > 1 {
            format!("{}: ", home.display())
        } else {
            String::new()
        };
        let notice = match read(home) {
            Ok(mut account) => {
                succeeded = true;
                let notice = account.notice.take();
                merge(&mut reading, account);
                notice
            }
            Err(error) => {
                let error = error.prefixed(&prefix);
                let notice = error.reason().to_owned();
                failures.push(error);
                append_notice(&mut reading, notice);
                None
            }
        };
        if let Some(notice) = notice {
            append_notice(&mut reading, format!("{prefix}{notice}"));
        }
    }
    if succeeded {
        Ok(reading)
    } else {
        Err(Unread::combined(failures).expect("a failure per home"))
    }
}

fn start_server(
    host: &dyn Host,
    executable: &Path,
    home: &Path,
) -> Result<Box<dyn crate::account::Engine>, String> {
    let mut process = host.start_engine(&EngineStart {
        executable,
        args: &["app-server", "--listen", "stdio://"],
        folder: "codex",
        env: &[("CODEX_HOME", home.to_string_lossy().into_owned())],
    })?;
    process.send(&json!({"id":1,"method":"initialize","params":{"clientInfo":{"name":"agent_hud","title":"Agent HUD","version":"0.1.0"}}}))?;
    Ok(process)
}

/// Read only the client's hook decisions when an account query did not
/// already supply them. Never request a login, account or rate limits here.
pub fn check_hooks(host: &dyn Host, already_read: &HashSet<PathBuf>) -> Option<()> {
    let executable = host.executable("codex")?;
    let mut answered = false;
    for home in homes(host) {
        if host.cancelled() {
            break;
        }
        if !already_read.contains(&home) {
            answered |= check_home_hooks(host, &executable, &home).is_some();
        }
    }
    answered.then_some(())
}

fn check_home_hooks(host: &dyn Host, executable: &Path, home: &Path) -> Option<()> {
    let mut process = start_server(host, executable, home).ok()?;
    let deadline = Instant::now() + Duration::from_secs(20);
    while let Some(message) = process.next(deadline) {
        match message["id"].as_u64() {
            Some(1) if message["result"].is_object() => {
                process.send(&json!({"method":"initialized"})).ok()?;
                process.send(&hook_review::request(4, host.home())).ok()?;
            }
            Some(4) if message["result"]["data"].is_array() => {
                let events = hook_review::unreviewed(&message["result"]);
                host.report_hook_review(home, &events);
                return Some(());
            }
            Some(_) => break,
            None => {}
        }
    }
    None
}

pub(super) fn read_home(
    host: &dyn Host,
    executable: &Path,
    home: &Path,
) -> Result<Reading, Unread> {
    let mut process = start_server(host, executable, home)?;
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut grace = deadline;
    let mut limits = None;
    let mut refused = None::<String>;
    let mut account = Value::Null;
    let mut requires_openai_auth = None;
    let mut answered = false;
    // An app-server too old for hooks/list answers with an error: none wait.
    let mut hooks = None::<Vec<String>>;
    while let Some(message) = process.next(deadline.min(grace)) {
        let Some(id) = message["id"].as_u64() else {
            continue;
        };
        if message["error"].is_object() {
            // An engine without account/read still reports limits, only
            // without the signed-in email.
            if id == 3 {
                answered = true;
            } else if id == 4 {
                hooks = Some(Vec::new());
            } else if id == 2 {
                // Limits need a ChatGPT sign-in; account/read says why
                // there is none.
                refused = Some(
                    message["error"]["message"]
                        .as_str()
                        .unwrap_or("app-server error")
                        .to_owned(),
                );
                grace = Instant::now() + Duration::from_secs(2);
            } else {
                return Err(format!(
                    "Codex: {}",
                    message["error"]["message"]
                        .as_str()
                        .unwrap_or("app-server error")
                )
                .into());
            }
        } else if let Some(result) = message.get("result") {
            match id {
                1 => {
                    process.send(&json!({"method":"initialized"}))?;
                    process.send(&json!({"id":2,"method":"account/rateLimits/read"}))?;
                    process.send(&json!({"id":3,"method":"account/read","params":{}}))?;
                    process.send(&hook_review::request(4, host.home()))?;
                }
                2 => {
                    limits = Some(result.clone());
                    grace = Instant::now() + Duration::from_secs(2);
                }
                3 => {
                    account = result["account"].clone();
                    requires_openai_auth = result["requiresOpenaiAuth"].as_bool();
                    answered = true;
                }
                4 => {
                    let events = hook_review::unreviewed(result);
                    if result["data"].is_array() {
                        host.report_hook_review(home, &events);
                    }
                    hooks = Some(events);
                }
                _ => {}
            }
        }
        if (limits.is_some() || refused.is_some()) && answered && hooks.is_some() {
            break;
        }
    }
    let unreviewed_hooks = hooks.unwrap_or_default();
    if let (None, Some(error)) = (&limits, refused) {
        // No sign-in at all is Codex's own state: the last windows stay.
        if requires_openai_auth == Some(true) && account.is_null() {
            return Err(Unread::SignedOut(tr!(
                "Codex is not signed in. Run codex login with ChatGPT to read its quota"
            )));
        }
        return match no_plan_notice(&account, requires_openai_auth) {
            Some(notice) => {
                let mut reading = Reading::empty("codex");
                reading.notice = Some(notice);
                reading.unreviewed_hooks = unreviewed_hooks;
                Ok(reading)
            }
            None => Err(format!("Codex: {error}").into()),
        };
    }
    let limits = limits.ok_or_else(|| {
        if process.ended() {
            Unread::Failed(tr!(
                "Codex exited before reporting limits; check local sign-in"
            ))
        } else {
            Unread::transient(tr!("Codex quota query timed out"))
        }
    })?;
    parse(
        host,
        &limits,
        &account,
        &home.to_string_lossy(),
        &client_home_key(host, home, &host.home().join(".codex")),
        true,
    )
    .map(|mut reading| {
        reading.unreviewed_hooks = unreviewed_hooks;
        reading
    })
    .map_err(Unread::from)
}

/// Why a Codex home has no ChatGPT plan limits, as account/read tells it: an
/// API key, Amazon Bedrock, a model provider that needs no OpenAI sign-in, or
/// no sign-in at all. None when it does not say.
fn no_plan_notice(account: &Value, requires_openai_auth: Option<bool>) -> Option<String> {
    match account["type"].as_str() {
        Some("apiKey") => Some(tr!(
            "Codex is signed in with an API key, which has no ChatGPT plan limits"
        )),
        Some("amazonBedrock") => Some(tr!(
            "Codex runs on Amazon Bedrock, which has no ChatGPT plan limits"
        )),
        Some(_) => None,
        None => match requires_openai_auth {
            Some(false) => Some(tr!(
                "Codex uses a custom model provider, which has no ChatGPT plan limits"
            )),
            _ => None,
        },
    }
}

#[cfg(test)]
#[path = "account_tests.rs"]
mod tests;
