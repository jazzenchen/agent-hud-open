//! Codex's quota, one way at a time (`account::ways`): its command line's
//! app-server, what its sessions recorded, and Pi's ChatGPT sign-in.
use super::account::{attach_subscription_routes, homes, over_homes, read_home};
use super::pi_usage::read_pi;
use super::session_limits::readings;
use crate::account::ways::{Kind, Way};
use crate::account::{merge, names_none, read_by, Host, QuotaReading, Reading, Unread};
use crate::brand::Kind as Engine;
use crate::l10n::tr;

/// `codex app-server`, which reads the sign-in the command line keeps.
pub(super) static CLI: Way = Way {
    id: "cli",
    kind: Kind::ClientAsks,
    client: Some("codex"),
    level: QuotaReading::Official,
    name: || tr!("Codex CLI (codex app-server)"),
    read: cli,
    pool: None,
    engines: &[Engine::Cli],
};
/// The windows Codex's own sessions recorded: the desktop app's account,
/// which no engine Agent HUD starts is signed in to, and the command
/// line's.
pub(super) static SESSIONS: Way = Way {
    id: "sessions",
    kind: Kind::ClientRecord,
    client: None,
    level: QuotaReading::Official,
    name: || tr!("What Codex's sessions recorded"),
    read: sessions,
    pool: None,
    // Both engines write them.
    engines: &[Engine::Desktop, Engine::Cli],
};
/// Pi's ChatGPT sign-in, which spends the same plan.
pub(super) static PI: Way = Way {
    id: "pi",
    kind: Kind::CredentialsFile,
    client: Some("pi"),
    level: QuotaReading::Full,
    name: || tr!("Pi's ChatGPT sign-in"),
    read: pi,
    pool: None,
    // Another program's: read only in Codex's own order.
    engines: &[],
};

fn cli(host: &dyn Host) -> Result<Reading, Unread> {
    let Some(executable) = host.executable("codex") else {
        return Err(Unread::Failed(tr!(
            "The Codex command line (codex) was not found on this computer."
        )));
    };
    let mut reading = over_homes(host, |home| {
        read_home(host, &executable, home).map(|mut reading| {
            read_by(&mut reading, super::AGENT.id);
            reading
        })
    })?;
    attach_subscription_routes(host, &mut reading);
    Ok(reading)
}

fn sessions(host: &dyn Host) -> Result<Reading, Unread> {
    let mut reading = Reading::empty("codex");
    for home in homes(host) {
        for other in readings(host, &home) {
            merge(&mut reading, other);
        }
    }
    if names_none(&reading) {
        return Err(Unread::Failed(tr!(
            "No recent Codex session has recorded its limits."
        )));
    }
    attach_subscription_routes(host, &mut reading);
    Ok(reading)
}

fn pi(host: &dyn Host) -> Result<Reading, Unread> {
    // Pi's sign-in is Pi's: its own level has to let it be read too.
    if !host
        .quota_reading(crate::pi::AGENT.id)
        .allows(QuotaReading::Full)
    {
        return Err(Unread::Failed(tr!(
            "Quota reading is off for Pi in Settings, so its ChatGPT sign-in is not read."
        )));
    }
    let Some(mut reading) = read_pi(host)? else {
        return Err(Unread::Failed(tr!("Pi is not signed in to ChatGPT.")));
    };
    read_by(&mut reading, crate::pi::AGENT.id);
    Ok(reading)
}
