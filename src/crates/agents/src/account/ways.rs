//! The ways a provider's quota is read, each callable by itself, and the
//! person's choice among them (`quotaSource`): automatic, which is the
//! provider's own order (`Provider::read`), or one way and no other.
//!
//! The person chooses by engine, as for messages (`brand::Choice`): smart
//! (the provider's own order), or the desktop app, the IDE or the command
//! line alone, which reads through that engine's ways only (`Way::engines`).
//! A way's own id, which earlier builds saved, still names that way alone.
//!
//! Unselected ways remain `notAsked` even when every selected way fails.
//!
//! Every account and window says which way read it (`readFrom`). An account
//! two ways read is one account: it keeps the way whose reading is shown and
//! names the others (`alsoReadFrom`).
use super::{Host, Provider, QuotaReading, Read, Reading, Unread};
use crate::l10n::tr;
use serde_json::{json, Value};

/// The setting key: an object from a provider's id to `auto` or a way's id.
pub const SETTING: &str = "quotaSource";
/// What the setting names for the provider's own order.
pub const AUTO: &str = "auto";
/// Observation age limits for an explicitly selected local quota record.
pub const LOCAL_RECORD_FRESH_MS: i64 = 15 * 60_000;
pub const LOCAL_RECORD_RETENTION_MS: i64 = 30 * 86_400_000;

/// What a way is, as the person is told it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The sign-in a desktop app keeps, which Agent HUD reads and asks with.
    DesktopSignIn,
    /// The client's own program asks, as it does for itself.
    ClientAsks,
    /// What the client already wrote down or reports by itself.
    ClientRecord,
    /// A file of credentials Agent HUD reads and asks with: a command
    /// line's own, or another program's that names this provider.
    CredentialsFile,
    /// A key the person saved in Agent HUD.
    SavedKey,
    /// A sign-in the person made on the vendor's site in Agent HUD's window.
    WebSignIn,
    /// Another company's API or a relay the client is set up to call.
    ThirdPartyApi,
}
impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::DesktopSignIn => "desktopSignIn",
            Self::ClientAsks => "clientAsks",
            Self::ClientRecord => "clientRecord",
            Self::CredentialsFile => "credentialsFile",
            Self::SavedKey => "savedKey",
            Self::WebSignIn => "webSignIn",
            Self::ThirdPartyApi => "thirdPartyApi",
        }
    }
}

/// One way a provider's quota is read.
pub struct Way {
    /// Its id among the provider's ways, which the setting names.
    pub id: &'static str,
    pub kind: Kind,
    /// The client whose it is, by its id in Settings.
    pub client: Option<&'static str>,
    /// The lowest `quotaReading` level that allows it.
    pub level: QuotaReading,
    /// What it is called, in the language of the moment.
    pub name: fn() -> String,
    /// Reads through this way and no other. A way with nothing to read
    /// fails with why.
    pub read: Read,
    /// Set where this way's accounts are a quota of their own though
    /// another way names the same account: its accounts and windows then
    /// keep apart under this name (`apart`). No provider is known to need
    /// it yet.
    pub pool: Option<&'static str>,
    /// The engines whose sign-in or record it reads, which a choice of
    /// engine reads it for; empty where it belongs to none (another
    /// program's sign-in), read only in the provider's own order.
    pub engines: &'static [crate::brand::Kind],
}

impl Provider {
    /// The way with this id.
    pub fn way(&self, id: &str) -> Option<&'static Way> {
        self.ways.iter().copied().find(|way| way.id == id)
    }
}

/// Whether `value` is a valid `quotaSource` setting.
pub fn valid(value: &Value) -> bool {
    value.as_object().is_some_and(|providers| {
        providers.len() <= 64
            && providers
                .iter()
                .all(|(provider, way)| named(provider) && way.as_str().is_some_and(named))
    })
}

