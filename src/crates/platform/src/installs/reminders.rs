//! What a found command line is reminded of beyond its path: no version,
//! too old a version, not signed in. Each stands on something known, and
//! what can't be told is not said.
use super::{versions, Install, Problem, Source};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{PoisonError, RwLock},
};

/// The oldest version of a command line that what uses it needs, by the
/// command's name.
static NEEDED: RwLock<BTreeMap<String, String>> = RwLock::new(BTreeMap::new());
/// The clients whose own account reading says they are not signed in.
static SIGNED_OUT: RwLock<BTreeSet<String>> = RwLock::new(BTreeSet::new());

/// Says the oldest version of `command` that works here, by whoever knows:
/// the number is declared once, where the feature that needs it is, and
/// handed in. Until it is, no version is called too old.
pub fn need_version(command: &str, oldest: &str) {
    NEEDED
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(command.to_owned(), oldest.to_owned());
}

/// Says which clients are not signed in, from their own account readings
/// (a reading that failed some other way names no one).
pub fn set_signed_out(clients: impl IntoIterator<Item = String>) {
    *SIGNED_OUT.write().unwrap_or_else(PoisonError::into_inner) = clients.into_iter().collect();
}

/// Adds the first reminder that holds to a found command line, unless the
/// check of its set path already left one.
pub(super) fn remind(install: &mut Install, name: &str, with_version: bool) {
    if install.problem.is_some() {
        return;
    }
    let shown = install
        .path
        .as_deref()
        .map(|path| path.display().to_string())
        .unwrap_or_default();
    let reminder = match &install.version {
        // A set path that prints no version may be another program: said,
        // and still the one used.
        None if with_version && install.source == Some(Source::Manual) => Some((
            Problem::NoVersion,
            format!("{shown} did not answer --version, so it may not be {name}."),
        )),
        Some(version) => NEEDED
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(name)
            .filter(|oldest| versions::older(version, oldest))
            .map(|oldest| {
                install.needs = Some(oldest.clone());
                (
                    Problem::OldVersion,
                    format!("{shown} is {name} {version}. Agent HUD needs {oldest} or later."),
                )
            }),
        None => None,
    }
    .or_else(|| {
        SIGNED_OUT
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .contains(&install.client)
            .then(|| (Problem::SignedOut, format!("{name} is not signed in.")))
    });
    if let Some((kind, text)) = reminder {
        install.problem_kind = Some(kind);
        install.problem = Some(text);
    }
}
