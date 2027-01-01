//! A hook callback's caller: the processes it runs under, as the kernel
//! reports them, and the callback's own environment. Platform gathers these
//! facts the OS's way; each client's rules here say where a session started
//! and whether anyone watches it. A caller's own claim about its host is
//! never trusted, and a parent's environment is never read.
use crate::Location;
use serde_json::Value;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

/// A process a hook callback runs under.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ancestor {
    /// None where it could not be read.
    pub pid: Option<u32>,
    /// Its executable, as the kernel reports it.
    pub executable: PathBuf,
    /// The same path with links resolved, when it resolves.
    pub resolved: Option<PathBuf>,
    pub arguments: Vec<String>,
    /// The application bundle identifier, on systems with bundles.
    pub bundle: Option<String>,
}

/// What platform knows about a hook callback's caller.
pub struct Caller<'a> {
    /// The parent processes, nearest first, with shells left out.
    pub ancestors: &'a [Ancestor],
    /// The callback's own environment.
    pub env: &'a HashMap<String, String>,
    /// Whether a path is the client's installed program, links resolved.
    pub installed: &'a dyn Fn(&Path) -> bool,
    pub system: &'a dyn System,
}

/// What a rule may ask about this computer, where the caller's processes
/// do not tell its clients apart. What cannot be read proves nothing.
pub trait System {
    /// Whether a process's stdin and stdout are terminals.
    fn terminal(&self, pid: u32) -> bool;
    /// Whether a path is the program `name` this copy of Agent HUD is
    /// packaged with, links resolved.
    fn packaged(&self, name: &str, path: &Path) -> bool;
    /// A small file of the client's, `name` in the folder at `location`:
    /// the user's own, and no link.
    fn file(&self, location: &Location, name: &str) -> Option<Vec<u8>>;
}

/// A computer nothing can be read of, for the tests of rules that ask
/// nothing.
#[cfg(test)]
pub(crate) struct Unread;

#[cfg(test)]
impl System for Unread {
    fn terminal(&self, _pid: u32) -> bool {
        false
    }
    fn packaged(&self, _name: &str, _path: &Path) -> bool {
        false
    }
    fn file(&self, _location: &Location, _name: &str) -> Option<Vec<u8>> {
        None
    }
}

impl Caller<'_> {
    pub fn env(&self, key: &str) -> Option<&str> {
        self.env.get(key).map(String::as_str)
    }
    /// The nearest process of the program `name`.
    pub fn nearest(&self, name: &str) -> Option<&Ancestor> {
        let of = |process: &&Ancestor| native_program(&process.executable, name);
        self.ancestors.iter().find(of)
    }
    /// Whether any caller is the app with this bundle identifier.
    pub fn under_bundle(&self, bundle: &str) -> bool {
        self.ancestors
            .iter()
            .any(|process| process.bundle.as_deref() == Some(bundle))
    }
}

/// Where a session's hooks come from.
#[derive(Clone, Debug, PartialEq)]
pub struct Origin {
    /// `cli`, `desktop`, `cowork`, `daemon`, `unknown` or `unsupported`.
    pub host: &'static str,
    /// Where the HUD can take the user back to the session.
    pub target: Value,
    /// Whether the session runs in an interactive terminal, so the terminal
    /// pane can be its target.
    pub interactive: bool,
    /// Whether the client's native channel knows the terminal the session
    /// runs in, as Codex's daemon does.
    pub ask_channel: bool,
    /// The kind of interface the prompt was typed into (`naming::surfaces`).
    pub category: Option<crate::naming::surfaces::Category>,
    /// The app behind it when the client alone tells it (`claude` for the
    /// Claude desktop app); otherwise platform names the app it runs under.
    pub app: Option<&'static str>,
}

impl Origin {
    /// A host that cannot be verified.
    pub fn unsupported() -> Self {
        Self {
            host: "unsupported",
            target: Value::Null,
            interactive: false,
            ask_channel: false,
            category: None,
            app: None,
        }
    }
}

/// A client's rule for where a session started, given the hook's caller and
/// the session's raw id.
pub type OriginRule = fn(&Caller, &str) -> Origin;
/// A client's rule for whether a hook comes from a run nobody watches, whose
/// requests stay with the client.
pub type UnattendedRule = fn(&Caller) -> bool;

/// A client that runs other clients' hooks it imports from their settings,
/// with its own payloads (TRAE and Devin run Claude Code's). Such a callback
/// is not the named client's, and is not taken as its session's.
pub struct Imported {
    /// The client that runs them.
    pub by: &'static str,
    /// The clients whose hooks it imports.
    pub from: &'static [&'static str],
    /// Whether a callback of those hooks comes from it, by the callback's
    /// caller (its processes and own environment) and payload.
    pub rule: fn(&Caller, &Value) -> bool,
}

/// Every client that runs other clients' hooks.
pub static IMPORTERS: &[&Imported] = &[
    &crate::trae::IMPORTS,
    &crate::devin::IMPORTS,
    &crate::grok::hooks::IMPORTS,
];

/// Whether any client runs `source`'s hooks from its own import of them, so
/// a callback of them needs its caller looked at.
pub fn imported(source: &str) -> bool {
    IMPORTERS
        .iter()
        .any(|imported| imported.from.contains(&source))
}

/// The client that ran this callback of `source`'s hooks from its own
/// import of them, if one did.
pub fn imported_by(source: &str, caller: &Caller, payload: &Value) -> Option<&'static str> {
    IMPORTERS
        .iter()
        .find(|imported| imported.from.contains(&source) && (imported.rule)(caller, payload))
        .map(|imported| imported.by)
}

/// A native executable name. Windows paths may also appear in imported facts
/// on another host, so recognize both separators and the native `.exe` suffix.
pub(crate) fn native_program(path: &Path, name: &str) -> bool {
    let Some(path) = path.to_str() else {
        return false;
    };
    let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
    file == name
        || file.rsplit_once('.').is_some_and(|(stem, extension)| {
            extension.eq_ignore_ascii_case("exe") && stem.eq_ignore_ascii_case(name)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_names_cover_windows_without_matching_wrappers() {
        assert!(native_program(Path::new("/usr/local/bin/codex"), "codex"));
        assert!(native_program(
            Path::new(r"C:\Program Files\Codex\CODEX.EXE"),
            "codex"
        ));
        assert!(!native_program(Path::new(r"C:\bin\codex.cmd"), "codex"));
        assert!(!native_program(Path::new("/bin/not-codex"), "codex"));
        assert!(!native_program(Path::new("/bin/CODEX"), "codex"));
    }
}
