use super::*;
/// Inspects a user-selected directory for an optional `agent.json` manifest
/// to prefill the Settings "Add local Agent" confirmation card.
pub fn inspect_directory(dir: &Path) -> Result<InspectedDirectory, String> {
    if !dir.is_dir() {
        return Err("Choose an existing folder".into());
    }
    let canonical = dir
        .canonicalize()
        .map_err(|e| format!("Folder is unavailable: {e}"))?;
    let basename = canonical
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("Local Agent")
        .to_owned();
    let directory = canonical.to_string_lossy().into_owned();
    let manifest_path = canonical.join("agent.json");
    if !manifest_path.is_file() {
        return Ok(InspectedDirectory {
            directory,
            name: basename,
            icon: None,
            command: None,
            manifest_id: None,
        });
    }
    let Ok(bytes) = fs::read(&manifest_path) else {
        return Ok(InspectedDirectory {
            directory,
            name: basename,
            icon: None,
            command: None,
            manifest_id: None,
        });
    };
    let Ok(manifest) = serde_json::from_slice::<AgentManifest>(&bytes) else {
        return Ok(InspectedDirectory {
            directory,
            name: basename,
            icon: None,
            command: None,
            manifest_id: None,
        });
    };
    let name = manifest
        .name
        .as_deref()
        .map(str::trim)
        .filter(|s| custom::valid_name(s))
        .map(str::to_owned)
        .unwrap_or(basename);
    let icon = manifest
        .icon
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(|raw| resolve_icon(&canonical, raw));
    let command = resolve_command(&canonical, manifest.command.trim()).map(|_| {
        if manifest.args.is_empty() {
            manifest.command.trim().to_owned()
        } else {
            format!("{} {}", manifest.command.trim(), manifest.args.join(" "))
        }
    });
    let manifest_id = manifest
        .id
        .as_deref()
        .map(str::trim)
        .filter(|id| custom::valid_id(id))
        .map(str::to_owned);
    Ok(InspectedDirectory {
        directory,
        name,
        icon,
        command,
        manifest_id,
    })
}
