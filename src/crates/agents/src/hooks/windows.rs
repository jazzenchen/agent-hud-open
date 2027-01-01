//! Windows launch forms with explicit documented argv/shell contracts. A client
//! whose Windows launch is unsupported is refused instead of getting a POSIX
//! command there.
use super::configuration::{configuration, patch_configuration};
use super::{hooks_of, Launch, Layout};
use serde_json::{json, Value};

/// Render one handler using the client's Windows launch contract. Both public
/// callbacks and product-specific callbacks use this representation.
pub fn windows_hook_handler(source: &str, flag: &str, executable: &str) -> Result<Value, String> {
    windows_hook_handler_with_data_dir(source, flag, executable, None)
}

fn windows_hook_handler_with_data_dir(
    source: &str,
    flag: &str,
    executable: &str,
    data_dir: Option<&str>,
) -> Result<Value, String> {
    let (source, hooks) = hooks_of(source)?;
    if executable.is_empty() || executable.contains(['\r', '\n', '\0']) {
        return Err("The Windows hook executable path is invalid".into());
    }
    if !flag.starts_with("--")
        || flag.len() <= 2
        || !flag
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte == b'-')
    {
        return Err("The Windows hook flag is invalid".into());
    }
    match hooks.launch.windows.value() {
        Some(Launch::Command) => Ok(json!({
            "type": "command",
            "command": format!("'{}' {flag} {source}", executable.replace('\'', "'\\''"))
        })),
        Some(Launch::CommandArgs) => Ok(json!({
            "type": "command", "command": executable, "args": [flag, source]
        })),
        Some(Launch::Process) => Ok(json!({
            "type": "process", "command": executable, "args": [flag, source]
        })),
        Some(Launch::ExecArgs) => Ok(json!({"exec": executable, "args": [flag, source]})),
        Some(Launch::PowerShellPipeline) => {
            // Cursor supplies the left-hand side of this pipeline. Windows
            // PowerShell otherwise turns non-ASCII stdin into question marks.
            // Keep the flag and source last so the existing ownership checks
            // can find, update and remove just our commands.
            let path = powershell_literal(executable);
            let command = format!(
                "& {{ $OutputEncoding = [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false); $input | & '{path}' @args }} {flag} {source}"
            );
            Ok(json!({"command": command}))
        }
        Some(Launch::PowerShell) => Ok(json!({
            "type": "command",
            "command": format!("'{}' {flag} {source}", executable.replace('\'', "'\\''")),
            "commandWindows": powershell(executable, flag, source, data_dir)?
        })),
        Some(Launch::PowerShellLine) => Ok(json!({
            "type": "command",
            "command": powershell_line(executable, flag, source, data_dir)?
        })),
        _ => Err(format!("{source} has no verified Windows hook launch contract; its configuration was not changed")),
    }
}

pub fn patch_configuration_for_windows(
    source: &str,
    flag: &str,
    current: &Value,
    executable: Option<&str>,
) -> Result<Value, String> {
    patch_configuration_for_windows_with_data_dir(source, flag, current, executable, None)
}

