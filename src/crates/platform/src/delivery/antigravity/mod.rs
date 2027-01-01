//! Antigravity sessions take messages and start new cascades through the
//! running local Antigravity language server (`crate::clients::antigravity::service`),
//! or fall back to the `agy` CLI when starting a session with no language server running.
//!
//! Every write goes to one service, once: a message or an interrupt to the
//! one that opened the conversation, a start to one chosen before it. A
//! write that left without a confirmed answer is uncertain and never sent
//! again, as another service, or the same one, may already have taken it.
use super::*;
use crate::clients::antigravity::service::{message_session, MessageError, Unanswered};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

mod cascade_config;
pub(super) mod command_line;
mod model_list;
mod picker;
mod projects;
pub(super) use projects::ensure as ensure_project;
mod session;
pub(super) use model_list::models;
pub(in crate::delivery) use session::SessionDriver;
// Both transports use the same GUI service selection.
#[cfg(unix)]
#[path = "unix.rs"]
mod transport;
#[cfg(windows)]
#[path = "windows.rs"]
mod transport;
pub(super) use transport::NOTICE;

/// Host injection point for isolated fixtures or the running local language server.
pub trait AntigravityTransport: Send + Sync {
    fn deliver(
        &self,
        target: &SessionTarget,
        request: &SendRequest,
        timeout: Duration,
    ) -> Result<Receipt>;
}

/// Delivers messages to an existing Antigravity cascade through its local language server.
#[derive(Clone, Debug, Default)]
pub struct NativeAntigravityTransport;

impl AntigravityTransport for NativeAntigravityTransport {
    fn deliver(
        &self,
        target: &SessionTarget,
        request: &SendRequest,
        _timeout: Duration,
    ) -> Result<Receipt> {
        let cascade_id = super::antigravity_cascade_id(&target.session_id);
        if !valid_uuid(cascade_id) {
            return Err(Failure::InvalidInput("Antigravity session identity".into()));
        }
        if command_line::only_its(cascade_id) {
            return Err(Failure::Unsupported(command_line::WHY.into()));
        }
        let message_id = format!("agent-hud:{}", request.request_id);
        match request.operation {
            Operation::Interrupt => {
                interrupt(cascade_id)?;
                Ok(Receipt {
                    channel: Some(agent_hud_agents::brand::Means::LanguageServer),
                    provider: Provider::Antigravity,
                    session_id: target.session_id.clone(),
                    thread_id: target.thread_id.clone(),
                    request_id: request.request_id.clone(),
                    client_request_id: message_id,
                    turn_id: None,
                    owner_client_id: None,
                    state: DeliveryState::Interrupted,
                    at_ms: millis(SystemTime::now()),
                    reason: None,
                })
            }
            Operation::Steer | Operation::Enqueue | Operation::Start | Operation::Automatic => {
                let (strategy, state) = match request.operation {
                    Operation::Steer => (
                        "MESSAGE_DELIVERY_STRATEGY_NEXT_INVOCATION",
                        DeliveryState::Steered,
                    ),
                    Operation::Enqueue => {
                        ("MESSAGE_DELIVERY_STRATEGY_WHEN_IDLE", DeliveryState::Queued)
                    }
                    Operation::Start | Operation::Automatic => (
                        "MESSAGE_DELIVERY_STRATEGY_UNSPECIFIED",
                        DeliveryState::Started,
                    ),
                    Operation::Interrupt => unreachable!(),
                };
                // Says why, when the message went in the default model.
                let note = send(
                    cascade_id,
                    &request.text,
                    strategy,
                    request.model.as_deref(),
                )?;
                Ok(Receipt {
                    channel: Some(agent_hud_agents::brand::Means::LanguageServer),
                    provider: Provider::Antigravity,
                    session_id: target.session_id.clone(),
                    thread_id: target.thread_id.clone(),
                    request_id: request.request_id.clone(),
                    client_request_id: message_id,
                    turn_id: (state == DeliveryState::Steered)
                        .then(|| request.expected_turn_id.clone())
                        .flatten(),
                    owner_client_id: None,
                    state,
                    at_ms: millis(SystemTime::now()),
                    reason: note,
                })
            }
        }
    }
}

/// Whether Antigravity's desktop or IDE app is installed in one of `applications`:
/// `Antigravity.app` / `Antigravity IDE.app` on macOS, or `Antigravity.exe` /
/// `Antigravity IDE.exe` on Windows.
pub fn desktop_installed(applications: &[PathBuf]) -> bool {
    super::starts::desktop_in(applications, Provider::Antigravity)
}

/// Whether the HUD's session `session_id` is a conversation of the command
/// line's alone, which the language server does not have.
pub(super) fn of_command_line(session_id: &str) -> bool {
    command_line::only_its(super::antigravity_cascade_id(session_id))
}

