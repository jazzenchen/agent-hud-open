//! Kernel-reported ancestry, not a callback's self-reported host. Environment is
//! read only from this callback; parent process environments are never decoded.
//! Platform gathers the caller; each client's descriptor rules decide the host
//! (`agents::process`).
use crate::os::ProcessAncestor;
use agent_hud_agents::acp::standing::{Event, Hook, Runner};
use agent_hud_agents::naming::surfaces::{self, Surface};
use agent_hud_agents::process::{self, Ancestor, Caller, System};
use agent_hud_agents::{HookEvent, Location};
use serde_json::{json, Value};
use std::{
    cell::OnceCell,
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};
/// `parents`, the callback's, nearest first, shells left out.
fn ancestors(parents: &[ProcessAncestor]) -> Vec<Ancestor> {
    parents
        .iter()
        .filter(|process| !crate::os::is_shell(&process.executable))
        .map(|process| Ancestor {
            pid: process.pid,
            resolved: process.executable.canonicalize().ok(),
            executable: process.executable.clone(),
            arguments: process.arguments.clone(),
            bundle: process.bundle.clone(),
        })
        .collect()
}
/// The largest file of a client's that a rule reads.
const FILE_LIMIT: u64 = 4096;

/// This computer, as a rule asks about it (`process::System`): a client's
/// files are where the callback's own environment says.
struct Computer<'a> {
    home: Option<&'a Path>,
    env: &'a HashMap<String, String>,
}

impl System for Computer<'_> {
    fn terminal(&self, pid: u32) -> bool {
        i32::try_from(pid).is_ok_and(crate::os::terminal_io)
    }
    fn packaged(&self, name: &str, path: &Path) -> bool {
        let packaged = crate::packaged(name).and_then(|path| path.canonicalize().ok());
        packaged.is_some() && packaged == path.canonicalize().ok()
    }
    fn file(&self, location: &Location, name: &str) -> Option<Vec<u8>> {
        // Only a file of the folder itself.
        if Path::new(name).file_name() != Some(name.as_ref()) {
            return None;
        }
        crate::os::resolve(self.home?, self.env, location)
            .into_iter()
            .find_map(|folder| crate::os::small_file(&folder.join(name), FILE_LIMIT))
    }
}

