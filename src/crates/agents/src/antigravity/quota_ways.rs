//! Antigravity's quota, one way at a time (`account::ways`): what its
//! command line's status line reports, what its running language servers
//! answer, and the command line's own `/usage`. Each keeps to the routes the
//! person turned on, as the reading in its own order does.
use super::account::{ask_servers, usage};
use super::merge::merge;
use super::{ACCOUNT_SERVICE, AGENT};
use crate::access::{Access, Use};
use crate::account::ways::{Kind, Way};
use crate::account::{read_by, Host, QuotaReading, Reading, Unread};
use crate::brand::Kind as Engine;
use crate::l10n::tr;
use crate::split::ANTIGRAVITY_CLI;

/// The reports `agy` sends from its status line while it is used.
pub(super) static STATUS_LINE: Way = Way {
    id: "statusLine",
    kind: Kind::ClientRecord,
    client: Some(ANTIGRAVITY_CLI),
    level: QuotaReading::Full,
    name: || tr!("What the Antigravity CLI's status line reports"),
    read: status_line,
    pool: None,
    engines: &[Engine::Cli],
};
/// The language server each running app, IDE or command line keeps.
pub(super) static LANGUAGE_SERVER: Way = Way {
    id: "languageServer",
    kind: Kind::ClientAsks,
    client: None,
    level: QuotaReading::Full,
    name: || tr!("Antigravity's running language servers"),
    read: language_server,
    pool: None,
    // What the apps already have; Agent HUD cannot tell whose it asks.
    engines: &[Engine::Desktop, Engine::Ide],
};
/// `agy /usage`, run only when the person refreshes (`usage`).
pub(super) static USAGE: Way = Way {
    id: "usage",
    kind: Kind::ClientAsks,
    client: Some(ANTIGRAVITY_CLI),
    level: QuotaReading::Full,
    name: || tr!("The Antigravity CLI's /usage"),
    read: usage_command,
    pool: None,
    engines: &[Engine::Cli],
};

/// Why a way whose route is off reads nothing.
fn route_off() -> Unread {
    Unread::Failed(tr!(
        "This source needs Antigravity's language server turned on in Settings → Messages → Antigravity."
    ))
}

fn status_line(host: &dyn Host) -> Result<Reading, Unread> {
    let mut reading = Reading::empty("antigravity");
    for report in host.account_reports("antigravity") {
        if let Some(mut next) = super::statusline::parse(&report) {
            read_by(&mut next, ANTIGRAVITY_CLI);
            merge(&mut reading, next);
        }
    }
    if reading.account.is_none() {
        return Err(Unread::Failed(tr!(
            "The Antigravity CLI's status line has reported no quota yet: use agy in a terminal, or press refresh to run its /usage."
        )));
    }
    Ok(reading)
}

fn language_server(host: &dyn Host) -> Result<Reading, Unread> {
    if Access::BUILT_IN
        .closed_for_all(AGENT.id, Use::LocalService)
        .is_some()
    {
        return Err(route_off());
    }
    if !ACCOUNT_SERVICE.runs_on(host.os()) {
        return Err(Unread::Failed(format!(
            "{} ({})",
            tr!("Antigravity local-service discovery is not implemented here"),
            host.os().name()
        )));
    }
    let body = ask_servers(host)?;
    let mut reading = Reading::empty("antigravity");
    for account in body["accounts"].as_array().into_iter().flatten() {
        let Some(scope) = account["source"].as_str().filter(|scope| !scope.is_empty()) else {
            continue;
        };
        if let Ok(mut next) = super::quotas::parse(scope, &account["status"], &account["summary"]) {
            read_by(&mut next, account["client"].as_str().unwrap_or(AGENT.id));
            merge(&mut reading, next);
        }
    }
    if reading.account.is_none() {
        // One still starting passes by itself.
        return Err(Unread::transient(tr!(
            "No authenticated already-running Antigravity service is available"
        )));
    }
    Ok(reading)
}

fn usage_command(host: &dyn Host) -> Result<Reading, Unread> {
    if Access::BUILT_IN
        .closed_for_all(AGENT.id, Use::QuotaCommand)
        .is_some()
    {
        return Err(route_off());
    }
    let Some(executable) = super::cli::find(host) else {
        return Err(Unread::Failed(tr!(
            "Antigravity's quota comes from its CLI, which wasn't found on this computer."
        )));
    };
    usage(host, &executable).unwrap_or_else(|| {
        Err(Unread::Failed(tr!(
            "To read Antigravity's quota on its own, turn on its language server in Settings → Messages → Antigravity. To read it once now, press refresh: it runs agy /usage."
        )))
    })
}