/// `GEMINI_CLI_HOME`, else `~/.gemini`: where Antigravity keeps its folders.
pub(super) fn gemini_home() -> Option<PathBuf> {
    std::env::var_os("GEMINI_CLI_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| crate::os::home_dir().ok().map(|home| home.join(".gemini")))
}

/// Starts a new Antigravity cascade in `folder` through the running language server
/// and sends `request.text` as its first message.
pub(super) fn start_cascade(
    folder: &Path,
    request: &StartRequest,
    projects: &Path,
    register: bool,
) -> Result<StartReceipt> {
    let body = if register && !request.folder.is_empty() {
        project_body(&ensure_project(folder, projects)?)
    } else {
        start_body(folder, (!request.folder.is_empty()).then_some(projects))?
    };
    transport::start(body, request)
}

fn project_body(id: &str) -> Value {
    json!({
        "metadata": metadata(),
        "source":"CORTEX_TRAJECTORY_SOURCE_INTERACTIVE_CASCADE",
        "projectEnvConfig":{"projectId":id,"defaultProjectEnvironment":{}}
    })
}

fn start_on(
    body: Value,
    request: &StartRequest,
    mut call: impl FnMut(&str, Value) -> Result<Value>,
) -> Result<StartReceipt> {
    let started = call("StartCascade", body)?;
    let id = started["cascadeId"]
        .as_str()
        .filter(|id| valid_uuid(id))
        .ok_or(Failure::AcceptanceUncertain)?
        .to_owned();
    let (config, _) =
        cascade_config::resolve_cascade_config(None, request.model.as_deref(), |method, params| {
            call(method, params).map_err(|error| error.to_string())
        });
    let sent = call(
        "SendUserCascadeMessage",
        message_body(
            &id,
            &request.text,
            "MESSAGE_DELIVERY_STRATEGY_UNSPECIFIED",
            config,
        ),
    );
    Ok(StartReceipt {
        channel: Some(agent_hud_agents::brand::Means::LanguageServer),
        session_id: Some(agent_hud_agents::antigravity::acp::session(&id)),
        state: if sent.is_ok() { "started" } else { "uncertain" }.into(),
        reason: sent.err().map(|e| e.to_string()),
        ..StartReceipt::blank(Provider::Antigravity, request.request_id.clone())
    })
}

/// The StartCascade request for `folder`. When the folder belongs to exactly one active
/// Antigravity project, the conversation starts inside that project, so the sidebar lists
/// it there; the language server refuses `workspaceUris` beside `projectEnvConfig`, so
/// that request carries only the project. Any other folder, including one two projects
/// share, starts as before: a standalone conversation in that workspace.
fn start_body(folder: &Path, projects: Option<&Path>) -> Result<Value> {
    let uri = reqwest::Url::from_file_path(folder)
        .map_err(|_| Failure::Rejected("Invalid Antigravity workspace path".into()))?;
    let matching = projects.map_or_else(Vec::new, |dir| projects_holding(folder, dir));
    if let [id] = matching.as_slice() {
        return Ok(project_body(id));
    }
    Ok(json!({
        "metadata": metadata(),
        "source": "CORTEX_TRAJECTORY_SOURCE_INTERACTIVE_CASCADE",
        "workspaceUris": [uri.as_str()],
    }))
}

/// The ids of the active projects in Antigravity's `projects` folder that hold `folder`.
/// A project file that cannot be read is skipped rather than stopping the start.
pub(super) fn projects_holding(folder: &Path, projects: &Path) -> Vec<String> {
    let Ok(directory) = folder.canonicalize() else {
        return Vec::new();
    };
    active_projects(projects)
        .filter(|(_, roots)| {
            roots
                .iter()
                .any(|root| root.canonicalize().is_ok_and(|path| path == directory))
        })
        .map(|(id, _)| id)
        .collect()
}

/// Read the same active, local project resources for the picker and launch.
pub(super) fn active_projects(projects: &Path) -> impl Iterator<Item = (String, Vec<PathBuf>)> {
    std::fs::read_dir(projects)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .filter_map(|path| serde_json::from_slice::<Value>(&std::fs::read(path).ok()?).ok())
        .filter(|project| {
            project["archived"] != true
                && project["isWorkspaceOnly"] != true
                && project["sidecar"].is_null()
        })
        .filter_map(|project| {
            let id = project["id"].as_str().filter(|id| !id.is_empty())?;
            let roots = project["projectResources"]["resources"]
                .as_array()?
                .iter()
                .flat_map(|r| [&r["folderUri"], &r["gitFolder"]["folderUri"]])
                .filter_map(|uri| reqwest::Url::parse(uri.as_str()?).ok()?.to_file_path().ok())
                .collect();
            Some((id.to_owned(), roots))
        })
}

fn message_body(cascade_id: &str, text: &str, strategy: &str, config: Option<Value>) -> Value {
    let mut body = json!({
        "metadata": metadata(),
        "cascadeId": cascade_id,
        "items": [{ "text": text }],
        "deliveryStrategy": strategy,
    });
    if let Some(config) = config {
        body["cascadeConfig"] = config;
    }
    body
}

fn metadata() -> Value {
    json!({
        "ideName": "antigravity",
        "extensionName": "antigravity",
        "locale": "en",
        "ideVersion": "unknown",
    })
}

/// A start on the one service `ask` reaches: the conversation, then its
/// first message. Neither is tried again on another service.
fn start_with_endpoint(
    body: Value,
    request: &StartRequest,
    mut ask: impl FnMut(&str, &Value) -> std::result::Result<Value, Unanswered>,
) -> Result<StartReceipt> {
    start_on(body, request, |method, params| {
        ask(method, &params).map_err(unanswered)
    })
}

/// Only a request that never left says the service is unavailable, which is
/// what lets a start fall back to the command line. A missing response does
/// not prove a write failed.
fn unanswered(unanswered: Unanswered) -> Failure {
    match unanswered {
        Unanswered::NotSent(why) => Failure::Unavailable(why),
        Unanswered::Refused(why) => Failure::Rejected(why),
        Unanswered::Unconfirmed(_) => Failure::AcceptanceUncertain,
    }
}

fn interrupt(cascade_id: &str) -> Result<()> {
    let session = message_session(cascade_id).map_err(message_error)?;
    session.interrupt().map_err(message_error)?;
    Ok(())
}

/// Read a model configuration from the same verified owner that will receive
/// the message, and never retry an uncertain write on another service. A
/// configuration that cannot be read never stops the message: the note says
/// why it went in the default model.
fn send(
    cascade_id: &str,
    text: &str,
    strategy: &str,
    model: Option<&str>,
) -> Result<Option<String>> {
    let session = message_session(cascade_id).map_err(message_error)?;
    let (config, note) = cascade_config::choose(
        cascade_config::latest_turn_config(cascade_id, |method, body| session.read(method, &body)),
        model.map(str::to_owned).or_else(picker::picked),
        || session.user_status().ok(),
    );
    session
        .send(&message_body(cascade_id, text, strategy, config))
        .map_err(message_error)?;
    Ok(note)
}

fn message_error(error: MessageError) -> Failure {
    match error {
        MessageError::Unavailable(reason) => Failure::Unavailable(reason),
        MessageError::Invalid(reason) => Failure::InvalidInput(reason),
        MessageError::Refused(reason) => Failure::Rejected(reason),
        MessageError::Uncertain => Failure::AcceptanceUncertain,
    }
}

#[cfg(test)]
mod single_send_tests;

#[cfg(test)]
mod project_start_tests {
    use super::*;

    #[test]
    fn start_request_targets_only_a_unique_active_project() {
        let temp = tempfile::tempdir().unwrap();
        let folder = temp.path().join("a b");
        std::fs::create_dir(&folder).unwrap();
        let target = || start_body(&folder, Some(temp.path())).unwrap();
        let uri = reqwest::Url::from_file_path(&folder).unwrap();
        let standalone = json!([uri.as_str()]);
        // No project holds the folder: a standalone conversation, as before.
        assert_eq!(target()["workspaceUris"], standalone);
        assert!(target()["projectEnvConfig"].is_null());
        // One active project holds it; an archived one and an unreadable file are skipped.
        let mut project = json!({"id":"one","projectResources":{"resources":[{"gitFolder":{"folderUri":uri.as_str()}}]}});
        std::fs::write(temp.path().join("one.json"), project.to_string()).unwrap();
        std::fs::write(temp.path().join("broken.json"), "{").unwrap();
        project["archived"] = json!(true);
        let second = temp.path().join("two.json");
        std::fs::write(&second, project.to_string()).unwrap();
        let body = target();
        assert!(body.get("workspaceUris").is_none());
        assert_eq!(
            body["projectEnvConfig"],
            json!({"projectId":"one","defaultProjectEnvironment":{}})
        );
        // Two active projects hold it: no guess, a standalone conversation again.
        project["archived"] = json!(false);
        project["id"] = json!("two");
        std::fs::write(second, project.to_string()).unwrap();
        assert_eq!(target()["workspaceUris"], standalone);
        assert!(target()["projectEnvConfig"].is_null());
    }

    #[test]
    fn percent_encoded_windows_drive_uri_matches_project_folder() {
        let temp = tempfile::tempdir().unwrap();
        let folder = temp.path().join("repo");
        std::fs::create_dir(&folder).unwrap();
        let uri = reqwest::Url::from_file_path(&folder).unwrap();
        let encoded = if let Some(rest) = uri.as_str().strip_prefix("file:///") {
            if rest.as_bytes().get(1) == Some(&b':') {
                format!(
                    "file:///{}%3A{}",
                    rest[..1].to_ascii_lowercase(),
                    &rest[2..]
                )
            } else {
                uri.as_str().to_owned()
            }
        } else {
            uri.as_str().to_owned()
        };
        let project = json!({
            "id": "encoded-drive",
            "projectResources": { "resources": [{ "gitFolder": { "folderUri": encoded } }] }
        });
        std::fs::write(temp.path().join("p.json"), project.to_string()).unwrap();
        let body = start_body(&folder, Some(temp.path())).unwrap();
        assert_eq!(
            body["projectEnvConfig"],
            json!({"projectId": "encoded-drive", "defaultProjectEnvironment": {}})
        );
    }
}