/// The client a hook names, by its id or an older name.
fn agent_of(source: &str) -> Option<&'static agent_hud_agents::Agent> {
    agent_hud_agents::by_id(agent_hud_agents::hooks::hooks_of(source).ok()?.0)
}
/// Runs `rule` on the hook's caller, as its parent processes are now.
fn with_caller<T>(
    agent: &agent_hud_agents::Agent,
    home: Option<&Path>,
    env: &HashMap<String, String>,
    rule: impl FnOnce(&Caller) -> T,
) -> T {
    with_parents(agent, home, env, &crate::os::parent_processes(), rule)
}
/// Runs `rule` on the hook's caller, with `parents` above it. Whether a path
/// is the client's installed program is worked out only if the rule asks;
/// without a home folder, none is.
fn with_parents<T>(
    agent: &agent_hud_agents::Agent,
    home: Option<&Path>,
    env: &HashMap<String, String>,
    parents: &[ProcessAncestor],
    rule: impl FnOnce(&Caller) -> T,
) -> T {
    let ancestors = ancestors(parents);
    let candidates: OnceCell<HashSet<PathBuf>> = OnceCell::new();
    let installed = |path: &Path| {
        let candidates = candidates.get_or_init(|| {
            agent
                .program
                .zip(home)
                // Every place the install record looks, the path set in
                // Settings among them.
                .map(|(program, home)| crate::installs::programs(home, env, program).looked)
                .unwrap_or_default()
                .into_iter()
                .filter_map(|path| path.canonicalize().ok())
                .collect()
        });
        path.canonicalize()
            .is_ok_and(|path| candidates.contains(&path))
    };
    let caller = Caller {
        ancestors: &ancestors,
        env,
        installed: &installed,
        system: &Computer { home, env },
    };
    rule(&caller)
}
/// The id of the agent a hook names.
pub(super) fn agent_id(source: &str) -> Option<&'static str> {
    agent_of(source).map(|agent| agent.id)
}
/// The client a hook's caller is (`agents::split::of_caller`), when its
/// agent's rule can tell the surface it runs in; `session` is the session's
/// raw id.
pub(super) fn caller_client(
    (source, session): (&str, &str),
    home: Option<&Path>,
    env: &HashMap<String, String>,
) -> Option<&'static str> {
    let agent = agent_of(source)?;
    if agent.id == agent_hud_agents::grok::build::SOURCE.reads_as {
        return Some(home.map_or(agent.id, |home| {
            let root = crate::hud_tools::Places::new(home, env).grok_home();
            agent_hud_agents::grok::build::hook_client(&root, session)
        }));
    }
    let rule = agent.hooks?.origin?;
    let (category, app) = with_caller(agent, home, env, |caller| {
        let origin = rule(caller, session);
        let app = origin.app.or_else(|| host_app(env, caller.ancestors));
        (origin.category, app)
    });
    agent_hud_agents::split::of_caller(agent.id, category, app)
}
/// Notes who ran the hook that reports `event`, a turn's begin or its end,
/// by the same rule as its origin: whose its session is, for a client whose
/// sessions Agent HUD may open over ACP. The hook that reports the turn does
/// this itself, so it needs no origin hook, installed or run, and none
/// changes it. `session` is the session's raw id, and `parents` the
/// processes above the hook.
pub(super) fn note_turn(
    data: &Path,
    event: &HookEvent,
    session: &str,
    home: Option<&Path>,
    env: &HashMap<String, String>,
    parents: &[ProcessAncestor],
) {
    let noted: fn(Hook) -> Event = match event.kind.as_str() {
        "session-observation" if event.data["state"] == "ended" => Event::Ended,
        "session-observation" => Event::Began,
        "completion" => Event::Ended,
        _ => return,
    };
    let Some((agent, rule)) = agent_of(&event.source)
        .filter(|agent| agent.acp.is_some())
        .and_then(|agent| Some((agent, agent.hooks?.origin?)))
    else {
        return;
    };
    let hook = with_parents(agent, home, env, parents, |caller| Hook {
        id: super::completion::stop_id(event).map(str::to_owned),
        runner: Runner::of(&rule(caller, session)),
        process: (agent.program)
            .and_then(|program| {
                // Grok's installer symlinks bin/grok to a versioned download.
                caller
                    .nearest(program)
                    .or_else(|| {
                        (agent.id == "grok-cli").then_some(())?;
                        caller
                            .ancestors
                            .iter()
                            .find(|p| (caller.installed)(&p.executable))
                    })?
                    .pid
            })
            .and_then(crate::os::process_stamp),
    });
    let session = (&*event.source, &*event.session_id);
    let _ = super::note_turn(data, session, noted(hook), event.at_ms);
}
pub(super) fn origin(
    source: &str,
    session: &str,
    home: &Path,
    env: &HashMap<String, String>,
) -> Value {
    let Some((agent, rule)) =
        agent_of(source).and_then(|agent| Some((agent, agent.hooks?.origin?)))
    else {
        return json!({"hostVerified":true,"host":"unsupported","navigationTarget":null});
    };
    let (mut origin, app) = with_caller(agent, Some(home), env, |caller| {
        let origin = rule(caller, session);
        let app = origin.app.or_else(|| host_app(env, caller.ancestors));
        (origin, app)
    });
    let surface = origin
        .category
        .map(|category| Surface::new(category, app.unwrap_or(surfaces::OTHERS)).tag());
    if origin.ask_channel {
        if let Some(target) = crate::clients::session_terminal(agent.id, session, home, env) {
            origin.target = target;
        }
    }
    if origin.host == "cli" && origin.interactive {
        if let Some(target) = iterm_session(env) {
            origin.target = target;
        }
    }
    json!({"hostVerified":true,"host":origin.host,"navigationTarget":origin.target,"surface":surface})
}
/// The app a hook runs under: the one its environment names (macOS gives
/// every process an app starts the app's bundle identifier, and a terminal
/// names itself in `TERM_PROGRAM`), else the first ancestor inside a known
/// app. The words are a label only; nothing is trusted on them.
pub(crate) fn host_app(
    env: &HashMap<String, String>,
    ancestors: &[Ancestor],
) -> Option<&'static str> {
    let named = |key: &str| env.get(key).map(String::as_str).filter(|s| !s.is_empty());
    named("__CFBundleIdentifier")
        .and_then(surfaces::bundle_app)
        .or_else(|| {
            ancestors
                .iter()
                .find_map(|process| process.bundle.as_deref().and_then(surfaces::bundle_app))
        })
        .or_else(|| {
            (named("TERMINAL_EMULATOR") == Some("JetBrains-JediTerm")).then_some("jetbrains")
        })
        .or_else(|| named("TERM_PROGRAM").and_then(surfaces::terminal_app))
        .or_else(|| named("WT_SESSION").map(|_| "windows-terminal"))
}
/// The iTerm session a terminal process runs in, from its environment; none
/// inside tmux, whose pane iTerm cannot be told to show.
pub(crate) fn iterm_session(env: &HashMap<String, String>) -> Option<Value> {
    if env.get("TERM_PROGRAM").map(String::as_str) != Some("iTerm.app")
        || env.get("TMUX").is_some_and(|s| !s.is_empty())
    {
        return None;
    }
    let id = env.get("ITERM_SESSION_ID").filter(|s| !s.is_empty())?;
    Some(json!({"kind":"iterm-session","id":id}))
}
/// Whether the hook comes from a run nobody watches, by the client's rule.
pub(super) fn unattended(source: &str, home: &Path, env: &HashMap<String, String>) -> bool {
    let Some((agent, rule)) = agent_of(source).and_then(|agent| {
        let rule = agent.hooks?.permission.as_ref()?.unattended?;
        Some((agent, rule))
    }) else {
        return false;
    };
    with_caller(agent, Some(home), env, rule)
}
/// The client that ran this callback of `source`'s hooks from its own import
/// of them (TRAE's or Devin's run of Claude Code's), by the client's rule
/// (`agents::process::IMPORTERS`). The processes are read only for hooks
/// another client imports.
pub(super) fn imported_by(
    source: &str,
    home: Option<&Path>,
    env: &HashMap<String, String>,
    payload: &Value,
) -> Option<&'static str> {
    let agent = agent_of(source).filter(|agent| process::imported(agent.id))?;
    with_caller(agent, home, env, |caller| {
        process::imported_by(agent.id, caller, payload)
    })
}
pub(crate) fn is_uuid(text: &str) -> bool {
    text.len() == 36
        && text.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_hexdigit(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_a_hook_runs_under_names_its_source() {
        let env = |pairs: &[(&str, &str)]| {
            pairs
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect::<HashMap<_, _>>()
        };
        let editor = [Ancestor {
            bundle: Some("com.todesktop.230313mzl4w4u92.helper".into()),
            ..Ancestor::default()
        }];
        assert_eq!(
            host_app(
                &env(&[
                    ("__CFBundleIdentifier", "com.googlecode.iterm2"),
                    ("TERM_PROGRAM", "tmux")
                ]),
                &editor
            ),
            Some("iterm")
        );
        assert_eq!(
            host_app(&env(&[("TERM_PROGRAM", "vscode")]), &editor),
            Some("cursor")
        );
        assert_eq!(
            host_app(&env(&[("TERM_PROGRAM", "ghostty")]), &[]),
            Some("ghostty")
        );
        assert_eq!(
            host_app(&env(&[("TERMINAL_EMULATOR", "JetBrains-JediTerm")]), &[]),
            Some("jetbrains")
        );
        assert_eq!(host_app(&env(&[("TERM_PROGRAM", "xterm")]), &[]), None);
    }

    #[test]
    fn a_callback_another_client_ran_is_left_out() {
        let env: HashMap<String, String> = [("DEVIN_PROJECT_DIR", "project")]
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        let devin = json!({"hook_event_name": "Stop", "session_id": "d1", "prompt_id": "p1"});
        assert_eq!(imported_by("claude", None, &env, &devin), Some("devin"));
        let claude = json!({"hook_event_name": "Stop", "session_id": "s1", "transcript_path": "/u/.claude/projects/p/s1.jsonl"});
        assert_eq!(imported_by("claude", None, &env, &claude), None);
        // Hooks no client imports are never looked at.
        assert_eq!(imported_by("devin", None, &env, &devin), None);
        assert_eq!(imported_by("no-such-client", None, &env, &devin), None);
    }

    /// No program is packaged with a test, whatever another is called.
    #[test]
    fn a_program_of_a_packaged_ones_name_is_not_it() {
        let root = tempfile::tempdir().unwrap();
        let named = root.path().join("agent-hud-none");
        std::fs::write(&named, "").unwrap();
        let computer = Computer {
            home: None,
            env: &HashMap::new(),
        };
        assert!(!computer.packaged("agent-hud-none", &named));
        assert!(!computer.packaged("agent-hud-none", &root.path().join("missing")));
        assert!(!computer.terminal(u32::MAX));
    }

    #[test]
    fn iterm_is_a_target_outside_tmux() {
        let env = |pairs: &[(&str, &str)]| {
            pairs
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect::<HashMap<_, _>>()
        };
        let iterm = [
            ("TERM_PROGRAM", "iTerm.app"),
            ("ITERM_SESSION_ID", "w0t0p0:1"),
        ];
        assert_eq!(
            iterm_session(&env(&iterm)),
            Some(json!({"kind":"iterm-session","id":"w0t0p0:1"}))
        );
        let mut tmux = iterm.to_vec();
        tmux.push(("TMUX", "/tmp/tmux"));
        assert_eq!(iterm_session(&env(&tmux)), None);
        assert_eq!(
            iterm_session(&env(&[("TERM_PROGRAM", "Apple_Terminal")])),
            None
        );
    }
}

#[cfg(all(test, unix))]
#[path = "origins_tests_unix.rs"]
mod tests_unix;
