use super::{InstallContext, FLAG};
use serde_json::{json, Value};
use std::path::Path;

fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

pub(super) fn callback(
    context: &InstallContext,
    data: &Path,
    settings: &Path,
) -> Result<String, String> {
    let path = |path: &Path| {
        path.to_str()
            .filter(|text| !text.contains('\0'))
            .map(quote)
            .ok_or_else(|| "The callback path is not valid UTF-8".to_owned())
    };
    if !data.is_absolute() {
        return Err("The callback data directory must be absolute".into());
    }
    Ok(format!(
        "{} {FLAG} {} {}",
        path(&context.executable)?,
        path(data)?,
        path(settings)?
    ))
}

fn original_renderer(value: &Value) -> Result<&str, String> {
    if !value.is_object() || (!value["type"].is_null() && value["type"] != "command") {
        return Err("The existing CLI statusLine must be a command object".into());
    }
    value["command"]
        .as_str()
        .filter(|command| !command.trim().is_empty() && !command.contains('\0'))
        .ok_or_else(|| "The existing CLI statusLine command is unavailable".into())
}

pub(super) fn installed_line(original: Option<&Value>, callback: &str) -> Result<Value, String> {
    match original {
        Some(original) if original.is_object() && original["enabled"] == false => {
            // Connecting enables collection, not a previously disabled renderer.
            // The built-in line remains visible; the exact disabled object is
            // retained in our metadata and restored when disconnecting.
            let mut installed = original.clone();
            installed["enabled"] = json!(true);
            installed["type"] = json!("command");
            installed["command"] = json!(format!("{callback} >/dev/null 2>&1 || :"));
            installed["stack_with_default"] = json!(true);
            Ok(installed)
        }
        Some(original) => {
            let renderer = original_renderer(original)?;
            // A sentinel preserves trailing newlines through POSIX command
            // substitution. The payload stays in memory; no private stdin file.
            let command = format!(
                "agent_hud_input=$(cat; printf '.'); agent_hud_input=${{agent_hud_input%.}}; printf '%s' \"$agent_hud_input\" | {callback} >/dev/null 2>&1; printf '%s' \"$agent_hud_input\" | /bin/sh -c {}",
                quote(renderer),
            );
            let mut installed = original.clone();
            installed["command"] = json!(command);
            Ok(installed)
        }
        None => Ok(
            json!({"type":"command","command":format!("{callback} >/dev/null 2>&1 || :"),"stack_with_default":true}),
        ),
    }
}
