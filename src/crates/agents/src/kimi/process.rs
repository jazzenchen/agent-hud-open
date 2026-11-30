//! How a Kimi Code process is told apart, for the hooks' origin: the command
//! line's terminal, Kimi Code Desktop, or the ACP server Agent HUD runs
//! (`agent-hud-acp`). The process renames itself, so its arguments say
//! nothing: its executable, its terminal and the session's lock do.
use crate::naming::surfaces::{Category, AGENT_HUD};
use crate::process::{native_program, Caller, Origin};
use crate::Location;
use serde::Deserialize;
use serde_json::Value;
use std::path::Path;

/// Kimi Code's command-line program.
pub const PROGRAM: &str = "kimi";
/// The bundle of Kimi Code Desktop.
pub const DESKTOP_BUNDLE: &str = "com.kimi.code.desktop";
/// The program Agent HUD runs `kimi acp` from.
const ACP_HELPER: &str = "agent-hud-acp";
/// What the command line's lock calls it, as no other client's does.
const CLI_NAME: &str = "Kimi Code CLI";
/// Kimi keeps a lock named for a session here while a turn runs in it, and
/// for a moment after.
static LOCKS: Location = Location::home(&["KIMI_CODE_HOME"], &[".kimi-code"], "locks/sessions");

/// All that is read of a session's lock. An older one is not JSON.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Lock {
    pid: u32,
    client_identity: String,
    /// Of any form, so that one which is no text leaves the rest readable.
    #[serde(default)]
    client_display_name: Value,
}

/// Who ran a hook.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Runner {
    Desktop,
    /// Agent HUD's own `kimi acp`.
    AgentHud,
    Cli,
}

fn lock(caller: &Caller, session: &str) -> Option<Lock> {
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-');
    if !session.starts_with("session_") || !session.chars().all(plain) {
        return None;
    }
    let lock = caller.system.file(&LOCKS, &format!("{session}.lock"))?;
    serde_json::from_slice(&lock).ok()
}

/// Who ran a hook of `session`, only as far as it is proven: None for
/// anything else, and where what is known disagrees. The lock names
/// `kimi_code_cli` for Agent HUD's own turns and for `kimi web` as well,
/// which its display name alone tells from the command line, and a terminal
/// can run more than the command line's own interface, so none of them
/// proves the command line alone.
fn runner(caller: &Caller, session: &str) -> Option<Runner> {
    let lock = lock(caller, session);
    let names = |client: &str| {
        lock.as_ref()
            .is_some_and(|lock| lock.client_identity == client)
    };
    if caller.under_bundle(DESKTOP_BUNDLE) || names("kimi_code_desktop") {
        return Some(Runner::Desktop);
    }
    let at = (caller.ancestors.iter())
        .position(|process| native_program(&process.executable, PROGRAM))?;
    let kimi = &caller.ancestors[at];
    let own_lock = names("kimi_code_cli") && lock.as_ref().map(|lock| lock.pid) == kimi.pid;
    let parent = caller.ancestors.get(at + 1);
    if parent.is_some_and(|parent| caller.system.packaged(ACP_HELPER, &parent.executable)) {
        return (lock.is_none() || own_lock).then_some(Runner::AgentHud);
    }
    let named = (lock.as_ref()).is_some_and(|lock| lock.client_display_name == CLI_NAME);
    let program = kimi.resolved.as_deref()?;
    let standalone = !in_app(program) && (caller.installed)(program);
    (own_lock && named && standalone && caller.system.terminal(kimi.pid?)).then_some(Runner::Cli)
}

/// Whether a path is inside an application bundle.
fn in_app(path: &Path) -> bool {
    path.components()
        .any(|part| part.as_os_str().to_string_lossy().ends_with(".app"))
}

