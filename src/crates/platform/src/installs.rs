//! The one answer to "is this client installed, and where": an install
//! record for each end of each client (its desktop app, its IDE, its command
//! line), with the path found, where that path came from, and, when nothing
//! was found, every place that was looked at.
//!
//! Everything that asks reads it here: Settings' "Detected" (`discovery`),
//! the program a start, a quota read or a route runs (`os::find_engines`),
//! and the host's Claude Code plugin and HUD tools setup
//! (`client_program`). Each host's own list of places stays in `os`
//! (`engine_places`, `executable_dirs`, `application_installed`); this
//! module adds the path the person wrote in Settings, the copies editors'
//! extensions carry, and the `PATH` the person's shell has now.
//!
//! A path the person set in Settings is theirs to decide: it is the one used,
//! whatever a check of it says, and nothing found elsewhere takes its place
//! until they clear it. What a check finds is a reminder on the record
//! (`problem`), beside what the lookup would have found without the path
//! (`elsewhere`).
//!
//! On Windows only, passive inventory reads can reuse a recent scan of
//! stable folders. Launching a command or querying its version always looks
//! it up afresh. The shell's PATH is re-read by [`refresh`] and a version is
//! kept only while the file stays the same.
use crate::os::{self, program_cache, Environment};
use agent_hud_agents::{split, Discovery};
use std::path::{Path, PathBuf};

mod applications;
mod extensions;
mod programs;
mod reminders;
mod versions;

pub use applications::{
    application, application_given, client_application, set_application_paths, Application,
};
pub use programs::{programs, programs_given, set_program_paths};
pub use programs::{shell_environment, shell_path_reads};
pub use reminders::{need_version, set_signed_out};
pub use versions::{older, version, version_numbers};

use applications::{application_version, IDES};

// The record's own types are the agents crate's, where a provider reads
// them (`brand::install`): one structure for an installation, and one
// enum for "desktop app, IDE or command line".
pub use agent_hud_agents::brand::install::{Install, Problem, Source};
pub use agent_hud_agents::brand::Kind as Surface;

/// One copy of a command line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    pub path: PathBuf,
    pub source: Source,
}

/// What a lookup of one command line gave.
#[derive(Clone, Debug, Default)]
pub struct Programs {
    /// The copies that can be run, in the order they are taken.
    pub found: Vec<Program>,
    /// Files of that name that are the client's but cannot be run as they
    /// are: a PowerShell script on Windows.
    pub seen: Vec<PathBuf>,
    /// Another program's launcher under the name: the Antigravity IDE's
    /// `agy`, which opens the IDE.
    pub others: Vec<PathBuf>,
    pub looked: Vec<PathBuf>,
    pub problem: Option<(Problem, String)>,
    /// The path set in Settings.
    pub written: Option<PathBuf>,
    /// With a path set: the copies the lookup finds without it.
    pub elsewhere: Vec<Program>,
}

impl Programs {
    pub fn paths(&self) -> Vec<PathBuf> {
        self.found.iter().map(|found| found.path.clone()).collect()
    }
}

/// What the person adds to a lookup.
#[derive(Clone, Debug, Default)]
pub struct Given {
    /// The path written in Settings for this command line.
    pub manual: Option<PathBuf>,
    /// The folders on the shell's `PATH` now, after the app's own.
    pub path: Vec<PathBuf>,
}
/// Reads what the shell sets again and forgets the versions read. It starts
/// the person's shell once (Windows reads the registry), so it is for
/// launch, "Check again" and a changed setting, never a timer.
pub fn refresh() {
    programs::read_shell();
    program_cache::forget();
    versions::forget();
}

/// The command lines a client's descriptor names.
pub(super) fn commands_of(client: &str) -> &'static [&'static str] {
    split::commands(client)
}

/// Every client with its descriptor: an agent's clients where it is split,
/// else the agent itself.
fn clients() -> Vec<(&'static str, &'static Discovery)> {
    let mut all = Vec::new();
    for agent in agent_hud_agents::ALL {
        let family = split::family(agent.id);
        if family.is_empty() {
            all.push((agent.id, agent.discovery));
        }
        all.extend(family.iter().map(|client| (client.id, client.discovery)));
    }
    all
}

