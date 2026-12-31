//! How a TRAE callback is told apart from Claude Code's. TRAE can import
//! Claude Code's hooks from `~/.claude/settings.json` (Settings → Hooks →
//! "Import hooks from Claude"), and then runs Agent HUD's Claude Code hooks
//! too, with its own payloads and with `CLAUDE_PROJECT_DIR` set as Claude Code
//! sets it. Those callbacks are TRAE's, not a Claude Code session's.
use crate::process::Caller;
use serde_json::Value;
use std::path::Path;

/// The bundles of the two builds (CodeIsland's `TerminalActivator`, the
/// Homebrew casks); their helpers' identifiers start with them.
pub const BUNDLES: [&str; 2] = ["com.trae.app", "cn.trae.app"];

/// Whether `path` names a desktop program of TRAE or TRAE CN: a Windows
/// `.exe` whose executable stem and install folder both name one of the
/// desktop apps in the two clients' discovery metadata. Purely lexical, so a
/// caller can reject shells, interpreters and lookalikes before reading more.
pub fn windows_desktop_application(path: &Path) -> bool {
    let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
        return false;
    };
    let Some(folder) = path
        .parent()
        .and_then(|parent| parent.file_name())
        .and_then(|folder| folder.to_str())
    else {
        return false;
    };
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"))
        && [super::TRAE_DISCOVERY.apps, super::TRAE_CN_DISCOVERY.apps]
            .into_iter()
            .any(|apps| {
                apps.iter().any(|name| stem.eq_ignore_ascii_case(name))
                    && apps.iter().any(|name| folder.eq_ignore_ascii_case(name))
            })
}

/// Whether a callback of Claude Code's hooks comes from TRAE. Claude Code
/// names its transcript in every callback; TRAE names none, sets
/// `TRAE_PROJECT_DIR` for every hook it runs and lists `workspace_roots` in
/// every payload. A transcript says Claude Code even inside TRAE's terminal,
/// whose sessions are Claude Code's own.
pub fn runs_imported(caller: &Caller, payload: &Value) -> bool {
    if !payload["transcript_path"].is_null() {
        return false;
    }
    caller
        .env("TRAE_PROJECT_DIR")
        .is_some_and(|dir| !dir.is_empty())
        || payload["workspace_roots"].is_array()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::process::imported_by;
    use serde_json::json;
    use std::{collections::HashMap, path::Path};

    fn env(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }
    /// The client that ran a callback with this environment and no known
    /// processes above it.
    fn by(source: &str, env: &HashMap<String, String>, payload: &Value) -> Option<&'static str> {
        let caller = Caller {
            ancestors: &[],
            env,
            installed: &|_: &Path| false,
            system: &crate::process::Unread,
        };
        imported_by(source, &caller, payload)
    }

    #[test]
    fn trae_running_claude_codes_hooks_is_not_a_claude_code_session() {
        let trae = json!({"session_id": "c0ffee-1", "cwd": "/w", "hook_event_name": "UserPromptSubmit", "prompt": "hi", "workspace_roots": ["/w"]});
        let both = env(&[
            ("TRAE_PROJECT_DIR", "project"),
            ("CLAUDE_PROJECT_DIR", "project"),
        ]);
        assert_eq!(by("claude", &both, &trae), Some("trae"));
        // Either sign alone is enough.
        assert_eq!(by("claude", &env(&[]), &trae), Some("trae"));
        let mut bare = trae.clone();
        bare.as_object_mut().unwrap().remove("workspace_roots");
        assert_eq!(by("claude", &both, &bare), Some("trae"));
        // Claude Code's own callback, in TRAE's terminal or anywhere else.
        let claude = json!({"session_id": "s1", "transcript_path": "/u/.claude/projects/p/s1.jsonl", "cwd": "/w", "hook_event_name": "UserPromptSubmit", "prompt": "hi"});
        assert_eq!(by("claude", &both, &claude), None);
        assert_eq!(
            by("claude", &env(&[("CLAUDE_PROJECT_DIR", "project")]), &bare),
            None
        );
        // Only the hooks TRAE imports: its own and the others' stay theirs.
        assert_eq!(by("trae", &both, &trae), None);
        assert_eq!(by("codex", &both, &trae), None);
    }

    #[test]
    fn windows_desktop_programs_come_only_from_trae_discovery_names() {
        for program in [
            "Trae/trae.exe",
            "TRAE/TRAE.EXE",
            "TRAE SOLO/TRAE SOLO.exe",
            "Trae CN/Trae CN.exe",
            "TRAE CN/TRAE CN.EXE",
            "TRAE SOLO CN/TRAE SOLO CN.exe",
        ] {
            assert!(windows_desktop_application(Path::new(program)), "{program}");
        }
        for other in [
            "System32/cmd.exe",
            "WindowsPowerShell/powershell.exe",
            "nodejs/node.exe",
            "Trae CN/electron.exe",
            "Trae CN/Trae.exe",
            "TRAE/TRAE SOLO CN.exe",
            "Trae CN/agent-hud-mcp.exe",
            "Portable/Trae CN.exe",
            "Other/Trae.exe",
            "Trae CN/Trae CN.exe.bak",
        ] {
            assert!(!windows_desktop_application(Path::new(other)), "{other}");
        }
    }
}
