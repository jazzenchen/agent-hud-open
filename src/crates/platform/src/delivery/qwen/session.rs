//! Qwen Code's driver: archiving a session in Qwen and restoring it, through
//! a daemon of Qwen's own started for it (`daemon`), and whether a Qwen that
//! runs has it open.
//!
//! Tried on 2026-12-13 (0.24.3, 0.28.6): the daemon archives a session a
//! terminal has open, idle or in the middle of a turn. That terminal's next
//! message then begins a second log of the same session, and Qwen archives
//! and restores neither from then on. So one that is open waits here,
//! whatever the daemon would do.
use super::super::{
    driver::{Along, Came, Cannot, SessionRef, WayIn},
    starts::{read_json, StartConfig},
};
use super::daemon::Daemon;
use agent_hud_agents::qwen::running::{self, Running};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

/// Qwen Code's sessions, its command line's, its desktop app's and its
/// editors' alike: they share one home.
pub(in crate::delivery) struct SessionDriver {
    config: StartConfig,
    /// Looks for its command line, which tests name themselves.
    finds: fn(&StartConfig) -> Option<PathBuf>,
}

impl SessionDriver {
    pub fn new(config: StartConfig) -> Self {
        Self::with(config, |config| config.program("qwen"))
    }

    pub(super) fn with(config: StartConfig, finds: fn(&StartConfig) -> Option<PathBuf>) -> Self {
        Self { config, finds }
    }

    fn program(&self) -> Option<PathBuf> {
        (self.finds)(&self.config)
    }

    /// Whether a Qwen Code that runs has `session` open.
    pub(super) fn open(&self, session: &str) -> bool {
        let json = |path: PathBuf| {
            path.extension()
                .is_some_and(|ext| ext == "json")
                .then_some(path)
        };
        let registry = self.config.folders(&running::REGISTRY).into_iter();
        let registered = registry
            .flat_map(entries)
            .filter_map(json)
            .filter_map(|path| Running::registered(&read_json(&path)))
            .filter(runs)
            .collect::<Vec<_>>();
        let projects = self.config.folders(&running::PROJECTS).into_iter();
        let beside = projects
            .flat_map(entries)
            .map(|project| {
                project
                    .join("chats")
                    .join(format!("{session}.runtime.json"))
            })
            .filter_map(|path| Running::beside(&read_json(&path)))
            .find(runs);
        running::open(session, &registered, beside.as_ref())
    }

    fn pass(&self, sessions: &[SessionRef], archived: bool) -> Vec<Came> {
        let mut came = vec![Came::NO_ANSWER; sessions.len()];
        let Some(program) = self.program() else {
            return vec![Came::cannot(Cannot::NotInstalled); sessions.len()];
        };
        // A daemon does the sessions of one folder.
        let mut folders = BTreeMap::<&Path, Vec<usize>>::new();
        for (at, session) in sessions.iter().enumerate() {
            match folder(session) {
                None => came[at] = Came::cannot(Cannot::FolderGone),
                Some(_) if archived && self.open(bare(&session.id)) => came[at] = Came::IN_USE,
                Some(folder) => folders.entry(folder).or_default().push(at),
            }
        }
        for (folder, asked) in folders {
            let ids = asked.iter().map(|at| bare(&sessions[*at].id));
            let ids = ids.collect::<Vec<_>>();
            let answers = match Daemon::start(&self.config, &program, folder) {
                Ok(daemon) => daemon.pass(&ids, archived),
                Err(why) => vec![why; ids.len()],
            };
            for (at, answer) in asked.into_iter().zip(answers) {
                came[at] = answer;
            }
        }
        came
    }
}

impl crate::delivery::driver::SessionDriver for SessionDriver {
    fn way_in(&self) -> Option<WayIn> {
        Some(WayIn::QwenServer)
    }
    fn along(&self) -> Along {
        match self.program() {
            Some(_) => Along::Yes,
            None => Along::No(Cannot::NotInstalled),
        }
    }
    fn along_session(&self, session: &SessionRef) -> Along {
        match self.along() {
            Along::Yes if folder(session).is_none() => Along::No(Cannot::FolderGone),
            Along::Yes if self.open(bare(&session.id)) => Along::WhenFree,
            along => along,
        }
    }
    fn archive(&self, sessions: &[SessionRef]) -> Vec<Came> {
        self.pass(sessions, true)
    }
    fn restore(&self, sessions: &[SessionRef]) -> Vec<Came> {
        self.pass(sessions, false)
    }
}

/// Qwen's id of the HUD's session `qwen:<id>`, or of a bare one.
fn bare(session: &str) -> &str {
    session.strip_prefix("qwen:").unwrap_or(session)
}

/// The session's folder while it is there: Qwen keeps its sessions by it, and
/// its daemon starts in no other.
fn folder(session: &SessionRef) -> Option<&Path> {
    let folder = session.folder.as_deref();
    folder.filter(|folder| folder.is_absolute() && folder.is_dir())
}

fn entries(folder: PathBuf) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    entries.map(|entry| entry.path()).collect()
}

/// Whether the process still runs that said it has a session: one that began
/// after it said so has only its number.
fn runs(running: &Running) -> bool {
    let began = crate::os::process_start(running.pid);
    let reused = began
        .zip(running.at)
        .is_some_and(|(began, at)| began > at + 2);
    !reused && crate::os::process_runs(running.pid, None)
}
