//! One end of one client on this computer, as the install record lists it:
//! found or not, where, where that path came from and, where it was asked,
//! its version. The search is platform's (`installs`), which fills these in;
//! a provider reads them here to say what is installed of it.
//!
//! A line names its client by the client's id in Settings (`Client::id`)
//! and its end by `Kind`, the one enum for "desktop app, IDE or command
//! line".
use super::{Client, Kind, Provider};
use serde::Serialize;
use std::path::PathBuf;

/// Where a found path came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    /// The path the person wrote in Settings.
    Manual,
    /// A folder on `PATH`.
    Path,
    /// A folder installers are known to use.
    Folder,
    /// The copy a desktop app carries, or the app itself.
    App,
    /// The copy an editor's extension carries.
    Extension,
}

/// What a check found, as a reminder. The first six are about a path set in
/// Settings: `NotFullPath`, `Missing` and `Folder` leave nothing to run, and
/// with the rest the path is still run. `OldVersion` and `SignedOut` are
/// about the program found, however it was found.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Problem {
    /// Not a path from the disk's root.
    NotFullPath,
    /// Nothing is there.
    Missing,
    /// A folder.
    Folder,
    /// A file this host can't run as a program.
    NotProgram,
    /// Another program under the name: the Antigravity IDE's launcher.
    OtherProgram,
    /// It did not answer `--version` with a version, so it may not be the
    /// program.
    NoVersion,
    /// Its version is older than what uses it needs (platform
    /// `installs::need_version`).
    OldVersion,
    /// The client's own account reading says it is not signed in (platform
    /// `installs::set_signed_out`).
    SignedOut,
}

impl Problem {
    /// Whether nothing at the path can be run at all.
    pub fn nothing_to_run(self) -> bool {
        matches!(self, Self::NotFullPath | Self::Missing | Self::Folder)
    }
}

/// One end of one client on this computer.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Install {
    pub client: String,
    pub surface: Kind,
    pub found: bool,
    /// The program or the application.
    pub path: Option<PathBuf>,
    pub source: Option<Source>,
    /// Only when it is cheap to read; never a reason to say "not found".
    pub version: Option<String>,
    /// Every place looked at, in order: what "not found" stands on.
    pub looked: Vec<PathBuf>,
    /// What to remind the person of about this end ([`Problem`]), in
    /// English, and which reminder it is, for a window to say in its own
    /// language. A path set in Settings stays the one used.
    pub problem: Option<String>,
    pub problem_kind: Option<Problem>,
    /// With `OldVersion`: the oldest version that works.
    pub needs: Option<String>,
    /// The path set in Settings for this end.
    pub written: Option<PathBuf>,
    /// With a path set: what the lookup finds without it, and where that
    /// came from. Never used in the set path's place; the person decides.
    pub elsewhere: Option<PathBuf>,
    pub elsewhere_source: Option<Source>,
}

impl Install {
    /// A line that says only that `client`'s end is here: for a test, and
    /// for a client known by its sessions alone.
    pub fn here(client: &str, surface: Kind) -> Self {
        Self {
            client: client.into(),
            surface,
            found: true,
            path: None,
            source: None,
            version: None,
            looked: Vec::new(),
            problem: None,
            problem_kind: None,
            needs: None,
            written: None,
            elsewhere: None,
            elsewhere_source: None,
        }
    }
}

/// The record's line for `client`: its command line's for a command line,
/// its application's otherwise (an app the record calls a desktop app may be
/// the provider's IDE, and the provider knows which).
pub fn line<'a>(record: &'a [Install], client: &Client) -> Option<&'a Install> {
    record.iter().find(|install| {
        install.client == client.id && (install.surface == Kind::Cli) == (client.kind == Kind::Cli)
    })
}

/// Whether `provider`'s client of `kind` is found in `record`.
pub fn installed(record: &[Install], provider: &Provider, kind: Kind) -> bool {
    version_line(record, provider, kind).is_some()
}

fn version_line<'a>(record: &'a [Install], provider: &Provider, kind: Kind) -> Option<&'a Install> {
    let client = provider.client(kind)?;
    line(record, client).filter(|install| install.found)
}

/// The version found of `provider`'s client of `kind`.
pub fn version<'a>(record: &'a [Install], provider: &Provider, kind: Kind) -> Option<&'a str> {
    version_line(record, provider, kind)?.version.as_deref()
}

/// Whether version `has` is at least `needs`, number by number; a part that
/// is no number counts as zero.
pub fn at_least(has: &str, needs: &str) -> bool {
    compare(has, needs) != std::cmp::Ordering::Less
}

fn compare(a: &str, b: &str) -> std::cmp::Ordering {
    let parts = |version: &str| -> Vec<u64> {
        version
            .split(['.', '-', '+'])
            .map(|part| part.parse().unwrap_or(0))
            .collect()
    };
    let (a, b) = (parts(a), parts(b));
    let width = a.len().max(b.len());
    let at = |parts: &[u64], index| parts.get(index).copied().unwrap_or(0);
    (0..width)
        .map(|index| at(&a, index).cmp(&at(&b, index)))
        .find(|order| order.is_ne())
        .unwrap_or(std::cmp::Ordering::Equal)
}
