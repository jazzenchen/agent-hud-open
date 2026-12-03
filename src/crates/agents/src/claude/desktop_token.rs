//! Claude's plan limits with the Claude desktop app's own sign-in token.
//!
//! The desktop app keeps its sign-ins in its `config.json`, under
//! `oauth:tokenCacheV2`: Electron safe storage (the same key as its cookies)
//! over a JSON object of
//! `acct:<account>|<client>:<organization>:https://api.anthropic.com:<scopes>`
//! to `{token, expiresAt, profileReadAt, subscriptionType, rateLimitTier, …}`
//! (read in desktop 2026-11). One organization may have several, an older
//! one still naming the plan it was issued under. A token whose scopes hold `user:profile` reads
//! api.anthropic.com's usage, as a signed-in Claude Code does. The desktop
//! app's claude.ai cookie read the same until 2026-11-22; claude.ai met it
//! with a browser check for hours at a time, so it is no longer used.
//!
//! The token is only read and sent as it is. It is never refreshed: that
//! would replace the desktop app's own sign-in. An expired one is left for
//! the desktop app to renew, and one the service refuses is not sent again.
use super::account::{profile, Folder};
use super::desktop_pace::Last;
use super::desktop_usage::{user_in, DESKTOP};
use super::quota_windows::{plan_reading, profile_plan, windows};
use crate::account::{
    read_by, read_json_bounded, Answer, Host, HttpFailure, HttpRequest, Reading, Unread,
};
use crate::l10n::tr;
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::time::Duration;

const API: &str = "https://api.anthropic.com/api/oauth";
const CACHE: &str = "oauth:tokenCacheV2";
const SERVICE: &str = ":https://api.anthropic.com:";
const MIN_VALIDITY_MS: i64 = 60_000;

/// One of the desktop app's sign-ins that may read the usage.
struct SignIn {
    /// Names this token without holding it: its cache key and expiry.
    id: String,
    token: String,
    account: String,
    organization: String,
    expires: i64,
    /// When the desktop app last read this sign-in's plan; 0 when it never did.
    profiled: i64,
    plan: Value,
}

/// The selected desktop account and its usable tokens, from one read of
/// config.json and one opening of safe storage.
pub(super) struct DesktopSignIn {
    pub(super) user: Option<String>,
    tokens: Vec<SignIn>,
}

fn unreadable() -> Unread {
    Unread::transient(tr!(
        "Couldn't read the Claude desktop app's sign-in right now"
    ))
}

/// Missing sign-in leaves the CLI's reason in place. A sign-in that cannot
/// be used reports its own reason, before a kept desktop reading can hide it.
pub(super) fn desktop_sign_in(host: &dyn Host) -> Result<Option<DesktopSignIn>, Unread> {
    let config = match read_json_bounded(
        host,
        &host.app_data(DESKTOP).join("config.json"),
        16 * 1024 * 1024,
    ) {
        Answer::Found(config) if config.is_object() => config,
        Answer::Missing => return Ok(None),
        _ => return Err(unreadable()),
    };
    let user = user_in(&config);
    let Some(sealed) = config[CACHE]
        .as_str()
        .filter(|sealed| !sealed.trim().is_empty())
    else {
        return Ok(None);
    };
    let sealed = STANDARD.decode(sealed).map_err(|_| unreadable())?;
    let opened = match host.unseal_safe_storage(DESKTOP, &sealed) {
        Answer::Found(opened) => opened,
        Answer::Failed => return Err(unreadable()),
        Answer::Missing | Answer::Denied | Answer::Unsupported => return Ok(None),
    };
    let entries: serde_json::Map<String, Value> =
        serde_json::from_str(&opened).map_err(|_| unreadable())?;

    let mut tokens: Vec<SignIn> = entries.iter()
        .filter_map(|(key, entry)| {
            let (who, scopes) = key.strip_prefix("acct:")?.split_once(SERVICE)?;
            let (account, rest) = who.split_once('|')?;
            if user.is_some_and(|user| account != user) {
                return None;
            }
            let organization = rest.split(':').nth(1)?;
            let expires = entry["expiresAt"].as_f64()? as i64;
            let token = entry["token"].as_str().filter(|token| !token.is_empty())?;
            scopes.split(' ').any(|scope| scope == "user:profile")
                .then(|| SignIn {
                    id: format!("{key}@{expires}"),
                    token: token.into(),
                    account: account.into(),
                    organization: organization.into(),
                    expires,
                    profiled: entry["profileReadAt"].as_f64().unwrap_or(0.0) as i64,
                    plan: json!({
                        "organizationType": entry["subscriptionType"].as_str().map(|plan| format!("claude_{plan}")),
                        "organizationRateLimitTier": entry["rateLimitTier"],
                    }),
                })
        })
        .collect();
    if tokens.is_empty() {
        // A remembered account or a token without the quota scope does not
        // offer a desktop quota reading.
        return Ok(None);
    }
    let cutoff = chrono::Utc::now().timestamp_millis() + MIN_VALIDITY_MS;
    tokens.retain(|sign_in| sign_in.expires > cutoff);
    if tokens.is_empty() {
        return Err(Unread::Failed(tr!(
            "The Claude desktop app's sign-in token has expired or will expire soon. Open the Claude desktop app to renew it."
        )));
    }
    Ok(Some(DesktopSignIn {
        user: user.map(str::to_owned),
        tokens,
    }))
}