/// Where a Kimi Code session's turn runs. None has a way back yet: none was
/// tried.
pub fn origin(caller: &Caller, session: &str) -> Origin {
    let (host, category, app) = match runner(caller, session) {
        Some(Runner::Desktop) => ("desktop", Category::Desktop, Some("kimi")),
        Some(Runner::AgentHud) => ("unknown", Category::Desktop, Some(AGENT_HUD)),
        Some(Runner::Cli) => ("cli", Category::Cli, None),
        None => return Origin::unsupported(),
    };
    Origin {
        host,
        target: Value::Null,
        interactive: false,
        ask_channel: false,
        category: Some(category),
        app,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::process::{Ancestor, System};
    use std::collections::HashMap;

    const KIMI: &str = "/Users/me/.kimi-code/bin/kimi";
    const HELPER: &str = "/Applications/Agent HUD.app/Contents/Resources/agent-hud-acp";
    const SESSION: &str = "session_7d1e";
    const PID: u32 = 4242;

    /// A computer where `kimi` runs in a terminal or not, with the text of
    /// the session's lock, if it has one.
    struct Computer {
        terminal: bool,
        lock: Option<String>,
    }

    impl System for Computer {
        fn terminal(&self, pid: u32) -> bool {
            pid == PID && self.terminal
        }
        fn packaged(&self, name: &str, path: &Path) -> bool {
            name == ACP_HELPER && path == Path::new(HELPER)
        }
        fn file(&self, location: &Location, name: &str) -> Option<Vec<u8>> {
            assert_eq!(location.relative(), ".kimi-code/locks/sessions");
            assert_eq!(name, "session_7d1e.lock");
            self.lock.clone().map(String::into_bytes)
        }
    }

    fn process(executable: &str, pid: u32, bundle: Option<&str>) -> Ancestor {
        Ancestor {
            pid: Some(pid),
            executable: executable.into(),
            resolved: Some(executable.into()),
            // What a real one shows, whatever it was started with.
            arguments: vec!["kimi-code".into()],
            bundle: bundle.map(str::to_owned),
        }
    }

    fn locked(client: &str, pid: u32) -> Option<String> {
        locked_as(client, pid, Some(Value::from("Kimi Code CLI")))
    }

    /// A lock with `name` for its display name, or with none.
    fn locked_as(client: &str, pid: u32, name: Option<Value>) -> Option<String> {
        let mut lock = serde_json::json!({
            "version": 1, "pid": pid, "startedAt": "x", "clientIdentity": client,
        });
        if let Some(name) = name {
            lock["clientDisplayName"] = name;
        }
        Some(lock.to_string())
    }

    fn run(ancestors: &[Ancestor], terminal: bool, lock: Option<String>) -> Option<Runner> {
        run_in(SESSION, ancestors, terminal, lock)
    }

    fn run_in(
        session: &str,
        ancestors: &[Ancestor],
        terminal: bool,
        lock: Option<String>,
    ) -> Option<Runner> {
        let caller = Caller {
            ancestors,
            env: &HashMap::new(),
            installed: &|path| path == Path::new(KIMI) || in_app(path),
            system: &Computer { terminal, lock },
        };
        runner(&caller, session)
    }

    fn tmux() -> Ancestor {
        process("/opt/homebrew/bin/tmux", 1, None)
    }

    #[test]
    fn the_command_line_is_its_program_in_a_terminal_that_holds_the_lock() {
        let cli = [process(KIMI, PID, None), tmux()];
        let lock = || locked("kimi_code_cli", PID);
        assert_eq!(run(&cli, true, lock()), Some(Runner::Cli));
        // Each of the three alone is not enough.
        assert_eq!(run(&cli, false, lock()), None);
        assert_eq!(run(&cli, true, None), None);
        let other = [process("/opt/other/kimi", PID, None), tmux()];
        assert_eq!(run(&other, true, lock()), None);
        let bundled = "/Applications/Editor.app/Contents/Resources/kimi";
        let bundled = [process(bundled, PID, None), tmux()];
        assert_eq!(run(&bundled, true, lock()), None);
        // Nor does one nothing can be read of.
        let mut unread = cli.clone();
        unread[0].pid = None;
        assert_eq!(run(&unread, true, lock()), None);
        let mut unread = cli.clone();
        unread[0].resolved = None;
        assert_eq!(run(&unread, true, lock()), None);
        assert_eq!(run(&[tmux()], true, lock()), None);
    }

    #[test]
    fn a_lock_of_another_client_or_process_or_form_proves_no_command_line() {
        let cli = [process(KIMI, PID, None), tmux()];
        for lock in [
            locked("kimi_code_cli", PID + 1),
            locked("kimi_code_vscode", PID),
            locked("kimi_code_web", PID),
            Some(format!("{PID}:0f8e2c1a-0000-4000-8000-000000000001")),
            Some("{}".into()),
            Some(String::new()),
        ] {
            assert_eq!(run(&cli, true, lock.clone()), None, "{lock:?}");
        }
        // A session's name is checked before it names a file.
        for session in ["", "7d1e", "session_../../x", "session_a/b", "session_a.b"] {
            let lock = locked("kimi_code_cli", PID);
            assert_eq!(run_in(session, &cli, true, lock), None, "{session}");
        }
    }

    /// `kimi web` in a terminal has all the command line has but its name.
    #[test]
    fn only_the_command_lines_own_display_name_is_its() {
        let cli = [process(KIMI, PID, None), tmux()];
        let helped = [process(KIMI, PID, None), process(HELPER, 2, None)];
        let texts = [
            "Kimi Code Web",
            "Kimi Code for VS Code",
            "Another",
            "kimi code cli",
            "Kimi Code CLI ",
            "",
        ];
        let others = [Value::Null, 7.into(), vec!["Kimi Code CLI"].into()];
        let named = texts.map(Value::from).into_iter().chain(others).map(Some);
        for name in named.chain([None]) {
            let lock = |client, pid| locked_as(client, pid, name.clone());
            let own_lock = || lock("kimi_code_cli", PID);
            assert_eq!(run(&cli, true, own_lock()), None, "{name:?}");
            // Agent HUD's own turn is known by its parent and process, and
            // the desktop app by its identity.
            let own = run(&helped, false, own_lock());
            assert_eq!(own, Some(Runner::AgentHud), "{name:?}");
            let desktop = run(&cli, true, lock("kimi_code_desktop", 7));
            assert_eq!(desktop, Some(Runner::Desktop), "{name:?}");
        }
        let lock = locked("kimi_code_cli", PID);
        assert_eq!(run(&cli, true, lock), Some(Runner::Cli));
    }

    #[test]
    fn the_desktop_app_is_its_bundle_or_the_lock_it_holds() {
        let app = "/Applications/Kimi Code.app/Contents/MacOS/Kimi Code";
        let desktop = [process(app, 7, Some(DESKTOP_BUNDLE))];
        assert_eq!(run(&desktop, false, None), Some(Runner::Desktop));
        // A command line inside the app is taken for the app.
        let inside = [process(KIMI, PID, None), desktop[0].clone()];
        let lock = locked("kimi_code_cli", PID);
        assert_eq!(run(&inside, true, lock), Some(Runner::Desktop));
        let cli = [process(KIMI, PID, None), tmux()];
        let lock = locked("kimi_code_desktop", 7);
        assert_eq!(run(&cli, true, lock), Some(Runner::Desktop));
    }

    #[test]
    fn agent_huds_own_is_a_direct_child_of_the_packaged_helper() {
        let kimi = || process(KIMI, PID, None);
        let helper = || process(HELPER, 2, None);
        let own = [kimi(), helper()];
        for lock in [None, locked("kimi_code_cli", PID)] {
            assert_eq!(run(&own, false, lock), Some(Runner::AgentHud));
        }
        // Another turn's lock disagrees.
        let lock = locked("kimi_code_cli", PID + 1);
        assert_eq!(run(&own, false, lock), None);
        // Neither another program of the helper's name, nor an
        // `agent-hud-acp` further up, which some other program came between.
        let named = [kimi(), process("/tmp/agent-hud-acp", 2, None)];
        assert_eq!(run(&named, false, None), None);
        let between = [kimi(), process("/usr/bin/node", 3, None), helper()];
        assert_eq!(run(&between, false, None), None);
    }

    /// A turn's process is the nearest `kimi`, past what runs between, not
    /// one further up.
    #[test]
    fn a_hooks_process_is_its_nearest_kimi() {
        let nearest = |ancestors: &[Ancestor]| {
            let system = &Computer {
                terminal: false,
                lock: None,
            };
            let caller = Caller {
                ancestors,
                env: &HashMap::new(),
                installed: &|_| false,
                system,
            };
            caller.nearest(PROGRAM).and_then(|process| process.pid)
        };
        let node = process("/usr/bin/node", 3, None);
        let outer = process("/opt/other/kimi", 9, None);
        let turn = [node, process(KIMI, PID, None), outer];
        assert_eq!(nearest(&turn), Some(PID));
        assert_eq!(nearest(&[tmux()]), None);
    }

    #[test]
    fn the_origin_names_the_interface_and_promises_no_way_back() {
        let origin_of = |ancestors: &[Ancestor], terminal, lock| {
            let caller = Caller {
                ancestors,
                env: &HashMap::new(),
                installed: &|path| path == Path::new(KIMI),
                system: &Computer { terminal, lock },
            };
            origin(&caller, SESSION)
        };
        let kimi = process(KIMI, PID, None);
        let cli = origin_of(&[kimi.clone(), tmux()], true, locked("kimi_code_cli", PID));
        assert_eq!((cli.host, cli.category), ("cli", Some(Category::Cli)));
        assert_eq!((cli.target, cli.interactive), (Value::Null, false));
        let desktop = origin_of(&[], false, locked("kimi_code_desktop", 7));
        assert_eq!(desktop.host, "desktop");
        assert_eq!(
            (desktop.category, desktop.app, desktop.target),
            (Some(Category::Desktop), Some("kimi"), Value::Null)
        );
        let own = origin_of(&[kimi.clone(), process(HELPER, 2, None)], false, None);
        assert_eq!((own.host, own.app), ("unknown", Some(AGENT_HUD)));
        assert_eq!(origin_of(&[kimi], true, None), Origin::unsupported());
    }
}