/// Whether `text` can be a provider's or a way's id.
pub(super) fn named(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 64
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// The way `setting` names for `provider`; none for automatic, for a way
/// the provider does not have, and for anything else.
pub fn chosen(setting: &Value, provider: &Provider) -> Option<&'static Way> {
    provider.way(setting[provider.id].as_str()?)
}

/// What a row says of the way that read it.
pub fn origin(way: &Way) -> Value {
    json!({"id": way.id, "kind": way.kind.as_str(), "client": way.client, "name": (way.name)()})
}

/// Marks every account and window of `reading` that names no way yet as
/// read by `way`, and keeps them apart where the way is a pool of its own.
pub fn mark(reading: &mut Reading, way: &Way) {
    let origin = origin(way);
    let rows = reading
        .quotas
        .iter_mut()
        .chain(&mut reading.billing)
        .chain(&mut reading.account)
        .chain(&mut reading.additional_accounts);
    for row in rows {
        if row["readFrom"].is_null() {
            row["readFrom"] = origin.clone();
            if let Some(pool) = way.pool {
                apart(row, pool);
            }
        }
    }
}

/// A row of a pool of its own: its ids end in the pool's name, so the same
/// account read another way stays another row.
fn apart(row: &mut Value, pool: &str) {
    row["pool"] = json!(pool);
    for key in ["id", "accountId"] {
        if let Some(id) = row[key].as_str() {
            row[key] = json!(format!("{id}@{pool}"));
        }
    }
}

/// `result` of `way`, marked.
pub fn marked(way: &Way, result: Result<Reading, Unread>) -> Result<Reading, Unread> {
    result.map(|mut reading| {
        mark(&mut reading, way);
        reading
    })
}

