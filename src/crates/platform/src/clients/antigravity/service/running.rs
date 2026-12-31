//! The running Antigravity language servers and CLI, found by their process.
//! A server's token is on its command line, or, since Antigravity 2.34 keeps
//! it off there, in the file the server writes about itself when it starts.
use agent_hud_agents::{antigravity, split};
use std::{collections::HashMap, path::Path};
pub(super) struct Server {
    pub pid: u32,
    pub token: String,
    /// The port it answers plain HTTP on, where the file it wrote says.
    pub http: Option<u16>,
    pub extension: Option<(u16, String)>,
    /// The client it serves: the desktop app, the IDE or the CLI, by client id.
    pub client: &'static str,
    priority: u8,
}
#[cfg(test)]
impl Server {
    /// One of the desktop app's, for tests.
    pub fn of(pid: u32, token: &str, http: Option<u16>) -> Self {
        Self {
            pid,
            token: token.into(),
            http,
            extension: None,
            client: antigravity::AGENT.id,
            priority: 0,
        }
    }
}
fn flag(command: &str, name: &str) -> Option<String> {
    let target = format!("--{name}");
    let mut offset = 0;
    while let Some(found) = command[offset..].find(&target) {
        let at = offset + found;
        let after = at + target.len();
        if (at == 0 || command.as_bytes()[at - 1].is_ascii_whitespace())
            && command
                .as_bytes()
                .get(after)
                .is_some_and(|byte| *byte == b'=' || byte.is_ascii_whitespace())
        {
            let value = command[after..].trim_start_matches('=').trim_start();
            let value = if let Some(quote @ ('\'' | '"')) = value.chars().next() {
                value[1..].split(quote).next()?
            } else {
                value.split_whitespace().next()?
            };
            if !value.is_empty() && !value.bytes().any(|byte| matches!(byte, 0 | b'\r' | b'\n')) {
                return Some(value.into());
            }
        }
        offset = after;
    }
    None
}

pub(super) fn servers() -> Result<Vec<Server>, String> {
    super::check_open()?;
    look()
}

/// The servers, whatever the language server's switch says: for archiving a
/// conversation alone (`conversations`), which the person chose by a click.
pub(super) fn look() -> Result<Vec<Server>, String> {
    let processes = crate::os::processes()?;
    let env = std::env::vars().collect::<crate::os::Environment>();
    let saved = crate::os::home_dir()
        .ok()
        .map(|home| saved_tokens(&home, &env))
        .unwrap_or_default();
    Ok(parse_servers(processes, &saved))
}

/// Such a file holds a few short fields; anything larger is not one.
const MAX_SAVED_BYTES: u64 = 4096;

/// Whether the desktop app's own server runs, by its process alone: no file
/// of its is read, and nothing is asked of it.
pub(super) fn app_runs() -> bool {
    crate::os::processes().is_ok_and(|processes| {
        let mut clients = processes.iter().filter_map(client);
        clients.any(|client| client == antigravity::AGENT.id)
    })
}

/// What a server wrote about itself.
#[derive(Debug, Default, PartialEq)]
struct Saved {
    token: String,
    http: Option<u16>,
}

/// The token each server saved with its process id, from the files under
/// `<gemini>/<data folder>/daemon` (`{"pid", "httpsPort", "csrfToken", …}`),
/// resolved through Antigravity's `Location` descriptors (`GEMINI_CLI_HOME`
/// or `~/.gemini`). A file left by a server that is gone names a process
/// that is no longer a server here, or one whose service refuses the token;
/// both are passed over.
fn saved_tokens(home: &Path, env: &crate::os::Environment) -> HashMap<u32, Saved> {
    let mut tokens = HashMap::new();
    for location in antigravity::AGENT.discovery.storage {
        for dir in crate::os::resolve(home, env, location) {
            let Ok(entries) = std::fs::read_dir(dir.join("daemon")) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().is_none_or(|ext| ext != "json")
                    || !entry
                        .metadata()
                        .is_ok_and(|meta| meta.is_file() && meta.len() <= MAX_SAVED_BYTES)
                {
                    continue;
                }
                let Some(saved) = std::fs::read(&path)
                    .ok()
                    .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
                else {
                    continue;
                };
                let pid = saved["pid"]
                    .as_u64()
                    .and_then(|pid| u32::try_from(pid).ok());
                let token = saved["csrfToken"].as_str().filter(|token| {
                    !token.is_empty() && !token.bytes().any(|byte| byte.is_ascii_control())
                });
                if let (Some(pid), Some(token)) = (pid, token) {
                    let http = saved["httpPort"].as_u64();
                    let saved = Saved {
                        token: token.to_owned(),
                        http: http.and_then(|port| port.try_into().ok()),
                    };
                    tokens.insert(pid, saved);
                }
            }
        }
    }
    tokens
}

