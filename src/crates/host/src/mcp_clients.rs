//! HUD tools in each agent client, only after an explicit Settings action:
//! Agent HUD's MCP server, added with the client's own command where it has
//! one and in its settings file where it does not, and the skill that
//! teaches the agent to use it. At launch, every client that has the server
//! is pointed at this copy again and its skill brought up to date.
use crate::client_cli::{executable, run_client};
use agent_hud_runtime::hud_tools::{self, Client, Places, SkillState, CLIENTS};
use agent_hud_runtime::l10n::tr;
use agent_hud_runtime::launched_executable;
use serde_json::{json, Value};
use std::{
    sync::{Mutex, PoisonError},
    time::Duration,
};
use tauri::Manager;
#[path = "mcp_clients/entry.rs"]
mod entry;
#[path = "mcp_clients/turned_off.rs"]
mod turned_off;
use turned_off::off;
pub(crate) use turned_off::{listed, turn_on, turned_off};
#[derive(Default)]
pub struct Clients(Mutex<()>);
fn client(id: &str) -> Result<Client, String> {
    Client::from_id(id).ok_or_else(|| "Unknown MCP client".into())
}
/// Whether the client lists Agent HUD's server.
fn installed(client: Client, places: &Places) -> bool {
    match client {
        Client::ClaudeCode | Client::Codex => entry::listed(client, places).is_some(),
        _ => client.listed(places),
    }
}
/// Whether the client lists the server in any place it reads: where none
/// does, the person never had it or took it out.
fn installed_somewhere(client: Client, places: &Places) -> bool {
    installed(client, places) || client.listed_somewhere(places)
}
/// Adds the server again with the client's own command line, so it starts
/// `path`: removed first, so the add never meets an entry of that name.
fn repoint(client: Client, places: &Places, path: &std::path::Path) -> Result<(), String> {
    let executable = executable(client.id()).ok_or("the client's command line is not installed")?;
    for install in [false, true] {
        run_client(
            &executable,
            &args(client, install, path),
            &places.home,
            Duration::from_secs(15),
        )?;
    }
    Ok(())
}
/// Brings a listed entry that is not current to start `path` as it should.
/// Codex's is changed in place in its `config.toml`, keeping what the person
/// set on it; its command line, which removes the entry and adds it again,
/// only when that fails for a copy that moved. Claude Code's goes through its
/// command line, which `Entry::current` asks of a copy that moved, never of
/// an entry that only lacks the client's name.
fn repair(
    client: Client,
    places: &Places,
    path: &std::path::Path,
    entry: &entry::Entry,
) -> Result<(), String> {
    if client == Client::Codex {
        let in_place = entry::file(client, places)
            .ok_or_else(|| "Codex's config.toml was not found".to_string())
            .and_then(|file| hud_tools::repoint_codex_server(&file, path));
        match in_place {
            Ok(_) => return Ok(()),
            Err(error) if entry.starts(path) => return Err(error),
            Err(_) => {}
        }
    }
    repoint(client, places, path)
}
/// Whether the client is on this machine: its command line, or for the
/// clients without one, its folder or app.
fn available(client: Client, places: &Places) -> bool {
    match client.command() {
        Some(_) => executable(client.id()).is_some(),
        None => client.present(places),
    }
}
fn args(client: Client, install: bool, path: &std::path::Path) -> Vec<String> {
    let mut args = vec![
        "mcp".into(),
        if install {
            "add".into()
        } else {
            "remove".into()
        },
    ];
    if client == Client::ClaudeCode {
        args.extend(["--scope".into(), "user".into()]);
    }
    args.push("agent-hud".into());
    if install {
        args.extend(["--".into(), path.to_string_lossy().into_owned()]);
        args.extend(client.server_args());
    }
    args
}
fn status(app: &tauri::AppHandle) -> Result<Value, String> {
    let home = agent_hud_runtime::home_directory()?;
    let places = Places::current(&home);
    let options = app.state::<super::HostOptions>();
    let path = options.canonical_executable.as_ref();
    let running = launched_executable().ok();
    let installed_copy = path.is_some_and(|path| running.as_ref() == Some(path));
    let complete = super::cli::resource("agent-hud-mcp").is_some()
        && super::cli::resource("agent-hud-engine").is_some();
    let ready = installed_copy && complete;
    let notice = if !installed_copy {
        let copy = running
            .map(|path| path.display().to_string())
            .unwrap_or_default();
        Some(tr!(
            "Only the installed Agent HUD can add HUD tools; this copy is at {{copy}}.",
            copy = copy
        ))
    } else if !complete {
        Some(tr!("This copy of Agent HUD is missing its MCP components."))
    } else {
        None
    };
    let clients = CLIENTS
        .iter()
        .map(|&client| {
            let command = client.command().zip(path).map(|(name, path)| {
                super::system::client_command_line(
                    &std::iter::once(name.to_string())
                        .chain(args(client, true, path))
                        .collect::<Vec<_>>(),
                )
            });
            json!({
                "id": client.id(),
                "name": client.name(),
                "available": available(client, &places),
                "installed": installed(client, &places),
                "command": command,
            })
        })
        .collect::<Vec<_>>();
    Ok(json!({
        "ready": ready,
        "notice": notice,
        "json": path.map(|path| json!({"mcpServers":{"agent-hud":{"command":path,"args":["--mcp"]}}})),
        "clients": clients,
    }))
}
fn setup_path(options: &super::HostOptions) -> Result<&std::path::Path, String> {
    let path = options
        .canonical_executable
        .as_deref()
        .ok_or("No fixed application executable is delegated")?;
    if launched_executable().map_err(|e| e.to_string())? != path {
        return Err("MCP setup is only available in the fixed installed app".into());
    }
    Ok(path)
}
fn run(app: &tauri::AppHandle, id: &str, install: bool) -> Result<Value, String> {
    crate::demo::leaves_clients_alone(app)?;
    let home = agent_hud_runtime::home_directory()?;
    let places = Places::current(&home);
    let client = client(id)?;
    let options = app.state::<super::HostOptions>();
    let path = setup_path(&options)?;
    if install && super::cli::resource("agent-hud-mcp").is_none() {
        return Err("The packaged MCP relay is missing".into());
    }
    let server = match client.command() {
        Some(_) => executable(client.id())
            .ok_or_else(|| "The client's command line is not installed".to_string())
            .and_then(|executable| {
                run_client(
                    &executable,
                    &args(client, install, path),
                    &home,
                    Duration::from_secs(15),
                )
            }),
        None if install && !client.present(&places) => {
            Err(format!("{} is not installed", client.name()))
        }
        None => client
            .set_server(&places, install.then_some(path))
            .map(drop),
    };
    // The skill goes with the server: added once the server is in, and
    // removed even when the server could not be, so no skill is left
    // pointing at tools that are gone.
    if install {
        server?;
        client.add_skill(&places).map_err(|error| {
            format!("HUD tools were added, but their skill could not be written: {error}")
        })?;
    } else {
        let skill = remove_unshared(client, &places);
        server?;
        skill?;
    }
    status(app)
}
/// For the check at launch: the HUD tools in the brand `agent`'s client,
/// added where they are missing. Returns whether they went in now.
fn of_agent(agent: &str) -> Result<Client, String> {
    match agent {
        "claude" => Ok(Client::ClaudeCode),
        "trae-cn" => Ok(Client::TraeCn),
        id => Client::from_id(id).ok_or_else(|| "Agent HUD has no HUD tools for this agent".into()),
    }
}

