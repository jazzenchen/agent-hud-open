//! Claude's quota, one way at a time (`account::ways`): Claude Code's own
//! engine, and the Claude desktop app's sign-in.
use super::account::{folders, read_folders};
use super::desktop_usage::from_desktop;
use crate::account::ways::{Kind, Way};
use crate::account::{read_by, Host, QuotaReading, Reading, Unread};
use crate::brand::Kind as Engine;
use crate::l10n::tr;
use crate::split::CLAUDE_DESKTOP;

/// Claude Code's engine in every folder, with its own record of its last
/// answer where that is fresh or the engine fails. Never the desktop app's
/// sign-in: a signed-out Claude Code stays signed out.
pub(super) static CLI: Way = Way {
    id: "cli",
    kind: Kind::ClientAsks,
    client: Some("claude"),
    level: QuotaReading::Official,
    name: || tr!("Claude Code (claude -p)"),
    read: cli,
    pool: None,
    engines: &[Engine::Cli],
};
/// The sign-in the Claude desktop app keeps, asked at its own pace
/// (`desktop_pace`).
pub(super) static DESKTOP: Way = Way {
    id: "desktop",
    kind: Kind::DesktopSignIn,
    client: Some(CLAUDE_DESKTOP),
    level: QuotaReading::Full,
    name: || tr!("The Claude desktop app's sign-in"),
    read: desktop,
    pool: None,
    engines: &[Engine::Desktop],
};

fn cli(host: &dyn Host) -> Result<Reading, Unread> {
    let (result, _) = read_folders(host, &folders(host), false);
    result.map(|mut reading| {
        read_by(&mut reading, super::AGENT.id);
        reading
    })
}

fn desktop(host: &dyn Host) -> Result<Reading, Unread> {
    from_desktop(host, &folders(host)[0]).unwrap_or_else(|| {
        Err(Unread::Failed(tr!(
            "The Claude desktop app has no sign-in to read on this computer."
        )))
    })
}
