//! A provider's one quota: the places it is read from, in order, and the
//! windows a reading holds. Reading a quota goes by the account, not by a
//! channel, so it is no `Can`.
//!
//! The readers themselves stay where they are (`account::Provider::read`,
//! each provider's `account.rs`): this says, for each, which sources it tries
//! and what kind each is. A window is typed here; the readers still write
//! theirs as JSON rows, which `Window::of_row` reads.
use super::Kind;
use crate::account::QuotaReading;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A provider's quota.
pub struct Quota {
    /// The account readers that read it today (`account::Provider::id`).
    pub readers: &'static [&'static str],
    /// Where it is read from, first choice first.
    pub sources: &'static [Source],
}

/// One place a quota is read from.
pub struct Source {
    pub from: From,
    pub fetch: Fetch,
    /// The lowest `quotaReading` level that allows it.
    pub level: QuotaReading,
    /// What it is, in a few words.
    pub what: &'static str,
}

/// Whose a source is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum From {
    /// One of the provider's clients: its program is asked, or the sign-in
    /// its app keeps is read. A preference for one side leaves the other
    /// side's sources out.
    Client(Kind),
    /// Any of the provider's clients, whichever has it: what their sessions
    /// recorded, or a service each of them runs. No preference for a side
    /// leaves it out.
    Clients,
    /// A file of credentials that is no installed client's: one left by an
    /// earlier installation or an editor extension, or another program's
    /// configuration that names this provider.
    Credentials,
    /// What the person gave Agent HUD itself: a key, or a sign-in in Agent
    /// HUD's own window.
    Person,
}

/// Who asks the vendor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fetch {
    /// The client's own program asks, as it does for itself (`claude -p`,
    /// `codex app-server`, the language server): Agent HUD never holds the
    /// sign-in.
    ClientAsks,
    /// Agent HUD reads the sign-in or key and asks the vendor's service.
    WeAsk,
    /// Nobody asks: what the client already wrote down or reports by itself
    /// (its usage record, its status line).
    Record,
}

impl Source {
    pub const fn client(kind: Kind, fetch: Fetch, level: QuotaReading, what: &'static str) -> Self {
        Self {
            from: From::Client(kind),
            fetch,
            level,
            what,
        }
    }
    /// What any of its clients has (`From::Clients`).
    pub const fn clients(fetch: Fetch, level: QuotaReading, what: &'static str) -> Self {
        Self {
            from: From::Clients,
            fetch,
            level,
            what,
        }
    }
    /// A credentials file, which Agent HUD reads and asks with.
    pub const fn credentials(what: &'static str) -> Self {
        Self {
            from: From::Credentials,
            fetch: Fetch::WeAsk,
            level: QuotaReading::Full,
            what,
        }
    }
    pub const fn person(what: &'static str) -> Self {
        Self {
            from: From::Person,
            fetch: Fetch::WeAsk,
            level: QuotaReading::Full,
            what,
        }
    }
}

impl Quota {
    /// The sources `level` allows and `preference` admits, in order: a
    /// preference for one side leaves out the other side's clients, and
    /// nothing else.
    pub fn sources_for(
        &self,
        level: QuotaReading,
        preference: super::Preference,
    ) -> impl Iterator<Item = &Source> {
        self.sources.iter().filter(move |source| {
            level != QuotaReading::Off
                && level.allows(source.level)
                && match source.from {
                    From::Client(kind) => preference.admits(kind.side()),
                    From::Clients | From::Credentials | From::Person => true,
                }
        })
    }
}

/// How long a window is, as the HUD groups them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WindowKind {
    FiveHours,
    Week,
    Month,
    /// Any other length, one that is not known, and a value this build does
    /// not know.
    #[serde(other)]
    Other,
}

impl WindowKind {
    /// The kind of the window a reader's row describes; `Other` where it
    /// states no length.
    pub fn of_row(row: &Value) -> Self {
        row["windowDurationSeconds"]
            .as_f64()
            .filter(|seconds| *seconds > 0.0)
            .map_or(Self::Other, |seconds| {
                Self::of_seconds(seconds.round() as u64)
            })
    }
    /// The kind as rows name it (`windowKind`).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::FiveHours => "fiveHours",
            Self::Week => "week",
            Self::Month => "month",
            Self::Other => "other",
        }
    }
    pub fn of_seconds(seconds: u64) -> Self {
        const HOUR: u64 = 3600;
        const DAY: u64 = 24 * HOUR;
        match seconds {
            s if s == 5 * HOUR => Self::FiveHours,
            s if s == 7 * DAY => Self::Week,
            s if (28 * DAY..=31 * DAY).contains(&s) => Self::Month,
            _ => Self::Other,
        }
    }
}

/// One window of a quota. The HUD will show the windows the person ticks,
/// by `id`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Window {
    /// Its own id, which never changes for the same window of an account.
    pub id: String,
    pub kind: WindowKind,
    /// Its length; none where the vendor states none.
    pub seconds: Option<u64>,
    pub name: String,
    /// 0 to 100; none where the vendor gives no share.
    pub used_percent: Option<f64>,
    /// When it starts over, as RFC 3339.
    pub reset_at: Option<String>,
}

impl Window {
    /// The window a reader's row describes (`Reading::quotas`): every reader
    /// writes `id`, `name`, `usedPercent` and `resetAt`, and those that know
    /// the length write `windowDurationSeconds`.
    pub fn of_row(row: &Value) -> Option<Self> {
        let seconds = row["windowDurationSeconds"]
            .as_f64()
            .filter(|seconds| *seconds > 0.0)
            .map(|seconds| seconds.round() as u64);
        Some(Self {
            id: row["id"].as_str()?.to_owned(),
            kind: seconds.map_or(WindowKind::Other, WindowKind::of_seconds),
            seconds,
            name: row["name"].as_str().unwrap_or_default().to_owned(),
            used_percent: row["usedPercent"].as_f64(),
            reset_at: row["resetAt"].as_str().map(str::to_owned),
        })
    }
}