pub fn patch_configuration_for_windows_with_data_dir(
    source: &str,
    flag: &str,
    current: &Value,
    executable: Option<&str>,
    data_dir: Option<&str>,
) -> Result<Value, String> {
    let description = configuration(source, flag)?;
    let source = description.source.as_str();
    let (_, hooks) = hooks_of(source)?;
    let launch = hooks.launch.windows.value();
    if launch.is_none() && executable.is_some() {
        return Err(format!("{source} has no verified Windows hook launch contract; its configuration was not changed"));
    }
    // Cursor uses flat, untyped handlers. Let the existing version-1
    // patcher preserve other hooks, timeout values and unknown fields.
    if matches!(launch, Some(Launch::PowerShellPipeline)) {
        let handler = executable
            .map(|path| windows_hook_handler(source, flag, path))
            .transpose()?;
        let command = handler.as_ref().and_then(|h| h["command"].as_str());
        return patch_configuration(source, flag, current, command);
    }
    // A client launched with `exec` lists its handlers under the event; the
    // others group them.
    let exec = matches!(launch, Some(Launch::ExecArgs));
    let nested = matches!(hooks.layout, Layout::NestedGroups);
    let mut current = current.clone();
    // Reduce only our exact argument-list handlers (`exec` or `command` with
    // our flag and client) to the same owned-command model used for
    // install/update/uninstall. Foreign ones stay untouched.
    for event in &description.events {
        if let Some(groups) = event_groups(&mut current, nested, event) {
            if exec {
                for handler in groups {
                    normalize(handler, source, flag, "bash");
                }
            } else {
                for group in groups {
                    if let Some(handlers) = group.get_mut("hooks").and_then(Value::as_array_mut) {
                        for handler in handlers {
                            normalize(handler, source, flag, "command");
                        }
                    }
                }
            }
        }
    }
    let marker =
        executable.map(|path| format!("'{}' {flag} {source}", path.replace('\'', "'\\''")));
    let mut updated = patch_configuration(source, flag, &current, marker.as_deref())?;
    let Some(executable) = executable else {
        return Ok(updated);
    };
    let windows_handler = windows_hook_handler_with_data_dir(source, flag, executable, data_dir)?;
    for event in &description.events {
        if let Some(groups) = event_groups(&mut updated, nested, event) {
            if exec {
                for handler in groups {
                    if handler["bash"].as_str() == marker.as_deref() {
                        let fields = handler.as_object_mut().unwrap();
                        fields.remove("bash");
                        fields.remove("powershell");
                        fields.remove("command");
                        fields.extend(windows_handler.as_object().unwrap().clone());
                    }
                }
            } else {
                for group in groups {
                    if let Some(handlers) = group.get_mut("hooks").and_then(Value::as_array_mut) {
                        for handler in handlers {
                            if handler["command"].as_str() != marker.as_deref() {
                                continue;
                            }
                            handler
                                .as_object_mut()
                                .unwrap()
                                .extend(windows_handler.as_object().unwrap().clone());
                        }
                    }
                }
            }
        }
    }
    Ok(updated)
}
/// The groups an event lists in a settings file: under `hooks.events` for a
/// client with a nested layout (ZCode), under `hooks` for the others.
fn event_groups<'a>(root: &'a mut Value, nested: bool, event: &str) -> Option<&'a mut Vec<Value>> {
    let hooks = root.get_mut("hooks")?;
    let events = if nested {
        hooks.get_mut("events")?
    } else {
        hooks
    };
    events.get_mut(event).and_then(Value::as_array_mut)
}
fn normalize(handler: &mut Value, source: &str, flag: &str, key: &str) {
    if handler["args"] != json!([flag, source]) {
        return;
    }
    let path = handler[if key == "bash" { "exec" } else { "command" }]
        .as_str()
        .filter(|p| !p.is_empty())
        .map(str::to_owned);
    let Some(path) = path else {
        return;
    };
    let Some(fields) = handler.as_object_mut() else {
        return;
    };
    fields.remove("exec");
    fields.remove("args");
    // An argument-list handler keeps its own runner only until the owned
    // command replaces it; a `process` one would otherwise carry a shell
    // command it cannot start.
    if fields.get("type").and_then(Value::as_str) == Some("process") {
        fields.insert("type".into(), json!("command"));
    }
    fields.insert(key.into(), json!(format!("'{path}' {flag} {source}")));
}
/// PowerShell treats curly single quotes as delimiters too.
fn powershell_literal(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for ch in value.chars() {
        if matches!(ch, '\'' | '\u{2018}' | '\u{2019}' | '\u{201a}' | '\u{201b}') {
            escaped.push(ch);
        }
        escaped.push(ch);
    }
    escaped
}

const RUN: &str = "powershell.exe -NoLogo -NoProfile -NonInteractive -EncodedCommand ";
const OUTPUT: &str = "[Console]::OutputEncoding=[System.Text.UTF8Encoding]::new($false); ";

/// Windows Codex reports the effective command to hooks/list. Only unwrap
/// the form we emit, for display. Never run it or change a hook's trust.
pub(super) fn powershell_script(command: &str) -> Option<String> {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(command.strip_prefix(RUN)?)
        .ok()?;
    let (words, tail) = bytes.as_chunks::<2>();
    if !tail.is_empty() {
        return None;
    }
    let script = String::from_utf16(
        &words
            .iter()
            .copied()
            .map(u16::from_le_bytes)
            .collect::<Vec<_>>(),
    )
    .ok()?;
    script.starts_with(OUTPUT).then_some(script)
}

