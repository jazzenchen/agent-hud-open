//! The same removal plans drive Settings' read-only inventory and cleanup.
//! A deliberate removal survives launch, including product-owned hooks.
use super::{
    clients::{flags, observed},
    install, observers, Hooks,
};
use serde_json::{json, Value};
use std::{fs, path::Path};

fn marker(data: &Path, id: &str) -> std::path::PathBuf {
    data.join("configuration-paused").join(format!("{id}.off"))
}
pub fn paused(data: &Path, id: &str) -> bool {
    marker(data, id).try_exists().unwrap_or(true)
}

impl Hooks {
    pub fn pause_configuration(&self, id: &str, pause: bool) -> Result<(), String> {
        if agent_hud_agents::brand::by_id(id).is_none() {
            return Err("Unknown agent".into());
        }
        let file = marker(&self.data, id);
        if pause {
            fs::create_dir_all(file.parent().unwrap()).map_err(|e| e.to_string())?;
            fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(file)
                .map_err(|e| e.to_string())?;
        } else if let Err(e) = fs::remove_file(file) {
            if e.kind() != std::io::ErrorKind::NotFound {
                return Err(e.to_string());
            }
        }
        Ok(())
    }

    pub fn configuration_items(&self, id: &str) -> Result<Vec<Value>, String> {
        let flags = flags(id, self.clients.opted_in().iter().any(|s| s == id));
        if flags.is_empty() && !observed(id) {
            return Ok(vec![]);
        }
        let context = self
            .clients
            .context()
            .ok_or_else(install::owner_unavailable)?;
        let mut items = Vec::new();
        if observed(id) {
            match observers::observer_plan(
                context,
                id,
                false,
                Some(&self.data.join("hook-channel")),
            ) {
                Ok(p) => {
                    let current = p.original.as_deref() == Some(p.body.as_bytes());
                    items.push(json!({"kind":"observer","path":p.path,"present":p.changed,"stale":p.changed&&!current,"content":current.then_some(p.body)}));
                }
                Err(e) => items.push(json!({"kind":"observer","error":e})),
            }
        }
        for (flag, wanted) in flags {
            let events = agent_hud_agents::configuration(id, flag)?.events;
            let expected = install::install_plans(context, id, flag, true);
            for (index, plan) in install::install_plans(context, id, flag, false)
                .into_iter()
                .enumerate()
            {
                match plan {
                    Ok(p) if p.changed || (wanted && super::launches_here(id)) => {
                        let stale = expected
                            .get(index)
                            .is_some_and(|v| v.as_ref().is_ok_and(|p| p.changed));
                        items.push(json!({"kind":"hooks","path":p.configuration,"label":events.join(", "),"present":p.changed,"stale":stale,"content":p.commands()}));
                    }
                    Err(e) => items.push(json!({"kind":"hooks","error":e})),
                    _ => {}
                }
            }
        }
        Ok(items)
    }

    pub fn configure_agent(&mut self, id: &str, enabled: bool) -> Result<(), String> {
        self.clients.configure_source(id, enabled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hooks::InstallContext;
    #[test]
    fn recheck_reads_codex_hooks_from_disk_and_only_repairs_active_integrations() {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().join("home");
        let data = temp.path().join("data");
        let codex = home.join(".codex");
        crate::os::private_directory(&codex).unwrap();
        fs::write(codex.join("config.toml"), "").unwrap();
        let file = codex.join("hooks.json");
        let user = r#"{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"my-own-hook"}]}]}}"#;
        fs::write(&file, user).unwrap();
        let make = |name: &str| {
            let executable = temp.path().join(name);
            fs::write(&executable, "fixture").unwrap();
            let mut owner =
                Hooks::start(data.clone(), Default::default(), std::sync::Arc::new(|| {})).unwrap();
            owner
                .delegate_owner(InstallContext {
                    home: home.clone(),
                    environment: Default::default(),
                    executable: executable.clone(),
                    canonical_executable: Some(executable),
                })
                .unwrap();
            owner.clients.install(true).unwrap();
            owner
        };
        let mut owner = make("Agent HUD");
        let expected = fs::read(&file).unwrap();
        let read = |status: Value| {
            status["clients"]
                .as_array()
                .unwrap()
                .iter()
                .find(|row| row["source"] == "codex")
                .map(|row| row["installed"].clone())
        };
        let check = |owner: &mut Hooks| read(owner.recheck_configuration(&["codex"]));
        let modified = fs::metadata(&file).unwrap().modified().unwrap();
        assert_eq!(check(&mut owner), Some(json!(true)));
        assert_eq!(modified, fs::metadata(&file).unwrap().modified().unwrap());
        drop(make("other copy"));
        assert_ne!(fs::read(&file).unwrap(), expected);
        assert_eq!(check(&mut owner), Some(json!(true)));
        assert_eq!(fs::read(&file).unwrap(), expected);
        assert!(fs::read_to_string(&file).unwrap().contains("my-own-hook"));

        fs::remove_file(&file).unwrap();
        assert_eq!(read(owner.recheck_configuration(&[])), Some(json!(false)));
        assert!(!file.exists());
        owner.pause_configuration("codex", true).unwrap();
        assert_eq!(check(&mut owner), None);
        assert!(!file.exists());
        owner.pause_configuration("codex", false).unwrap();
        assert_eq!(check(&mut owner), Some(json!(true)));
        assert!(file.is_file());
        fs::write(&file, "{bad json").unwrap();
        assert_eq!(check(&mut owner), Some(json!(false)));
        assert_eq!(fs::read_to_string(&file).unwrap(), "{bad json");
    }

    #[test]
    fn inspect_restore_relaunch_and_resume_preserve_other_settings() {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().join("home");
        let data = temp.path().join("data");
        crate::os::private_directory(&home.join(".claude")).unwrap();
        let path = home.join(".claude/settings.json");
        let original = json!({"env":{"SECRET":"never-show"},"hooks":{"Stop":[{"hooks":[{"type":"command","command":"my-command"}]}]}});
        fs::write(&path, original.to_string()).unwrap();
        let executable = temp.path().join("fixture");
        fs::write(&executable, "").unwrap();
        let make = || {
            let mut owner =
                Hooks::start(data.clone(), Default::default(), std::sync::Arc::new(|| {})).unwrap();
            owner
                .delegate_owner(InstallContext {
                    home: home.clone(),
                    environment: Default::default(),
                    executable: executable.clone(),
                    canonical_executable: Some(executable.clone()),
                })
                .unwrap();
            owner
        };
        let mut owner = make();
        owner.configure_agent("claude", true).unwrap();
        let before = fs::read(&path).unwrap();
        let items = json!(owner.configuration_items("claude").unwrap()).to_string();
        assert!(items.contains("fixture"));
        assert!(!items.contains("never-show") && !items.contains("my-command"));
        assert_eq!(fs::read(&path).unwrap(), before);
        owner.pause_configuration("claude", true).unwrap();
        owner.configure_agent("claude", false).unwrap();
        drop(owner);
        let mut owner = make();
        owner.clients.install(true).unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&fs::read(&path).unwrap()).unwrap(),
            original
        );
        owner.pause_configuration("claude", false).unwrap();
        owner.clients.install(true).unwrap();
        assert_eq!(fs::read(&path).unwrap(), before);
    }
}
