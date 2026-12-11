//! Doubao quota reader: personal subscription and activity gift quotas, using a
//! session from Agent HUD's own web sign-in window (`WebSignIn`). Never reads
//! credentials or cookies stored by another application.
//! `POST /alice/commerce/sale/subscription/quota/summary/`
//! `POST /alice/commerce/sale/subscription/activity_reward_quota/`
//! (`https://www.doubao.com`).
use crate::account::{Host, Provider, Reading, Unread, WebSession, WebSignIn, WebSite};
use crate::l10n::tr;
use serde_json::{json, Value};

mod client;
mod fields;
mod quota;
mod share;
#[cfg(test)]
mod tests;
mod usage;
mod window;

const SUMMARY: &str = "/alice/commerce/sale/subscription/quota/summary/";
const REWARD: &str = "/alice/commerce/sale/subscription/activity_reward_quota/";
const TIMELINE: &str = "/alice/commerce/usage/timeline/";

pub(super) const SITE: WebSite = WebSite {
    host: "www.doubao.com",
    name: "豆包",
    sign_in: "https://www.doubao.com/chat/",
};

pub static WEB: WebSignIn = WebSignIn { sites: &[SITE] };

pub static PROVIDER: Provider = Provider {
    work_sources: &["doubao"],
    web: Some(&WEB),
    ..Provider::new("doubao", read)
};

pub fn read(host: &dyn Host) -> Result<Reading, Unread> {
    let Some(session) = host.web_session("doubao", SITE.host) else {
        return Ok(Reading::empty("doubao"));
    };
    if !client::has_login_cookie(&session.cookie) {
        return Ok(Reading::empty("doubao"));
    }
    match read_with_profile(host, &session, client::ClientProfile::Web) {
        Ok(reading) => Ok(reading),
        Err(first) => {
            if let Ok(reading) = read_with_profile(host, &session, client::ClientProfile::Desktop) {
                return Ok(reading);
            }
            Err(first)
        }
    }
}

fn read_with_profile(
    host: &dyn Host,
    session: &WebSession,
    profile: client::ClientProfile,
) -> Result<Reading, Unread> {
    let summary = client::post(
        host,
        session,
        SUMMARY,
        Some(&json!({"product_line": "membership"})),
        profile,
    )?;
    let reward = client::post(host, session, REWARD, Some(&json!({})), profile)?;
    let summary_refusal = client::refusal(&summary);
    let reward_refusal = client::refusal(&reward);
    if summary_refusal.is_some() && reward_refusal.is_some() {
        return Err(summary_refusal.unwrap_or_else(|| {
            reward_refusal
                .unwrap_or_else(|| Unread::Failed(tr!("Doubao's quota has an unsupported format")))
        }));
    }
    let blank = Value::Null;
    let summary_body = if summary_refusal.is_none() {
        &summary
    } else {
        &blank
    };
    let reward_body = if reward_refusal.is_none() {
        &reward
    } else {
        &blank
    };
    match quota::parse(summary_body, reward_body) {
        Err(unread) => {
            if let Some(reason) = summary_refusal.or(reward_refusal) {
                return Err(reason);
            }
            Err(unread)
        }
        Ok(mut reading) => {
            usage::attach_usage(&mut reading, host, session, profile);
            Ok(reading)
        }
    }
}