/// The plan limits of the account the desktop app last signed in to: in
/// Claude Code's organization when that is the same account, with the
/// sign-in whose plan the desktop app read last, then the one that lasts
/// longest. None when the desktop app keeps no token that may read them, or
/// the service refused the one it keeps.
pub(super) fn from_token(
    host: &dyn Host,
    folder: &Folder,
    desktop: &DesktopSignIn,
    last: &mut Last,
) -> Option<Result<Reading, Unread>> {
    let user = desktop.user.as_deref();
    let cli = profile(host, folder);
    let preferred = (cli["accountUuid"].as_str() == user && user.is_some())
        .then(|| cli["organizationUuid"].as_str())
        .flatten();
    let sign_in = desktop
        .tokens
        .iter()
        .filter(|sign_in| last.refused.as_deref() != Some(sign_in.id.as_str()))
        .max_by_key(|sign_in| {
            (
                preferred == Some(sign_in.organization.as_str()),
                sign_in.profiled,
                sign_in.expires,
            )
        })?;
    let bearer = format!("Bearer {}", sign_in.token);
    let get = |url: &str| {
        host.http_json(&HttpRequest {
            url,
            secrets: &[("Authorization", bearer.as_str())],
            headers: &[
                ("Accept", "application/json"),
                ("anthropic-beta", "oauth-2025-04-20"),
            ],
            body: None,
            timeout: Duration::from_secs(15),
        })
    };
    let limits = match get(&format!("{API}/usage")) {
        Ok(limits) => limits,
        // Ended, or without the scope after all.
        Err(HttpFailure::Status(401 | 403)) => {
            last.refused = Some(sign_in.id.clone());
            return None;
        }
        Err(failure) => return Some(Err(failure.unread())),
    };
    let Some(windows) = windows(&limits) else {
        return Some(Err(tr!(
            "The Claude desktop app's sign-in returned unrecognised usage data"
        )
        .into()));
    };
    let who = if cli["accountUuid"] == sign_in.account.as_str()
        && cli["organizationUuid"] == sign_in.organization.as_str()
    {
        // The account Claude Code last signed in to: its name and plan.
        cli
    } else {
        // The token names no one; its account is asked for its name once.
        if last.label.is_none() {
            last.label = get(&format!("{API}/profile"))
                .ok()
                .and_then(|profile| profile["account"]["email"].as_str().map(str::to_owned));
        }
        let mut who = sign_in.plan.clone();
        who["accountUuid"] = json!(sign_in.account);
        who["organizationUuid"] = json!(sign_in.organization);
        who["emailAddress"] = json!(last.label);
        who
    };
    let plan = profile_plan(&who);
    let mut reading = plan_reading(host, windows, &who, plan, &folder.path);
    read_by(&mut reading, crate::split::CLAUDE_DESKTOP);
    Some(Ok(reading))
}