fn powershell_line(
    executable: &str,
    flag: &str,
    source: &str,
    data_dir: Option<&str>,
) -> Result<String, String> {
    let env_prefix = match data_dir {
        Some(dir) if dir.is_empty() || dir.contains(['\r', '\n', '\0']) => {
            return Err("The Windows hook AGENTHUD_DATA_DIR path is invalid".into());
        }
        Some(dir) => format!(
            "$env:{}='{}'; ",
            crate::DATA_DIR_VARIABLE,
            powershell_literal(dir)
        ),
        None => String::new(),
    };
    Ok(format!(
        "{env_prefix}& '{}' {flag} {source}",
        powershell_literal(executable)
    ))
}

fn powershell(
    executable: &str,
    flag: &str,
    source: &str,
    data_dir: Option<&str>,
) -> Result<String, String> {
    use base64::Engine;
    let line = powershell_line(executable, flag, source, data_dir)?;
    let script = format!("{OUTPUT}{line}");
    let bytes = script
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect::<Vec<_>>();
    Ok(format!(
        "{RUN}{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_flat_hooks_round_trip_without_touching_other_handlers() {
        let flag = "--completion-hook";
        let other = json!({"command": "other.exe", "timeout": 30});
        let current = json!({"version": 1, "hooks": {"stop": [other.clone()], "extra": []}});
        let patch = |value: &Value, path| {
            patch_configuration_for_windows("cursor", flag, value, path).unwrap()
        };
        let path = r"C:\Users\O'Brien\中文 & HUD\agent-hud.exe";
        let installed = patch(&current, Some(path));
        assert_eq!(installed["hooks"]["stop"][0], other);
        let handler = windows_hook_handler("cursor", flag, path).unwrap();
        let line = handler["command"].as_str().unwrap();
        assert!(line.contains(r"'C:\Users\O''Brien\中文 & HUD\agent-hud.exe'"));
        assert!(line.ends_with(" --completion-hook cursor"));
        for event in [
            "stop",
            "beforeSubmitPrompt",
            "postToolUse",
            "afterAgentResponse",
        ] {
            let group = installed["hooks"][event].as_array().unwrap();
            assert_eq!(
                group.last().unwrap(),
                &json!({"command": line, "timeout": 5})
            );
        }
        assert_eq!(installed, patch(&installed, Some(path)));
        let moved = patch(&installed, Some(r"D:\New\agent-hud.exe"));
        assert!(!moved.to_string().contains("Brien"));
        assert_eq!(patch(&moved, None), current);
        assert!(patch_configuration_for_windows(
            "cursor",
            flag,
            &json!({"version": 2}),
            Some(path)
        )
        .is_err());
        assert!(
            patch_configuration_for_windows("cursor", flag, &current, Some("bad\npath")).is_err()
        );
    }

    fn decoded_script(handler: &Value) -> String {
        powershell_script(handler["commandWindows"].as_str().unwrap()).unwrap()
    }

    #[test]
    fn remote_callbacks_use_the_same_windows_launch_contract() {
        let executable = r"C:\Users\O'Brien\Agent HUD.exe";
        let claude = windows_hook_handler("claude", "--remote-hook", executable).unwrap();
        assert_eq!(claude["command"], executable);
        assert_eq!(claude["args"], json!(["--remote-hook", "claude"]));
        let codex = windows_hook_handler("codex", "--remote-hook", executable).unwrap();
        assert_eq!(
            decoded_script(&codex),
            r"[Console]::OutputEncoding=[System.Text.UTF8Encoding]::new($false); & 'C:\Users\O''Brien\Agent HUD.exe' --remote-hook codex"
        );
        assert!(windows_hook_handler("codex", "--remote-hook; exit", executable).is_err());
        assert!(windows_hook_handler("claude", "--remote-hook", "bad\npath").is_err());
    }

    #[test]
    fn powershell_hook_follows_the_custom_data_dir_without_touching_other_handlers() {
        let executable = r"D:\AgentHUD\Agent HUD.exe";
        let data_dir = r"D:\O'Brien\下一个’s $folder\main";
        let original = json!({"hooks":{"SessionStart":[{"hooks":[{
            "type":"command", "command":"other.exe", "commandWindows":"other-win.exe"
        }]}]}});
        let patch = |current: &Value, path, dir| {
            patch_configuration_for_windows_with_data_dir(
                "codex",
                "--session-origin-hook",
                current,
                path,
                dir,
            )
        };
        let plain = patch(&original, Some(executable), None).unwrap();
        let custom = patch(&plain, Some(executable), Some(data_dir)).unwrap();
        for event in ["SessionStart", "UserPromptSubmit"] {
            let groups = custom["hooks"][event].as_array().unwrap();
            let handler = &groups.last().unwrap()["hooks"][0];
            assert_eq!(
                decoded_script(handler),
                r"[Console]::OutputEncoding=[System.Text.UTF8Encoding]::new($false); $env:AGENTHUD_DATA_DIR='D:\O''Brien\下一个’’s $folder\main'; & 'D:\AgentHUD\Agent HUD.exe' --session-origin-hook codex"
            );
        }
        assert_eq!(
            custom,
            patch(&custom, Some(executable), Some(data_dir)).unwrap()
        );
        let moved = patch(&custom, Some(executable), Some(r"E:\new")).unwrap();
        assert_ne!(moved, custom);
        assert_eq!(
            moved,
            patch(&original, Some(executable), Some(r"E:\new")).unwrap()
        );
        assert_eq!(plain, patch(&moved, Some(executable), None).unwrap());
        assert_eq!(original, patch(&custom, None, Some(data_dir)).unwrap());
        for dir in ["", "bad\ndir", "bad\rdir", "bad\0dir"] {
            assert!(patch(&original, Some(executable), Some(dir)).is_err());
        }
    }

    /// WorkBuddy runs hooks through Git Bash on Windows, so its handler is the
    /// same POSIX command line as on macOS, with no PowerShell or args form.
    #[test]
    fn a_posix_command_client_launches_through_git_bash_on_windows() {
        let executable = r"C:\Users\O'Brien\Agent HUD.exe";
        let workbuddy = windows_hook_handler("workbuddy", "--permission-hook", executable).unwrap();
        assert_eq!(workbuddy["type"], "command");
        assert_eq!(
            workbuddy["command"],
            r"'C:\Users\O'\''Brien\Agent HUD.exe' --permission-hook workbuddy"
        );
        assert!(workbuddy.get("commandWindows").is_none());
        assert!(workbuddy.get("args").is_none());
    }

    /// ZCode starts a `process` handler from its argument list, with no shell
    /// to quote for: a path with an apostrophe in it goes in as it is.
    #[test]
    fn a_process_client_launches_from_its_arguments_on_windows() {
        let executable = r"C:\Users\O'Brien\Agent HUD.exe";
        let zcode = windows_hook_handler("zcode", "--permission-hook", executable).unwrap();
        assert_eq!(
            zcode,
            json!({
                "type": "process",
                "command": executable,
                "args": ["--permission-hook", "zcode"],
            })
        );
    }

    /// TRAE CN 3.4.46 ignores `args` and cuts an unquoted path at its first
    /// space. Its handler is one PowerShell-style line, with the path quoted
    /// as a PowerShell literal: spaces, straight and curly single quotes, and
    /// CJK all stay in that one string.
    #[test]
    fn trae_launches_a_single_powershell_line_on_windows() {
        let executable = r"C:\Users\O'Brien\中文‘目录’\Agent HUD\Agent HUD.exe";
        let quoted = r"C:\Users\O''Brien\中文‘‘目录’’\Agent HUD\Agent HUD.exe";
        for source in ["trae", "trae-cn"] {
            let handler = windows_hook_handler(source, "--completion-hook", executable).unwrap();
            assert_eq!(
                handler,
                json!({
                    "type": "command",
                    "command": format!("& '{quoted}' --completion-hook {source}"),
                })
            );
        }
        assert_eq!(
            windows_hook_handler("trae-cn", "--attention-hook", executable).unwrap(),
            json!({
                "type": "command",
                "command": format!("& '{quoted}' --attention-hook trae-cn"),
            })
        );
    }

    #[test]
    fn trae_uses_the_huds_data_dir_and_still_recognizes_its_own_command() {
        let current = json!({"version": 1, "hooks": {"Notification": [
            {"hooks": [{"type": "command", "command": "other.exe"}]}
        ]}});
        let patch = |settings: &Value, path, dir| {
            patch_configuration_for_windows_with_data_dir(
                "trae-cn",
                "--attention-hook",
                settings,
                path,
                dir,
            )
        };
        let path = Some(r"C:\Agent HUD\agent-hud.exe");
        let dir = Some(r"D:\O'Brien\用户 $data");
        let updated = patch(&current, path, dir).unwrap();
        assert_eq!(
            updated["hooks"]["Notification"][1]["hooks"][0]["command"],
            r"$env:AGENTHUD_DATA_DIR='D:\O''Brien\用户 $data'; & 'C:\Agent HUD\agent-hud.exe' --attention-hook trae-cn"
        );
        assert_eq!(patch(&updated, path, dir).unwrap(), updated);
        assert_eq!(
            patch(&updated, path, None).unwrap(),
            patch(&current, path, None).unwrap()
        );
        assert_eq!(patch(&updated, None, None).unwrap(), current);
        assert!(patch(&current, path, Some("bad\ndir")).is_err());
    }

    /// The old `command` + `args` handler migrates to the single line; a
    /// fresh install, repeated update, moved copy and removal all keep other
    /// handlers, groups and settings as they were.
    #[test]
    fn trae_migrates_old_args_and_round_trips_its_powershell_line() {
        let flag = "--completion-hook";
        let path = r"C:\Users\O'Brien\Agent HUD\agent-hud.exe";
        let line = |executable: &str, source: &str| {
            format!("& '{}' {flag} {source}", executable.replace('\'', "''"))
        };
        let foreign_group = json!({
            "matcher": "Bash",
            "hooks": [{"type": "command", "command": "other.exe", "timeout": 9}],
        });
        let old_args = |source: &str| {
            json!({
                "hooks": {
                    "Stop": [
                        {"hooks": [{
                            "type": "command",
                            "command": path,
                            "args": [flag, source],
                            "timeout": 7,
                        }]},
                        foreign_group.clone(),
                    ],
                    "UserPromptSubmit": [
                        {"hooks": [{
                            "type": "command",
                            "command": path,
                            "args": [flag, source],
                            "timeout": 5,
                        }]},
                    ],
                    "PostToolUse": [
                        {"hooks": [{
                            "type": "command",
                            "command": path,
                            "args": [flag, source],
                            "timeout": 5,
                        }]},
                    ],
                },
                "other": {"kept": true},
            })
        };
        let removed = json!({
            "hooks": {"Stop": [foreign_group.clone()]},
            "other": {"kept": true},
        });
        for source in ["trae", "trae-cn"] {
            let patch = |value: &Value, executable| {
                patch_configuration_for_windows(source, flag, value, executable)
            };
            let fresh = patch(&json!({}), Some(path)).unwrap();
            assert_eq!(
                fresh["hooks"]["Stop"][0]["hooks"][0]["command"].as_str(),
                Some(line(path, source).as_str())
            );
            assert!(fresh["hooks"]["Stop"][0]["hooks"][0].get("args").is_none());
            assert_eq!(patch(&fresh, Some(path)).unwrap(), fresh);

            let original = old_args(source);
            let installed = patch(&original, Some(path)).unwrap();
            for event in ["Stop", "UserPromptSubmit", "PostToolUse"] {
                let groups = installed["hooks"][event].as_array().unwrap();
                let own = groups
                    .iter()
                    .find(|group| group["hooks"][0]["command"] != "other.exe")
                    .unwrap();
                assert_eq!(own["hooks"][0]["type"], "command");
                assert_eq!(
                    own["hooks"][0]["command"].as_str(),
                    Some(line(path, source).as_str())
                );
                assert!(own["hooks"][0].get("args").is_none(), "{installed}");
            }
            assert_eq!(installed["hooks"]["Stop"][1], foreign_group);
            assert_eq!(installed["other"], original["other"]);
            assert_eq!(patch(&installed, Some(path)).unwrap(), installed);
            let moved_path = r"D:\New\Agent HUD\agent-hud.exe";
            let moved = patch(&installed, Some(moved_path)).unwrap();
            assert!(!moved.to_string().contains("O'Brien"));
            let moved_line = line(moved_path, source);
            assert_eq!(
                moved["hooks"]["Stop"][0]["hooks"][0]["command"].as_str(),
                Some(moved_line.as_str())
            );
            assert_eq!(patch(&moved, None).unwrap(), removed);
            assert_eq!(patch(&json!({}), None).unwrap(), json!({}));
        }
    }
}
