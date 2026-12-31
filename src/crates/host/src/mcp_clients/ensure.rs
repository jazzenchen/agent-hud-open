//! The launch check and Settings both read the client's actual registration.
//! A missing entry is repaired even if a previous launch installed it.
use super::{entry::Entry, installed, of_agent, off, repair, run, setup_path, Clients};
use agent_hud_runtime::hud_tools::{Client, Places, SkillState};
use std::{path::Path, sync::PoisonError};
use tauri::Manager;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Registration {
    Off,
    Current,
    Added,
}

pub(crate) fn ensure(app: &tauri::AppHandle, agent: &str) -> Result<Registration, String> {
    crate::demo::leaves_clients_alone(app)?;
    let client = of_agent(agent)?;
    let owner = app.state::<Clients>();
    let _guard = owner.0.lock().unwrap_or_else(PoisonError::into_inner);
    let places = Places::current(&agent_hud_runtime::home_directory()?);
    let options = app.state::<crate::HostOptions>();
    reconcile(client, &places, setup_path(&options)?, || {
        run(app, client.id(), true).map(drop)
    })
}

fn reconcile(
    client: Client,
    places: &Places,
    path: &Path,
    install: impl FnOnce() -> Result<(), String>,
) -> Result<Registration, String> {
    if off(client, places) {
        return Ok(Registration::Off);
    }
    let entry = Entry::inspect(client, places)?;
    if entry.as_ref().is_some_and(|e| !e.managed(client)) {
        return Err("MCP entry agent-hud has a different command".into());
    }
    // DeepSeek keeps a marked block in each home instead of a named JSON entry.
    let changed = match entry {
        None if client != Client::DeepSeek || !installed(client, places) => {
            install()?;
            return Ok(Registration::Added);
        }
        Some(entry) if client.command().is_some() => {
            if entry.current(client, path) {
                false
            } else {
                repair(client, places, path, &entry)?;
                true
            }
        }
        _ => client.set_server(places, Some(path))?,
    };
    if matches!(
        client.skill_state(places),
        SkillState::Missing | SkillState::Older
    ) {
        client.add_skill(places)?;
    }
    Ok(if changed {
        Registration::Added
    } else {
        Registration::Current
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn a_missing_entry_is_restored_and_a_current_one_needs_no_running_server() {
        let home = tempfile::tempdir().unwrap();
        let places = Places::new(home.path(), &Default::default());
        let path = home.path().join("non-running Agent HUD");
        let client = Client::Cursor;
        let file = client.settings(&places).unwrap();
        let check = || {
            reconcile(client, &places, &path, || {
                client.set_server(&places, Some(&path))?;
                client.add_skill(&places).map(drop)
            })
        };
        assert_eq!(check().unwrap(), Registration::Added);
        let original = fs::read(&file).unwrap();
        let modified = fs::metadata(&file).unwrap().modified().unwrap();
        assert_eq!(check().unwrap(), Registration::Current);
        assert_eq!(fs::metadata(&file).unwrap().modified().unwrap(), modified);
        fs::remove_file(&file).unwrap();
        assert_eq!(check().unwrap(), Registration::Added);
        assert_eq!(fs::read(&file).unwrap(), original);
    }

    #[test]
    fn codex_follows_this_copy_and_preserves_client_choices() {
        let home = tempfile::tempdir().unwrap();
        let places = Places::new(home.path(), &Default::default());
        let path = home.path().join("Agent HUD");
        let file = super::super::entry::file(Client::Codex, &places).unwrap();
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let check = || {
            reconcile(Client::Codex, &places, &path, || {
                panic!("unexpected install")
            })
        };
        let old = "[mcp_servers.agent-hud]\ncommand = '/old/hud'\nargs = ['--mcp']\ntool_timeout_sec = 90\n";
        let disabled = format!("{old}enabled = false\n");
        fs::write(&file, &disabled).unwrap();
        assert_eq!(check().unwrap(), Registration::Off);
        assert_eq!(fs::read_to_string(&file).unwrap(), disabled);
        fs::write(&file, old).unwrap();
        assert_eq!(check().unwrap(), Registration::Added);
        let updated = fs::read_to_string(&file).unwrap();
        assert!(updated.contains("tool_timeout_sec = 90"));
        assert!(updated.contains("--client=codex"));
        assert_eq!(check().unwrap(), Registration::Current);
        assert_eq!(fs::read_to_string(&file).unwrap(), updated);
        for foreign in [
            "[mcp_servers.agent-hud]\ncommand = 'other'\nargs = ['serve']\n",
            "invalid = =",
        ] {
            fs::write(&file, foreign).unwrap();
            assert!(check().is_err());
            assert_eq!(fs::read_to_string(&file).unwrap(), foreign);
        }
    }
}
