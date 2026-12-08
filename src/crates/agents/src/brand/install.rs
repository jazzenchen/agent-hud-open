//! One engine on this computer, as the install record lists it: found or
//! not, where, where that path came from and, where it was asked, its
//! version. The search is platform's (`installs`), which fills these in.
//!
//! A line names its engine by the engine's id in Settings (`Engine::id`)
//! and its form by `Kind`.
use super::{Engine, Kind};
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
    /// Other copies of the command line found, after the one used: shown,
    /// so the person sees the one they installed and may set it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<PathBuf>,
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
            also: Vec::new(),
        }
    }
}

/// The record's line for `engine`: its command line's for a command line,
/// its application's otherwise.
pub fn line<'a>(record: &'a [Install], engine: &Engine) -> Option<&'a Install> {
    record.iter().find(|install| {
        install.client == engine.id && (install.surface == Kind::Cli) == (engine.kind == Kind::Cli)
    })
}

/// Whether version `has` is at least `needs`: not older than it.
pub fn at_least(has: &str, needs: &str) -> bool {
    !older(has, needs)
}

/// The numbers of a version, to compare versions by: `1.5.22` is
/// `[1, 5, 22]`, and what follows a `-` or `+` (a pre-release, a build) is
/// left out.
pub fn version_numbers(version: &str) -> Vec<u64> {
    let version = version.trim().trim_start_matches('v');
    let end = version.find(['-', '+']).unwrap_or(version.len());
    version[..end]
        .split('.')
        .map_while(|part| part.parse().ok())
        .collect()
}

/// Whether `version` is older than `oldest`. False when either does not
/// read as numbers: what can't be compared is not called old.
pub fn older(version: &str, oldest: &str) -> bool {
    let (version, oldest) = (version_numbers(version), version_numbers(oldest));
    !version.is_empty() && !oldest.is_empty() && version < oldest
}
