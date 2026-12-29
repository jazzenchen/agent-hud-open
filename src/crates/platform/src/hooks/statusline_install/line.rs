//! What Agent HUD writes into one CLI settings file: a status line that
//! hands agy's report to the callback without replacing the user's output,
//! the record that undoes it, and the plan for that file.
use super::super::{install, InstallContext};
use super::command::{callback, installed_line};
use super::{configuration, conflict, FileChange, FLAG, METADATA};
use serde_json::{json, Value};
use std::path::Path;

fn metadata(original: Option<&Value>, installed: &Value, callback: &str, created: bool) -> Value {
    json!({"version":1,"callback":callback,"createdSettings":created,"hadStatusLine":original.is_some(),"originalStatusLine":original,"installedStatusLine":installed})
}

pub(super) fn plan_file(
    context: &InstallContext,
    data: &Path,
    path: &Path,
    enabled: bool,
) -> Result<Option<FileChange>, String> {
    let target = configuration(path)?;
    let original = install::contents(&target)?;
    let current: Value = match original.as_deref() {
        None | Some([]) => json!({}),
        Some(bytes) => {
            serde_json::from_slice(bytes).map_err(|_| "CLI settings are not valid JSON")?
        }
    };
    let mut updated = current
        .as_object()
        .cloned()
        .ok_or("CLI settings must be a JSON object")?;
    let command = callback(context, data, &target)?;
    let mut remove_file = false;
    if let Some(owned) = current.get(METADATA) {
        let had = owned["hadStatusLine"].as_bool().ok_or_else(conflict)?;
        let created = owned["createdSettings"].as_bool().ok_or_else(conflict)?;
        let previous = had.then(|| &owned["originalStatusLine"]);
        let installed = installed_line(previous, &command).map_err(|_| conflict())?;
        if *owned != metadata(previous, &installed, &command, created)
            || current.get("statusLine") != Some(&installed)
        {
            return Err(conflict());
        }
        if enabled {
            return Ok(None);
        }
        if let Some(previous) = previous {
            updated.insert("statusLine".into(), previous.clone());
        } else {
            updated.remove("statusLine");
        }
        updated.remove(METADATA);
        remove_file = created && updated.is_empty();
    } else if enabled {
        let previous = current.get("statusLine");
        if previous.is_some_and(|line| {
            line["command"]
                .as_str()
                .is_some_and(|command| command.contains(FLAG))
        }) {
            return Err(conflict());
        }
        let installed = installed_line(previous, &command)?;
        updated.insert(
            METADATA.into(),
            metadata(previous, &installed, &command, original.is_none()),
        );
        updated.insert("statusLine".into(), installed);
    } else {
        return Ok(None);
    }
    let bytes = crate::json_text::rewrite(original.as_deref(), &Value::Object(updated)).unwrap();
    Ok(Some(FileChange {
        configuration: path.to_owned(),
        target,
        original,
        updated: (!remove_file).then_some(bytes),
    }))
}
