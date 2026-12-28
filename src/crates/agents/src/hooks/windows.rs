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

/// Render one handler using the client's Windows launch contract, optionally
/// propagating a custom `AGENTHUD_DATA_DIR` into PowerShell hook commands.
pub fn windows_hook_handler_with_data_dir(
    source: &str,
    flag: &str,
    executable: &str,
    data_dir: Option<&str>,
) -> Result<Value, String> {
    let (source, hooks) = hooks_of(source)?;
    if executable.is_empty() || executable.contains(['\r', '\n', '\0']) {
        return Err("The Windows hook executable path is invalid".into());
    }
    if let Some(dir) = data_dir {
        if dir.is_empty() || dir.contains(['\r', '\n', '\0']) {
            return Err("The Windows hook AGENTHUD_DATA_DIR path is invalid".into());
        }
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
            let mut path = String::new();
            for ch in executable.chars() {
                if matches!(ch, '\'' | '\u{2018}' | '\u{2019}' | '\u{201a}' | '\u{201b}') {
                    path.push(ch);
                }
                path.push(ch);
            }
            let command = format!(
                "& {{ $OutputEncoding = [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false); $input | & '{path}' @args }} {flag} {source}"
            );
            Ok(json!({"command": command}))
        }
        Some(Launch::PowerShell) => Ok(json!({
            "type": "command",
            "command": format!("'{}' {flag} {source}", executable.replace('\'', "'\\''")),
            "commandWindows": powershell(executable, flag, source, data_dir)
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
            .map(|path| windows_hook_handler_with_data_dir(source, flag, path, data_dir))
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
fn powershell(executable: &str, flag: &str, source: &str, data_dir: Option<&str>) -> String {
    use base64::Engine;
    let env_prefix = match data_dir {
        Some(dir) => format!("$env:AGENTHUD_DATA_DIR='{}'; ", dir.replace('\'', "''")),
        None => String::new(),
    };
    let script = format!(
        "[Console]::OutputEncoding=[System.Text.UTF8Encoding]::new($false); {env_prefix}& '{}' {flag} {source}",
        executable.replace('\'', "''")
    );
    let bytes = script
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect::<Vec<_>>();
    format!(
        "powershell.exe -NoLogo -NoProfile -NonInteractive -EncodedCommand {}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;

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

    #[test]
    fn remote_callbacks_use_the_same_windows_launch_contract() {
        let executable = r"C:\Users\O'Brien\Agent HUD.exe";
        let claude = windows_hook_handler("claude", "--remote-hook", executable).unwrap();
        assert_eq!(claude["command"], executable);
        assert_eq!(claude["args"], json!(["--remote-hook", "claude"]));
        let codex = windows_hook_handler("codex", "--remote-hook", executable).unwrap();
        let encoded = codex["commandWindows"]
            .as_str()
            .unwrap()
            .split_whitespace()
            .last()
            .unwrap();
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .unwrap();
        let words = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|bytes| u16::from_le_bytes(*bytes))
            .collect::<Vec<_>>();
        let script = String::from_utf16(&words).unwrap();
        assert!(script.ends_with("& 'C:\\Users\\O''Brien\\Agent HUD.exe' --remote-hook codex"));
        assert!(windows_hook_handler("codex", "--remote-hook; exit", executable).is_err());
        assert!(windows_hook_handler("claude", "--remote-hook", "bad\npath").is_err());
    }

    #[test]
    fn powershell_hook_propagates_custom_agenthud_data_dir() {
        let executable = r"D:\AgentHUD\prog\Agent HUD.exe";
        let data_dir = r"D:\O'Brien\数据目录\main";
        let codex = windows_hook_handler_with_data_dir(
            "codex",
            "--remote-hook",
            executable,
            Some(data_dir),
        )
        .unwrap();
        let encoded = codex["commandWindows"]
            .as_str()
            .unwrap()
            .split_whitespace()
            .last()
            .unwrap();
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .unwrap();
        let words = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|bytes| u16::from_le_bytes(*bytes))
            .collect::<Vec<_>>();
        let script = String::from_utf16(&words).unwrap();
        assert_eq!(
            script,
            "[Console]::OutputEncoding=[System.Text.UTF8Encoding]::new($false); \
             $env:AGENTHUD_DATA_DIR='D:\\O''Brien\\数据目录\\main'; \
             & 'D:\\AgentHUD\\prog\\Agent HUD.exe' --remote-hook codex"
        );
        assert!(windows_hook_handler_with_data_dir(
            "codex",
            "--remote-hook",
            executable,
            Some("bad\ndata_dir")
        )
        .is_err());
        assert!(
            windows_hook_handler_with_data_dir("codex", "--remote-hook", executable, Some(""))
                .is_err()
        );

        // Round-trip via patch_configuration_for_windows_with_data_dir
        let installed = patch_configuration_for_windows_with_data_dir(
            "codex",
            "--permission-hook",
            &json!({}),
            Some(executable),
            Some(data_dir),
        )
        .unwrap();
        assert_eq!(
            installed,
            patch_configuration_for_windows_with_data_dir(
                "codex",
                "--permission-hook",
                &installed,
                Some(executable),
                Some(data_dir),
            )
            .unwrap()
        );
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
}
