//! TRAE's and TRAE CN's hooks, in `~/.trae/hooks.json` and
//! `~/.trae-cn/hooks.json`: Claude-style groups under `hooks.<Event>`
//! (docs.trae.ai/ide/hook-configuration-reference,
//! docs.trae.cn/ide_hook-configuration-reference). A prompt and each finished
//! tool call say the turn is going, `Stop` ends it, and a `Notification`
//! says the session waits for the user.
//!
//! No permission is answered from the HUD: a hook's `allow` does not lift a
//! tool TRAE asks about by itself, so a request stays in TRAE's window and
//! the HUD only shows that the session waits.
use crate::hooks::{stop, Began, Begin, Completed, Completion, Hooks, Launch, Layout, Setup};
use crate::l10n::tr;
use crate::process::Imported;
use crate::{text, Location, PerOs, Support};
use serde_json::Value;

const fn hooks(folder: &'static [&'static str], windows: Support<Launch>) -> Hooks {
    Hooks {
        settings: Some(Location::home(&[], folder, "hooks.json")),
        aliases: &[],
        environment: &[],
        layout: Layout::Groups,
        permission: None,
        completion: Some(Completion {
            event: "Stop",
            // Seconds; TRAE waits 30 by default.
            timeout: 5,
            read: completed,
            enrich: None,
            reply: None,
            begin: Some(Begin {
                events: &["UserPromptSubmit", "PostToolUse"],
                read: began,
            }),
        }),
        origin: None,
        call_note: None,
        // `permission_prompt`: a tool call waits for the user's confirmation.
        attention: true,
        compaction: None,
        rewake: None,
        prefixed_sessions: true,
        session: None,
        // On Windows the hook is one PowerShell-style line in `command`
        // (`& '<executable>' <flag> <client>`): TRAE CN 3.4.46 ignores `args`
        // and cuts an unquoted path at its first space. That form was run on
        // TRAE CN 3.4.46 for UserPromptSubmit, PostToolUse and Stop.
        // The international build has not been checked there yet.
        launch: PerOs {
            macos: Support::Verified(Launch::Command),
            windows,
            linux: Support::Unverified(Launch::Command),
        },
    }
}

pub static TRAE: Hooks = hooks(&[".trae"], Support::Unverified(Launch::PowerShellLine));
pub static TRAE_CN: Hooks = hooks(&[".trae-cn"], Support::Verified(Launch::PowerShellLine));

/// TRAE runs the hooks in its settings file only once the user turns its
/// global hooks on (Settings → Hooks, after a security prompt). In its
/// sandbox mode the user's folders are read-only to a hook, so the events
/// reach Agent HUD only while it runs (`platform::hooks`, `handed_event`).
pub static SETUP: Setup = Setup {
    clients: &["trae", "trae-cn"],
    step,
    asks_again: false,
};

fn step(name: &str) -> String {
    tr!(
        "{{name}} runs these hooks once you turn on its global hooks in {{name}} Settings → Hooks. When they run in its sandbox, they reach Agent HUD only while it is open.",
        name = name
    )
}

/// TRAE runs Claude Code's hooks too once the user imports them, with its
/// own payloads (`process::runs_imported`).
pub static IMPORTS: Imported = Imported {
    by: "trae",
    from: &["claude"],
    rule: super::process::runs_imported,
};

/// The folder a callback ran for: the first workspace root, else its folder.
fn workspace(payload: &Value) -> Option<String> {
    text(&payload["workspace_roots"][0])
        .or_else(|| text(&payload["cwd"]))
        .map(str::to_owned)
}

/// A prompt, or a tool call that finished, in a running turn. TRAE names no
/// turn, so the session's turn in flight is the session itself.
fn began(payload: &Value) -> Option<Began> {
    let session = text(&payload["session_id"])?;
    Some(Began {
        session: session.into(),
        turn: session.into(),
        workspace: workspace(payload),
        // TRAE's wait is its permission notification (`attention`).
        waiting: false,
    })
}

