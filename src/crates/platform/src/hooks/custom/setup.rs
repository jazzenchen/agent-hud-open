//! Only edit handlers belonging to this registration, using the same bounded
//! reader, layout-preserving JSON editor and atomic replacement as built-ins.
use super::{
    claude::{Claude, EVENTS},
    *,
};
use crate::hooks::{install, InstallContext};
use std::path::PathBuf;

pub(super) fn prepare(
    context: &InstallContext,
    change: &Value,
    id: &str,
    name: &str,
    agents: &BTreeMap<String, Agent>,
) -> Result<Claude, String> {
    install::canonical(context)?;
    let executable = PathBuf::from(change["executable"].as_str().unwrap_or_default());
    if !executable.is_absolute()
        || !crate::os::engine_executable(&executable)
        || executable.canonicalize().ok() == context.executable.canonicalize().ok()
    {
        return Err("Choose an executable agent file".into());
    }
    let directory = Path::new(change["directory"].as_str().unwrap_or_default());
    if !directory.is_absolute() || !directory.is_dir() {
        return Err("Choose an existing configuration directory".into());
    }
    let directory = directory.canonicalize().map_err(|e| e.to_string())?;
    let path = directory.join("settings.json");
    let builtin = agent_hud_agents::ALL
        .iter()
        .filter_map(|a| a.hooks?.settings)
        .flat_map(|s| crate::os::resolve(&context.home, &context.environment, &s))
        .chain([context.home.join(".claude/settings.json")])
        .any(|file| {
            file == path
                || file.canonicalize().is_ok_and(|f| f == path)
                || (file.file_name() == path.file_name()
                    && file
                        .parent()
                        .is_some_and(|p| p.canonicalize().is_ok_and(|d| d == directory)))
        });
    if builtin
        || directory == context.home
        || agents
            .values()
            .any(|a| matches!(a,Agent::Claude(c) if c.directory==directory))
    {
        return Err("Choose a separate configuration directory for this agent".into());
    }
    let icon = match change.get("icon") {
        None | Some(Value::Null) => None,
        Some(v) => {
            let s = v.as_str().map(str::trim).unwrap_or("");
            if s.is_empty() {
                None
            } else if super::valid_icon(s) {
                Some(s.to_owned())
            } else {
                return Err(
                    "Invalid agent icon (expected PNG or WebP data URL up to 64 KiB)".into(),
                );
            }
        }
    };
    let hud = context
        .executable
        .to_str()
        .ok_or("Invalid hook executable")?;
    let command = command::installed(hud, id);
    Ok(Claude {
        name: name.into(),
        executable,
        directory,
        command,
        icon,
    })
}

struct Edit {
    path: PathBuf,
    before: Option<Vec<u8>>,
    after: Vec<u8>,
}

fn edit(agent: &Claude, add: bool) -> Result<Option<Edit>, String> {
    let path = agent.directory.join("settings.json");
    if path.is_symlink()
        || (path.exists() && !path.is_file())
        || (agent.directory.exists()
            && agent.directory.canonicalize().ok().as_ref() != Some(&agent.directory))
    {
        return Err("Expected a regular settings.json in the selected directory".into());
    }
    let before = install::contents(&path)?;
    let original = match before.as_deref() {
        None | Some([]) => json!({}),
        Some(bytes) => serde_json::from_slice(bytes).map_err(|e| format!("settings.json: {e}"))?,
    };
    let mut settings = original.clone();
    let root = settings
        .as_object_mut()
        .ok_or("Expected a settings.json object")?;
    if !add && !root.contains_key("hooks") {
        return Ok(None);
    }
    if add && root.get("disableAllHooks") == Some(&Value::Bool(true)) {
        return Err("Hooks are disabled in settings.json".into());
    }
    let hooks = root
        .entry("hooks")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or("Expected a hooks object")?;
    for &event in EVENTS {
        if !add && !hooks.contains_key(event) {
            continue;
        }
        let groups = hooks
            .entry(event)
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .ok_or_else(|| format!("Expected hooks.{event} to be an array"))?;
        if groups.iter().any(|group| !group["hooks"].is_array()) {
            return Err(format!("Invalid Claude hook group for {event}"));
        }
        let mut found = false;
        groups.retain_mut(|group| {
            let Some(handlers) = group["hooks"].as_array_mut() else {
                return true;
            };
            let count = handlers.len();
            handlers.retain(|h| {
                let ours = h["type"] == "command" && h["command"] == agent.command;
                found |= ours;
                !ours || add
            });
            count == 0 || !handlers.is_empty()
        });
        if add && !found {
            let timeout = if event == "PermissionRequest" {
                86400
            } else {
                10
            };
            let mut group =
                json!({"hooks":[{"type":"command","command":agent.command,"timeout":timeout}]});
            if event == "Notification" {
                group["matcher"] = json!("idle_prompt");
            }
            groups.push(group);
        } else if !add && found && groups.is_empty() {
            hooks.remove(event);
        }
    }
    if !add && hooks.is_empty() && original["hooks"] != json!({}) {
        root.remove("hooks");
    }
    if original == settings {
        return Ok(None);
    }
    let after =
        crate::json_text::rewrite(before.as_deref(), &settings).map_err(|e| e.to_string())?;
    Ok(Some(Edit {
        path,
        before,
        after,
    }))
}