/// The install record: every end of every client, found or not. Versions
/// are left out unless `versions`, which runs each found command line once
/// (`--version`, a few seconds at most) where its version is not kept yet.
pub fn record(home: &Path, env: &Environment, versions: bool) -> Vec<Install> {
    let mut record = Vec::new();
    let mut inventory = Inventory::new(home, env);
    for (client, discovery) in clients() {
        if !discovery.commands.is_empty() {
            record.push(inventory.command_line(client, discovery.commands, versions));
        }
        if !discovery.apps.is_empty() || !discovery.bundles.is_empty() {
            let app = client_application(home, env, client, discovery.apps, discovery.bundles);
            let ide = discovery
                .apps
                .first()
                .is_some_and(|name| IDES.contains(name));
            record.push(Install {
                client: client.into(),
                surface: if ide { Surface::Ide } else { Surface::Desktop },
                found: app.found,
                version: app.path.as_deref().and_then(application_version),
                source: app.found.then_some(match app.written {
                    Some(_) => Source::Manual,
                    None => Source::App,
                }),
                path: app.path,
                looked: app.looked,
                problem_kind: app.problem.as_ref().map(|(kind, _)| *kind),
                problem: app.problem.map(|(_, text)| text),
                needs: None,
                written: app.written,
                elsewhere_source: app.elsewhere.as_ref().map(|_| Source::App),
                also: Vec::new(),
                elsewhere: app.elsewhere,
            });
        }
    }
    record
}

/// One passive scan. Launch and version checks always resolve a fresh path.
pub(crate) struct Inventory<'a> {
    pub(crate) home: &'a Path,
    pub(crate) env: &'a Environment,
    checks: program_cache::Checks,
}

impl<'a> Inventory<'a> {
    pub(crate) fn new(home: &'a Path, env: &'a Environment) -> Self {
        Self {
            home,
            env,
            checks: Default::default(),
        }
    }

    pub(crate) fn programs(&mut self, name: &str) -> Programs {
        program_cache::get_or_lookup(&mut self.checks, self.home, self.env, name, || {
            programs(self.home, self.env, name)
        })
    }
}

/// The command-line end of a client: the first of its command lines found.
pub fn command_line(
    home: &Path,
    env: &Environment,
    client: &str,
    commands: &[&str],
    with_version: bool,
) -> Install {
    Inventory::new(home, env).command_line(client, commands, with_version)
}

impl Inventory<'_> {
    fn command_line(&mut self, client: &str, commands: &[&str], with_version: bool) -> Install {
        let mut install = Install {
            client: client.into(),
            surface: Surface::Cli,
            found: false,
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
        };
        for name in commands {
            let look = if with_version {
                programs(self.home, self.env, name)
            } else {
                self.programs(name)
            };
            install.looked.extend(look.looked);
            install.written = install.written.or(look.written);
            if let (None, Some((kind, text))) = (&install.problem, look.problem) {
                install.problem = Some(text);
                install.problem_kind = Some(kind);
            }
            if let (None, Some(other)) = (&install.elsewhere, look.elsewhere.into_iter().next()) {
                install.elsewhere = Some(other.path);
                install.elsewhere_source = Some(other.source);
            }
            let mut found = look.found.into_iter();
            if let Some(found_first) = found.next() {
                install.also = found.map(|other| other.path).collect();
                let found = found_first;
                install.found = true;
                install.version = with_version.then(|| version(&found.path)).flatten();
                install.path = Some(found.path);
                install.source = Some(found.source);
                reminders::remind(&mut install, name, with_version);
                break;
            }
        }
        install
    }
}

/// The record's line for one client's command line, with its version.
pub fn client_command_line(client: &str) -> Option<Install> {
    let home = os::home_dir().ok()?;
    let env = std::env::vars().collect::<Environment>();
    let commands = commands_of(client);
    (!commands.is_empty()).then(|| command_line(&home, &env, client, commands, true))
}

#[cfg(test)]
#[path = "installs_tests.rs"]
mod tests;