pub(crate) fn ensure(app: &tauri::AppHandle, agent: &str) -> Result<bool, String> {
    let client = of_agent(agent)?;
    let owner = app.state::<Clients>();
    let _guard = owner.0.lock().unwrap_or_else(PoisonError::into_inner);
    let home = agent_hud_runtime::home_directory()?;
    if installed(client, &Places::current(&home)) {
        return Ok(false);
    }
    run(app, client.id(), true).map(|_| true)
}

/// At launch, in every client that lists Agent HUD's server: points the
/// server at this copy when it names another (a copy that moved, Open #100)
/// or, in Codex, starts it without naming its client, and brings the skill up to date,
/// adding it where an older version added only the server. Never adds a
/// server, and only logs a failure.
pub(crate) fn repair_on_launch(app: &tauri::AppHandle) {
    // The demo leaves the user's clients alone.
    if crate::demo::leaves_clients_alone(app).is_err() {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let owner = app.state::<Clients>();
        let _guard = owner.0.lock().unwrap_or_else(PoisonError::into_inner);
        let Ok(home) = agent_hud_runtime::home_directory() else {
            return;
        };
        let canonical = app
            .state::<super::HostOptions>()
            .canonical_executable
            .clone();
        let places = Places::current(&home);
        for client in CLIENTS {
            let id = match client {
                Client::ClaudeCode => "claude",
                Client::TraeCn => "trae-cn",
                _ => client.id(),
            };
            if super::launch_check::paused(id) {
                continue;
            }
            // One the person turned off stays off.
            if !installed_somewhere(client, &places) || off(client, &places) {
                continue;
            }
            if !matches!(entry::Entry::inspect(client,&places),Ok(Some(ref e)) if e.managed(client))
                && client != Client::DeepSeek
            {
                continue;
            }
            if let Some(path) = canonical.as_deref() {
                if client.command().is_none() {
                    if let Err(error) = client.set_server(&places, Some(path)) {
                        eprintln!(
                            "Agent HUD's MCP server in {} could not be brought up to date: {error}",
                            client.name()
                        );
                    }
                } else if let Some(entry) =
                    entry::listed(client, &places).filter(|entry| !entry.current(client, path))
                {
                    if let Err(error) = repair(client, &places, path, &entry) {
                        eprintln!(
                            "Agent HUD's MCP server in {} still starts another copy: {error}",
                            client.name()
                        );
                    }
                }
            }
            match client.skill_state(&places) {
                SkillState::Current | SkillState::Foreign => {}
                SkillState::Missing | SkillState::Older => {
                    if let Err(error) = client.add_skill(&places) {
                        eprintln!(
                            "The HUD tools skill for {} could not be written: {error}",
                            client.name()
                        );
                    }
                }
            }
        }
    });
}
#[tauri::command]
pub async fn native_mcp_clients(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    action: String,
    client: Option<String>,
) -> Result<Value, String> {
    if window.label() != "main" {
        return Err("MCP setup is owned by Settings".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let owner = app.state::<Clients>();
        let _guard = owner.0.lock().unwrap_or_else(PoisonError::into_inner);
        match action.as_str() {
            "status" => status(&app),
            "install" | "remove" => run(
                &app,
                client.as_deref().ok_or("Client is required")?,
                action == "install",
            ),
            _ => Err("Unknown MCP setup action".into()),
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

fn shared(client: Client, places: &Places) -> bool {
    CLIENTS.into_iter().any(|other| {
        other != client
            && client.skills(places) == other.skills(places)
            && installed_somewhere(other, places)
    })
}

fn remove_unshared(client: Client, places: &Places) -> Result<(), String> {
    if shared(client, places) {
        Ok(())
    } else {
        client.remove_skill(places)
    }
}

pub(crate) fn configuration(
    app: &tauri::AppHandle,
    id: &str,
    change: Option<bool>,
) -> Result<Vec<Value>, String> {
    let client = of_agent(id)?;
    let owner = app.state::<Clients>();
    let _guard = owner.0.lock().unwrap_or_else(PoisonError::into_inner);
    let places = Places::current(&agent_hud_runtime::home_directory()?);
    let present = installed_somewhere(client, &places);
    let path = client
        .settings(&places)
        .or_else(|| entry::file(client, &places));
    let skills = client.skill_files(&places);
    let owned = skills
        .iter()
        .any(|(_, state, _)| matches!(state, SkillState::Current | SkillState::Older));
    let used = shared(client, &places);
    let disabled = off(client, &places);
    let entry = entry::Entry::inspect(client, &places)?;
    let canonical = app
        .state::<super::HostOptions>()
        .canonical_executable
        .clone();
    let conflict = entry.as_ref().is_some_and(|e| {
        canonical
            .as_ref()
            .is_none_or(|path| !e.belongs_to(client, path))
    });
    let stale = client == Client::Codex
        && entry
            .as_ref()
            .zip(canonical.as_ref())
            .is_some_and(|(e, path)| !e.current(client, path));
    if let Some(enable) = change {
        if conflict {
            return Err("MCP entry agent-hud has a different command".into());
        }
        if enable && !disabled {
            if !installed(client, &places) {
                run(app, client.id(), true)?;
            } else {
                if let (true, Some(path), Some(entry)) = (stale, canonical.as_ref(), entry.as_ref())
                {
                    repair(client, &places, path, entry)?;
                }
                if skills
                    .iter()
                    .any(|(_, state, _)| *state != SkillState::Current)
                {
                    client.add_skill(&places)?;
                }
            }
        } else if !enable && present {
            run(app, client.id(), false)?;
        } else if !enable && owned {
            remove_unshared(client, &places)?;
        }
    }
    let mut rows = vec![
        json!({"kind":"tools","stale":stale,"path":path,"present":present,"disabled":disabled,"content":entry.filter(|_|!conflict).map(|e|e.preview()),"error":conflict.then_some("MCP entry agent-hud has a different command")}),
    ];
    if present || (!used && !matches!(client, Client::Pi | Client::OpenCode)) {
        for (path, state, content) in skills {
            let owned = matches!(state, SkillState::Current | SkillState::Older);
            rows.push(json!({"kind":"skill","path":path,"content":content,"present":owned,"disabled":disabled,"shared":used,"stale":state==SkillState::Older,"error":(state==SkillState::Foreign).then_some("Skill belongs to another installation")}));
        }
    }
    Ok(rows)
}

#[cfg(all(test, target_os = "linux"))]
mod tests_linux;

#[cfg(test)]
mod configuration_tests {
    use super::*;
    #[test]
    fn shared_skill_survives_until_the_last_server_is_removed() {
        let temp = tempfile::tempdir().unwrap();
        let places = Places::new(temp.path(), &Default::default());
        let codex = Client::Codex;
        let pi = Client::Pi;
        codex.add_skill(&places).unwrap();
        pi.set_server(&places, Some(&temp.path().join("Agent HUD")))
            .unwrap();
        remove_unshared(codex, &places).unwrap();
        assert_eq!(pi.skill_state(&places), SkillState::Current);
        pi.set_server(&places, None).unwrap();
        remove_unshared(codex, &places).unwrap();
        assert_eq!(codex.skill_state(&places), SkillState::Missing);
    }
}