pub(super) fn save(
    agent: Option<&Claude>,
    add: bool,
    persist: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    let Some(edit) = agent.map(|a| edit(a, add)).transpose()?.flatten() else {
        return persist();
    };
    if install::target(&edit.path)? != edit.path || install::contents(&edit.path)? != edit.before {
        return Err("settings.json changed during setup".into());
    }
    install::write_contents(&edit.path, Some(&edit.after))?;
    if let Err(error) = persist() {
        // Roll back only if another editor has not changed the file since.
        if install::target(&edit.path)? != edit.path
            || install::contents(&edit.path)?.as_ref() != Some(&edit.after)
        {
            return Err(format!("{error}. settings.json changed during rollback"));
        }
        install::write_contents(&edit.path, edit.before.as_deref())?;
        return Err(error);
    }
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    #[test]
    fn isolated_install_preserves_other_handlers_and_removes_only_our_own() {
        let root = tempfile::tempdir().unwrap();
        let home = root.path().canonicalize().unwrap();
        let hud = home.join("Agent HUD's app");
        crate::os::stand_in_executable(&hud).unwrap();
        let exe = home.join("custom agent");
        crate::os::stand_in_executable(&exe).unwrap();
        let data = home.join("data");
        let directory = home.join(".testagent");
        fs::create_dir(&directory).unwrap();
        let file = directory.join("settings.json");
        let context = InstallContext {
            home: home.clone(),
            environment: Default::default(),
            executable: hud.clone(),
            canonical_executable: Some(hud),
        };
        let register = |path: &Path| {
            registered_agents(
                &data,
                &json!({"change":{"name":"My Agent","format":"claude","directory":path,"executable":exe}}),
                Some(&context),
            )
        };
        let builtin = home.join(".claude");
        fs::create_dir(&builtin).unwrap();
        assert!(register(&builtin).is_err());
        assert!(!builtin.join("settings.json").exists());
        for bad in [
            "broken",
            r#"{"hooks":{"Stop":{}}}"#,
            r#"{"disableAllHooks":true}"#,
        ] {
            fs::write(&file, bad).unwrap();
            assert!(register(&directory).is_err());
            assert_eq!(fs::read_to_string(&file).unwrap(), bad);
            assert!(registry(&data).unwrap().is_empty());
        }
        let existing = json!({"env":{"OWNER":"test"},"hooks":{"Stop":[{"hooks":[{"type":"command","command":"mine"}]}]}});
        fs::write(&file, existing.to_string()).unwrap();
        settings(
            &data,
            &json!({"change":{"name":"Other","id":"custom-other"}}),
        )
        .unwrap();
        let rows = register(&directory).unwrap();
        assert!(register(&directory).is_err());
        let row = rows
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["name"] == "My Agent")
            .unwrap();
        let id = row["id"].as_str().unwrap();
        assert_eq!(row["directory"], json!(directory));
        let read = || serde_json::from_slice::<Value>(&fs::read(&file).unwrap()).unwrap();
        let mut written = read();
        for event in EVENTS {
            let group = written["hooks"][event].as_array().unwrap().last().unwrap();
            assert!(group["hooks"][0]["command"]
                .as_str()
                .unwrap()
                .ends_with(&format!(" hook {id}")));
        }
        assert_eq!(written["hooks"]["Stop"][0], existing["hooks"]["Stop"][0]);
        written["theme"] = json!("light");
        fs::write(&file, written.to_string()).unwrap();
        settings(&data, &json!({"change":{"id":id,"remove":true}})).unwrap();
        let mut expected = existing;
        expected["theme"] = json!("light");
        assert_eq!(read(), expected);
        assert!(registered(&data, id).is_none());
        assert!(registered(&data, "custom-other").is_some());
    }
    #[test]
    fn failed_registration_rolls_back_and_symlinks_are_untouched() {
        let tmp = tempfile::tempdir().unwrap();
        let directory = tmp.path().canonicalize().unwrap();
        let file = directory.join("settings.json");
        let c = Claude {
            name: "Demo".into(),
            directory: directory.clone(),
            command: "hud hook custom-test".into(),
            executable: "/bin/sh".into(),
            icon: None,
        };
        assert!(save(Some(&c), true, || Err("read-only".into())).is_err());
        assert!(!file.exists());
        let other = directory.join("elsewhere");
        fs::write(&other, "{}").unwrap();
        std::os::unix::fs::symlink(&other, &file).unwrap();
        assert!(save(Some(&c), true, || Ok(())).is_err());
        assert_eq!(fs::read_to_string(other).unwrap(), "{}");
    }
}