/// The client whose server `process` is: the desktop app, the IDE or the
/// CLI, by client id. Its data folder names it, else where it is installed
/// (the CLI's folder, the IDE's app); the desktop app otherwise. None for a
/// process that is no such server.
fn client(process: &crate::os::ProcessInfo) -> Option<&'static str> {
    let executable = process.executable.to_lowercase().replace('\\', "/");
    let within = |folder: &str| executable.contains(folder);
    let cli = antigravity::process::is_command_line_process(Path::new(&executable));
    let data_dir = flag(&process.command, "app_data_dir");
    let data_dir = data_dir.as_deref();
    let installed = [
        "antigravity.app/",
        "antigravity ide.app/",
        "/antigravity/",
        "/antigravity ide/",
        "/antigravity-cli/",
        "/antigravity_cli/",
    ];
    let server = (within("language_server") || within("language-server"))
        && (installed.into_iter().any(within)
            || data_dir.is_some_and(|path| path.starts_with("antigravity")));
    if !server && !cli {
        return None;
    }
    // Newer IDE builds launch an agy service with the desktop app's shared
    // data folder. The executable that launched the service identifies the
    // application; the data folder by itself does not.
    if let Some(parent) = process.parent_executable.as_deref() {
        let name = parent.rsplit(['\\', '/']).next().unwrap_or_default();
        if name.eq_ignore_ascii_case("Antigravity IDE.exe") {
            return Some(split::ANTIGRAVITY_IDE);
        }
        if name.eq_ignore_ascii_case("Antigravity.exe") {
            return Some(antigravity::AGENT.id);
        }
        // An application bundle starts it from a helper inside the bundle, so
        // the bundle names the application, not the helper.
        let parent = parent.to_lowercase();
        if parent.contains("/antigravity ide.app/") {
            return Some(split::ANTIGRAVITY_IDE);
        }
        if parent.contains("/antigravity.app/") {
            return Some(antigravity::AGENT.id);
        }
    }
    Some(match data_dir {
        Some("antigravity-cli") => split::ANTIGRAVITY_CLI,
        Some("antigravity-ide") => split::ANTIGRAVITY_IDE,
        Some("antigravity") => antigravity::AGENT.id,
        _ if cli || within("/antigravity-cli/") || within("/antigravity_cli/") => {
            split::ANTIGRAVITY_CLI
        }
        _ if within("antigravity ide.app/") || within("/antigravity ide/") => {
            split::ANTIGRAVITY_IDE
        }
        _ => antigravity::AGENT.id,
    })
}

fn parse_servers(
    processes: Vec<crate::os::ProcessInfo>,
    saved: &HashMap<u32, Saved>,
) -> Vec<Server> {
    let mut result = Vec::new();
    for process in processes {
        let Some(client) = client(&process) else {
            continue;
        };
        let pid = process.pid;
        let command = process.command.as_str();
        let saved = saved.get(&pid);
        let token = flag(command, "csrf_token")
            .or_else(|| saved.map(|saved| saved.token.clone()))
            .unwrap_or_default();
        let extension = flag(command, "extension_server_port")
            .and_then(|value| value.parse::<u16>().ok())
            .filter(|port| *port != 0)
            .and_then(|port| {
                let token =
                    flag(command, "extension_server_csrf_token").unwrap_or_else(|| token.clone());
                (!token.is_empty()).then_some((port, token))
            });
        if token.is_empty() && extension.is_none() {
            continue;
        }
        let executable = process.executable.to_lowercase().replace('\\', "/");
        let cli = antigravity::process::is_command_line_process(Path::new(&executable));
        result.push(Server {
            pid,
            token,
            http: saved.and_then(|saved| saved.http),
            extension,
            client,
            priority: if cli { 1 } else { 0 },
        });
    }
    result.sort_by_key(|server| (server.priority, server.pid));
    result
}

/// The CLI's own executable, rather than another `agy` found on PATH.
/// A token-less CLI still supports its read-only `/usage` command; when no
/// CLI process is running, fall back to the installed or app-bundled CLI.
pub(super) fn cli_executable() -> Result<Option<String>, String> {
    if let Some(running) = cli_from(crate::os::processes()?) {
        return Ok(Some(running));
    }
    let Ok(home) = crate::os::home_dir() else {
        return Ok(None);
    };
    let env = std::env::vars().collect::<crate::os::Environment>();
    Ok(
        crate::os::find_engine(&home, &env, "agy")
            .and_then(|path| path.to_str().map(str::to_owned)),
    )
}

fn cli_from(processes: Vec<crate::os::ProcessInfo>) -> Option<String> {
    processes.into_iter().find_map(|process| {
        let path = std::path::Path::new(&process.executable);
        (path.is_absolute() && antigravity::process::is_command_line_process(path))
            .then_some(process.executable)
    })
}

#[cfg(test)]
mod tests;
