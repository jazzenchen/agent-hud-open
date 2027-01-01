//! Account readings: what a client's account reader returns, and the `Host`
//! it reads through. A reader never touches files, the network or a credential
//! store itself; the engine hands it a `Host` that does, the right way for
//! each operating system, and tests hand it a fake one.
pub use crate::sqlite::DatabaseFailure;
use serde_json::Value;

pub mod cipher;
mod host;
mod http;
mod ids;
pub mod pace;
mod places;
pub mod quota_reading;
pub mod together;
mod unread;
pub mod ways;
pub mod window_kind;

pub use host::{
    Answer, Engine, EngineStart, FileInfo, Host, Occasion, WebSession, WebSignIn, WebSite,
    WEB_USER_AGENT,
};
pub use http::{HttpFailure, HttpRequest, MAX_BODY};
pub use ids::{account_id, hash, jwt_claims, legacy_account, legacy_unresolved, status};
pub use pace::Pace;
pub use places::{
    client_home_key, endpoint, locate, read_bounded, read_json, read_json_bounded, resolve,
    variable,
};
pub use quota_reading::QuotaReading;
pub use unread::Unread;

/// One reading of a provider's account: its quota windows, balances, the
/// account itself and what the reader wants the user to know.
pub struct Reading {
    pub provider: &'static str,
    pub quotas: Vec<Value>,
    pub billing: Vec<Value>,
    pub account: Option<Value>,
    pub additional_accounts: Vec<Value>,
    pub notice: Option<String>,
    pub session_records: Vec<Value>,
    /// Which clients reach this provider's plans or APIs, and on which
    /// platform: `{client, provider, product, accountId, region}`.
    pub services: Vec<Value>,
    /// Set when the reading failed but brings what the agent itself last
    /// recorded (Claude Code's own usage record): the engine takes it for
    /// this failure in every way (how it is shown, retried and told), and
    /// shows the windows and accounts it brings where they are newer than
    /// the ones it has, each as old as it says (`observedAt`, `checkedAt`).
    pub failure: Option<Unread>,
    /// The events whose Agent HUD hook the agent skips until the user allows
    /// it in the agent itself, as the agent names them (Codex marks a hook
    /// whose command changed `modified`). Read fresh each time, never kept
    /// for a restart.
    pub unreviewed_hooks: Vec<String>,
    /// What each of the provider's ways came to in this reading
    /// (`ways::read`): `{id, state, failure, reason, accounts, windows}`.
    pub tried: Vec<Value>,
}
impl Reading {
    pub fn empty(provider: &'static str) -> Self {
        Self {
            provider,
            quotas: vec![],
            billing: vec![],
            account: None,
            additional_accounts: vec![],
            notice: None,
            session_records: vec![],
            services: vec![],
            failure: None,
            unreviewed_hooks: vec![],
            tried: vec![],
        }
    }
}

/// `notice` on a line of its own after the reading's notice.
pub fn append_notice(reading: &mut Reading, notice: String) {
    match &mut reading.notice {
        Some(current) => {
            current.push('\n');
            current.push_str(&notice);
        }
        None => reading.notice = Some(notice),
    }
}

/// Whether a reading names no account and no window: all it says is why
/// there are none, such as a login with no plan limits (an API key, a relay).
pub fn names_none(reading: &Reading) -> bool {
    reading.account.is_none() && reading.additional_accounts.is_empty() && reading.quotas.is_empty()
}

/// Another home's reading of the same provider added to `reading`: its
/// windows and accounts that `reading` does not have yet, by id, and its
/// notice; an account both have gains the other's readers and the way the
/// other was read by (`ways::also_read_from`).
pub fn merge(reading: &mut Reading, other: Reading) {
    for quota in other.quotas {
        if !reading.quotas.iter().any(|row| row["id"] == quota["id"]) {
            reading.quotas.push(quota);
        }
    }
    for account in other.account.into_iter().chain(other.additional_accounts) {
        if let Some(known) = reading
            .account
            .iter_mut()
            .chain(&mut reading.additional_accounts)
            .find(|row| row["id"] == account["id"])
        {
            add_readers(known, &account);
            ways::also_read_from(known, &account);
            continue;
        }
        if reading.account.is_none() {
            reading.account = Some(account);
        } else {
            reading.additional_accounts.push(account);
        }
    }
    if let Some(notice) = other.notice {
        append_notice(reading, notice);
    }
    for event in other.unreviewed_hooks {
        if !reading.unreviewed_hooks.contains(&event) {
            reading.unreviewed_hooks.push(event);
        }
    }
    for row in other.tried {
        if !reading.tried.iter().any(|known| known["id"] == row["id"]) {
            reading.tried.push(row);
        }
    }
}