/// The way `other`, the same account, was read by, named on `account`
/// beside its own (`alsoReadFrom`), once.
pub fn also_read_from(account: &mut Value, other: &Value) {
    let origins = std::iter::once(&other["readFrom"])
        .chain(other["alsoReadFrom"].as_array().into_iter().flatten())
        .filter(|origin| origin.is_object());
    let mut also = account["alsoReadFrom"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    for origin in origins {
        let known = account["readFrom"]["id"] == origin["id"]
            || also.iter().any(|one| one["id"] == origin["id"]);
        if !known {
            also.push(origin.clone());
        }
    }
    if !also.is_empty() {
        account["alsoReadFrom"] = Value::Array(also);
    }
}

/// What one way came to in a reading: `{id, state, failure, reason,
/// accounts, windows}`. `state` is `read`, `unread` (with why),
/// `notAllowed` (the `quotaReading` level leaves it out) or `notAsked`.
fn told(way: &Way, state: &str, unread: Option<&Unread>, reading: Option<&Reading>) -> Value {
    let accounts: Vec<&Value> = reading
        .into_iter()
        .flat_map(|reading| reading.account.iter().chain(&reading.additional_accounts))
        .map(|account| &account["label"])
        .filter(|label| label.is_string())
        .collect();
    json!({
        "id": way.id,
        "state": state,
        "failure": unread.map(Unread::kind),
        "reason": unread.map(Unread::reason),
        "accounts": accounts,
        "windows": reading.map_or(0, |reading| reading.quotas.len() + reading.billing.len()),
    })
}

/// Why a way the level leaves out read nothing.
fn not_allowed() -> Unread {
    Unread::Failed(tr!(
        "The quota reading level chosen for this agent in Settings does not allow this source."
    ))
}

/// One way's reading, where `level` allows it.
fn one(way: &Way, host: &dyn Host, level: QuotaReading) -> Result<Reading, Unread> {
    if !level.allows(way.level) {
        return Err(not_allowed());
    }
    marked(way, (way.read)(host))
}

/// A provider's reading as the person chose it: its own order, or the one
/// way chosen.
pub fn read(facts: &'static Provider, host: &dyn Host) -> Result<Reading, Unread> {
    read_from(facts, host, host.quota_source(facts.id).as_deref())
}

/// Use the same choice throughout an attempt, including when the worker
/// checks whether the choice changed while the read was in flight.
pub fn read_from(
    facts: &'static Provider,
    host: &dyn Host,
    source: Option<&str>,
) -> Result<Reading, Unread> {
    let level = host.quota_reading(facts.id);
    if level == QuotaReading::Off && !local_only(facts, source) {
        let mut reading = Reading::empty(facts.id);
        reading.notice = Some(super::quota_reading::off_notice());
        return Ok(reading);
    }
    let (group, kind): (Vec<&'static Way>, _) = match chosen_of(source, facts) {
        Chosen::Smart => {
            let mut reading = (facts.read)(host)?;
            tell_own_order(facts, level, &mut reading);
            return Ok(reading);
        }
        Chosen::Way(way) => (vec![way], None),
        Chosen::Engine(kind) => {
            let ways = facts.ways.iter().copied();
            (
                ways.filter(|way| way.engines.contains(&kind)).collect(),
                Some(kind),
            )
        }
    };
    let mut reading = read_chosen(facts, host, level, &group)?;
    if let Some(kind) = kind {
        reading.failure = reading
            .failure
            .map(|unread| naming_the_choice(kind, unread));
    }
    Ok(reading)
}

/// Whether `row` names `way` as one that read it.
fn names(row: &Value, way: &Way) -> bool {
    row["readFrom"]["id"] == way.id
        || row["alsoReadFrom"]
            .as_array()
            .is_some_and(|also| also.iter().any(|origin| origin["id"] == way.id))
}

/// What each way came to in a reading made in the provider's own order: a
/// way some row names read; the reader says why another did not
/// (`unread`), and one it says nothing of was not asked.
fn tell_own_order(facts: &Provider, level: QuotaReading, reading: &mut Reading) {
    let said = std::mem::take(&mut reading.tried);
    reading.tried = facts
        .ways
        .iter()
        .copied()
        .map(|way| {
            let recorded = said.iter().find(|row| row["id"] == way.id);
            // Retained rows describe a previous success, not this failed refresh.
            if let Some(row) = recorded.filter(|_| reading.failure.is_some()) {
                return row.clone();
            }
            let accounts: Vec<&Value> = reading
                .account
                .iter()
                .chain(&reading.additional_accounts)
                .filter(|account| names(account, way))
                .map(|account| &account["label"])
                .filter(|label| label.is_string())
                .collect();
            let windows = reading
                .quotas
                .iter()
                .chain(&reading.billing)
                .filter(|row| names(row, way))
                .count();
            if !accounts.is_empty() || windows > 0 {
                let mut row = told(way, "read", None, None);
                row["accounts"] = json!(accounts);
                row["windows"] = json!(windows);
                row
            } else if let Some(row) = recorded {
                row.clone()
            } else if !level.allows(way.level) {
                told(way, "notAllowed", None, None)
            } else {
                told(way, "notAsked", None, None)
            }
        })
        .collect();
}

/// Keep the result before another source can replace all of its rows.
pub(crate) fn record_read(reading: &mut Reading, way: &Way) {
    reading.tried.retain(|row| row["id"] != way.id);
    reading.tried.push(told(way, "read", None, Some(reading)));
}

/// Says in `reading` that `way` was asked in the provider's own order and
/// read nothing, and why.
pub fn unread(reading: &mut Reading, way: &Way, why: &Unread) {
    reading.tried.retain(|row| row["id"] != way.id);
    reading.tried.push(told(way, "unread", Some(why), None));
}

#[path = "ways_choice.rs"]
mod choice;
pub use choice::{chosen_of, engine_choices, kept, local_only, migrate, Chosen};
use choice::{naming_the_choice, read_chosen};

#[path = "ways_shown.rs"]
mod shown;
pub use shown::status;

#[cfg(test)]
#[path = "ways_tests.rs"]
mod tests;