/// The `Stop` that ends a turn. It carries the last reply but no turn, model
/// or tokens.
fn completed(payload: &Value, now_ms: i64) -> Option<Completed> {
    stop(payload, now_ms, false).map(|mut done| {
        done.workspace = workspace(payload);
        done
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_event;
    use serde_json::json;

    const NOW: i64 = 1_760_000_000_000;

    fn hook_event(source: &str, flag: &str, payload: &Value) -> Option<crate::HookEvent> {
        parse_event(source, flag, payload, NOW).unwrap()
    }

    #[test]
    fn trae_hooks_launch_as_a_powershell_line_with_cn_verified() {
        for (hooks, source, windows) in [
            (&TRAE, "trae", "unverified"),
            (&TRAE_CN, "trae-cn", "live-verified"),
        ] {
            assert_eq!(hooks.launch.macos.label(), "live-verified");
            assert_eq!(hooks.launch.windows.label(), windows);
            assert_eq!(hooks.launch.linux.label(), "unverified");
            assert!(matches!(hooks.launch.macos.value(), Some(Launch::Command)));
            assert!(matches!(
                hooks.launch.windows.value(),
                Some(Launch::PowerShellLine)
            ));
            assert!(matches!(hooks.launch.linux.value(), Some(Launch::Command)));

            // One PowerShell-style line: the path stays quoted as a literal
            // and the flag and client stay at its end.
            let executable = r"C:\Users\O'Brien\Agent HUD\agent-hud.exe";
            let handler =
                crate::windows_hook_handler(source, "--completion-hook", executable).unwrap();
            let expected = format!(
                r"& 'C:\Users\O''Brien\Agent HUD\agent-hud.exe' --completion-hook {source}"
            );
            assert_eq!(handler["type"], "command");
            assert_eq!(handler["command"].as_str(), Some(expected.as_str()));
            assert!(handler.get("args").is_none());
            assert!(handler.get("commandWindows").is_none());
        }
    }

    #[test]
    fn trae_prompts_and_tool_calls_run_its_session_and_stop_ends_it() {
        for source in ["trae", "trae-cn"] {
            for event_name in ["UserPromptSubmit", "PostToolUse"] {
                let payload = json!({
                    "session_id": "trae-session-1",
                    "cwd": r"C:\Users\me\project-from-cwd",
                    "workspace_roots": [r"C:\Users\me\project", r"C:\Users\me\other"],
                    "hook_event_name": event_name,
                    "prompt": "Fix the failing test",
                });
                let event = hook_event(source, "--completion-hook", &payload).unwrap();
                assert_eq!(event.kind, "session-observation", "{source}:{event_name}");
                assert_eq!(event.session_id, format!("{source}:trae-session-1"));
                assert_eq!(event.data["state"], "running");
                assert_eq!(event.data["turnId"], "trae-session-1");
                assert_eq!(event.data["workspace"], r"C:\Users\me\project");
            }

            let stop = json!({
                "session_id": "trae-session-1",
                "cwd": r"C:\Users\me\project-from-cwd",
                "workspace_roots": [r"C:\Users\me\project"],
                "hook_event_name": "Stop",
                "last_assistant_message": "Done.",
            });
            let done = hook_event(source, "--completion-hook", &stop).unwrap();
            assert_eq!(done.kind, "completion");
            assert_eq!(done.session_id, format!("{source}:trae-session-1"));
            assert_eq!(done.data["workspace"], r"C:\Users\me\project");
        }
    }

    #[test]
    fn trae_workspace_falls_back_to_cwd_and_allows_no_workspace() {
        for source in ["trae", "trae-cn"] {
            for roots in [
                json!(null),
                json!([]),
                json!([""]),
                json!([7]),
                json!([null]),
            ] {
                let payload = json!({
                    "session_id": "s1",
                    "cwd": r"C:\Users\me\project",
                    "workspace_roots": roots.clone(),
                    "hook_event_name": "UserPromptSubmit",
                    "prompt": "hi",
                });
                let event = hook_event(source, "--completion-hook", &payload).unwrap();
                assert_eq!(event.data["workspace"], r"C:\Users\me\project", "{roots}");
            }
            for cwd in [json!(null), json!("")] {
                let payload = json!({
                    "session_id": "s1",
                    "cwd": cwd.clone(),
                    "hook_event_name": "Stop",
                });
                let event = hook_event(source, "--completion-hook", &payload).unwrap();
                assert!(event.data["workspace"].is_null());
            }
        }
    }

    #[test]
    fn trae_ignores_other_events_and_payloads_without_a_session() {
        // PreToolUse is not a begin event; names and their case must match.
        for name in [
            "PreToolUse",
            "stop",
            "UserPromptSubmit ",
            "Notification",
            "",
        ] {
            let payload = json!({
                "session_id": "s1",
                "cwd": r"C:\work",
                "hook_event_name": name,
                "prompt": "hi",
            });
            for source in ["trae", "trae-cn"] {
                assert!(
                    hook_event(source, "--completion-hook", &payload).is_none(),
                    "{source}:{name:?}"
                );
            }
        }
        // No session id, or one that is empty or not text: nothing to record.
        for session in [json!(null), json!(""), json!(7)] {
            for name in ["UserPromptSubmit", "PostToolUse", "Stop"] {
                let payload = json!({
                    "session_id": session.clone(),
                    "cwd": r"C:\work",
                    "hook_event_name": name,
                });
                for source in ["trae", "trae-cn"] {
                    assert!(
                        hook_event(source, "--completion-hook", &payload).is_none(),
                        "{source}:{name}: {session}"
                    );
                }
            }
        }
        // An empty object, and a payload that is no object at all.
        assert!(hook_event("trae", "--completion-hook", &json!({})).is_none());
        assert!(parse_event("trae", "--completion-hook", &json!([]), NOW).is_err());
        assert!(parse_event("trae-cn", "--completion-hook", &json!("Stop"), NOW).is_err());
    }

    #[test]
    fn trae_permission_prompt_waits_under_its_prefixed_session_id() {
        for source in ["trae", "trae-cn"] {
            let payload = json!({
                "session_id": "s1",
                "cwd": r"C:\work",
                "workspace_roots": [r"C:\work"],
                "hook_event_name": "Notification",
                "notification_type": "permission_prompt",
                "message": "RunCommand needs your confirmation",
            });
            let event = hook_event(source, "--attention-hook", &payload).unwrap();
            assert_eq!(event.kind, "attention");
            assert_eq!(event.session_id, format!("{source}:s1"));
            assert_eq!(event.data["message"], "RunCommand needs your confirmation");
            // Without a session id, there is no session to mark waiting.
            let mut missing = payload.clone();
            missing.as_object_mut().unwrap().remove("session_id");
            assert!(hook_event(source, "--attention-hook", &missing).is_none());
        }
    }
}