/// Names `client` as the reader of each of the reading's accounts that names
/// none yet (`readBy`): the client whose sign-in read it.
pub fn read_by(reading: &mut Reading, client: &str) {
    for account in reading
        .account
        .iter_mut()
        .chain(&mut reading.additional_accounts)
    {
        if account["readBy"].is_null() {
            account["readBy"] = serde_json::json!([client]);
        }
    }
}

/// The clients that read `other`, the same account, added to `account`'s: an
/// account read through more than one client shows once, marked merged.
pub fn add_readers(account: &mut Value, other: &Value) {
    let Some(others) = other["readBy"].as_array() else {
        return;
    };
    let mut readers = account["readBy"].as_array().cloned().unwrap_or_default();
    for reader in others {
        if !readers.contains(reader) {
            readers.push(reader.clone());
        }
    }
    account["readBy"] = Value::Array(readers);
}

/// A provider's account reader.
pub type Read = fn(&dyn Host) -> Result<Reading, Unread>;

/// What the engine needs to know about one provider's account reading. Each
/// provider states it in its own folder; the engine treats every provider
/// alike from these facts (scheduling, the serial gate, retries, keeping the
/// last reading) and never decides by a provider's name.
pub struct Provider {
    /// The provider's id in readings and the snapshot.
    pub id: &'static str,
    pub read: Read,
    /// The session sources whose work spends this provider's windows; empty
    /// means the provider's own id.
    pub work_sources: &'static [&'static str],
    /// Whether a window a reading leaves out keeps its last reading (for at
    /// most 30 days, while the same account is signed in), because the
    /// provider reports only the windows in use. False when the provider
    /// reports its complete window list.
    pub keeps_unreported_windows: bool,
    /// Rows a connected client reports by itself rather than by being read,
    /// which go stale when the client stops reporting.
    pub reported: Option<Reported>,
    /// An anonymous fallback whose cached rows stand only in the absence
    /// of quota windows from the provider's other ways.
    pub fallback_way: Option<&'static ways::Way>,
    /// The vendor's public status page.
    pub status: Option<&'static StatusPage>,
    /// A desktop usage page that requires separate, per-installation consent.
    pub usage_page: Option<UsagePage>,
    /// A web balance with no stable user id must be read afresh. Never
    /// retain it across failed reads, sign-in changes, disabling or restart.
    pub live_web_only: bool,
    /// Where the user may sign in on the vendor's site, inside Agent HUD's own
    /// window, for a quota no client keeps (`WebSignIn`).
    pub web: Option<&'static WebSignIn>,
    /// The ways `read` reads, in its order, each callable by itself
    /// (`ways`); empty where the reader is not split into them.
    pub ways: &'static [&'static ways::Way],
}
impl Provider {
    pub const fn new(id: &'static str, read: Read) -> Self {
        Self {
            id,
            read,
            work_sources: &[],
            keeps_unreported_windows: false,
            reported: None,
            fallback_way: None,
            status: None,
            usage_page: None,
            live_web_only: false,
            web: None,
            ways: &[],
        }
    }
    /// The session sources whose work is this provider's.
    pub fn sources(&self) -> &[&'static str] {
        if self.work_sources.is_empty() {
            std::slice::from_ref(&self.id)
        } else {
            self.work_sources
        }
    }
}

/// Permission for an isolated desktop page. Signing in is not consent.
#[derive(Clone, Copy)]
pub struct UsagePage {
    pub os: crate::Os,
    pub consent_file: &'static str,
}
impl UsagePage {
    pub const GRANTED: &'static [u8] = b"1";

    pub fn enabled(self, host: &dyn Host, id: &str) -> bool {
        host.os() == self.os
            && host.quota_reading(id) == QuotaReading::Full
            && !host.cancelled()
            && host.read_own(self.consent_file, 1).found().as_deref() == Some(Self::GRANTED)
    }
}

/// Rows a client reports by itself: those whose `source` is `source` go
/// stale `stale_after_seconds` after they were observed.
#[derive(Debug, Clone, Copy)]
pub struct Reported {
    pub source: &'static str,
    pub stale_after_seconds: i64,
    /// What the provider says while every account it shows is such a row
    /// gone stale, and nothing else explains it: where a new one comes from.
    pub stale_notice: fn() -> String,
}

/// A vendor's public status page (Atlassian Statuspage `summary.json`) and
/// the components on it that a provider's users depend on, by their names
/// on the page.
pub struct StatusPage {
    pub url: &'static str,
    pub components: &'static [&'static str],
}

/// A host over fixed answers, for readers' tests on every runner.
#[cfg(test)]
pub(crate) mod fake;
