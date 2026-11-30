//! Delivers through WisCode's signed native control CLI. The HUD's existing
//! journal owns identity and no-replay, and WisCode owns the actual turn.
use super::process::{CommandPlan, NativeProcessRunner, ProcessRunner};
use super::*;

mod answer;
use serde_json::Value;
use std::{collections::BTreeMap, fs, io::Write, path::Path, time::Instant};

const APP: &str = "/Applications/WisCode.app";
const HELPER: &str = "/Applications/WisCode.app/Contents/Frameworks/WisCode Helper.app/Contents/MacOS/WisCode Helper";
const CLI: &str = "/Applications/WisCode.app/Contents/Resources/dist-server/server/wiscode-cli.js";
const TEAM_REQUIREMENT: &str =
    r#"-R=anchor apple generic and certificate leaf[subject.OU] = "WS299J65H4""#;

pub fn installed() -> bool {
    crate::os::OS == agent_hud_agents::Os::MacOs
        && Path::new(HELPER).is_file()
        && Path::new(CLI).is_file()
}

pub(super) fn session_id(value: &str) -> Option<&str> {
    let value = value.strip_prefix("wiscode:").unwrap_or(value);
    (value.len() == 36 && valid_uuid(value)).then_some(value)
}

pub(super) fn request_id(request: &SendRequest) -> String {
    format!(
        "agent-hud-{}",
        super::journal::digest(
            format!("{}\0{}", request.session_id, request.request_id).as_bytes()
        )
    )
}

pub(super) fn deliver(
    request: &SendRequest,
    receipt: &Receipt,
    receipts: &Path,
    timeout: Duration,
) -> Result<Receipt> {
    if !installed() {
        return Err(Failure::Unavailable(
            "WisCode desktop installation was not found".into(),
        ));
    }
    if !matches!(request.operation, Operation::Automatic | Operation::Enqueue)
        || request.model.is_some()
        || request.expected_turn_id.is_some()
    {
        return Err(Failure::Unsupported(
            "WisCode takes a message only in a known idle session".into(),
        ));
    }
    let session = session_id(&request.session_id)
        .ok_or_else(|| Failure::InvalidInput("WisCode session identity".into()))?;
    let deadline = Instant::now() + timeout;
    verify_installation(deadline)?;
    let status = control(&["status"], deadline)?;
    if status["apiVersion"] != "1.0"
        || !status["capabilities"].as_array().is_some_and(|list| {
            ["sessions:read", "sessions:write", "sessions:prompt-file"]
                .into_iter()
                .all(|cap| list.iter().any(|entry| entry == cap))
        })
    {
        return Err(Failure::Unsupported(
            "WisCode control protocol does not advertise session delivery".into(),
        ));
    }
    let detail = control(&["sessions", "get", session], deadline)?;
    let project = detail["projectId"]
        .as_str()
        .filter(|project| valid_name(project));
    let Some(project) =
        project.filter(|_| detail["sessionId"] == session && detail["isArchived"] == false)
    else {
        return Err(Failure::Unavailable(
            "WisCode session identity could not be verified".into(),
        ));
    };
    let turn = control(&["sessions", "turn", session], deadline)?;
    if turn["sessionId"] != session || turn["state"] != "idle" {
        return Err(Failure::Rejected(
            "WisCode session is not confirmed idle; no message was submitted".into(),
        ));
    }

    let request_id = &receipt.client_request_id;
    let prompt = PromptFile::new(receipts, &request.text)?;
    let path = prompt
        .0
        .to_str()
        .ok_or_else(|| Failure::InvalidInput("WisCode prompt path".into()))?;
    let submit = control(
        &[
            "sessions",
            "send",
            session,
            "--prompt-file",
            path,
            "--project",
            project,
            "--request-id",
            request_id,
        ],
        deadline,
    );
    drop(prompt);
    let state = submit
        .ok()
        .and_then(|response| bound_state(&response["request"], request_id, session, project))
        .or_else(|| {
            let response = control(&["requests", "get", request_id], deadline).ok()?;
            bound_state(&response, request_id, session, project)
        })
        .ok_or(Failure::AcceptanceUncertain)?;
    let mut receipt = receipt.clone();
    receipt.state = state;
    receipt.reason = match state {
        DeliveryState::Refused => {
            Some("WisCode requires confirmation before starting this message".into())
        }
        DeliveryState::Failed => Some("The matched WisCode request ended with a failure".into()),
        _ => None,
    };
    Ok(receipt)
}

/// A file-only handoff keeps the user's words out of process arguments and
/// the delivery journal. WisCode's CLI consumes this file before returning.
struct PromptFile(PathBuf);

impl PromptFile {
    fn new(directory: &Path, text: &str) -> Result<Self> {
        let path = directory.join(format!(".wiscode-prompt-{}.txt", uuid::Uuid::new_v4()));
        let mut file = host::new_file_options().open(&path)?;
        let prompt = Self(path);
        file.write_all(text.as_bytes())?;
        Ok(prompt)
    }
}

impl Drop for PromptFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn bound_state(
    value: &Value,
    request: &str,
    session: &str,
    project: &str,
) -> Option<DeliveryState> {
    if value["requestId"] != request
        || value["sessionId"] != session
        || value["projectId"] != project
        || value["operation"] != "continue"
    {
        return None;
    }
    match value["status"].as_str()? {
        "accepted" => Some(DeliveryState::Queued),
        "running" | "completed" => Some(DeliveryState::Started),
        "requires_confirmation" => Some(DeliveryState::Refused),
        "failed" => Some(DeliveryState::Failed),
        _ => None,
    }
}

fn time_left(deadline: Instant) -> Result<Duration> {
    let remaining = deadline.saturating_duration_since(Instant::now());
    if remaining.is_zero() {
        Err(Failure::TimedOut)
    } else {
        Ok(remaining)
    }
}

fn verify_installation(deadline: Instant) -> Result<()> {
    let result = NativeProcessRunner.run(&CommandPlan {
        executable: PathBuf::from("/usr/bin/codesign"),
        arguments: ["--verify", "--deep", "--strict", TEAM_REQUIREMENT, APP]
            .map(str::to_owned)
            .to_vec(),
        directory: None,
        environment: BTreeMap::new(),
        timeout: time_left(deadline)?,
    })?;
    if result.timed_out || result.code != Some(0) {
        return Err(Failure::Unavailable(
            "WisCode developer signature could not be verified".into(),
        ));
    }
    Ok(())
}

fn control(args: &[&str], deadline: Instant) -> Result<Value> {
    let result = NativeProcessRunner.run(&CommandPlan {
        executable: PathBuf::from(HELPER),
        arguments: [CLI, "control"]
            .into_iter()
            .chain(args.iter().copied())
            .chain(["--json"])
            .map(str::to_owned)
            .collect(),
        directory: None,
        environment: [
            ("ELECTRON_RUN_AS_NODE", "1"),
            (
                "NODE_PATH",
                "/Applications/WisCode.app/Contents/Resources/node_modules",
            ),
            ("NODE_OPTIONS", ""),
            ("WISCODE_BASE_URL", "https://wiscode.qihoo.net"),
        ]
        .map(|(name, value)| (name.into(), value.into()))
        .into(),
        timeout: time_left(deadline)?,
    })?;
    if result.timed_out {
        return Err(Failure::TimedOut);
    }
    if result.code != Some(0) {
        return Err(Failure::Unavailable(
            "WisCode control command failed".into(),
        ));
    }
    serde_json::from_slice(&result.stdout)
        .map_err(|_| Failure::Protocol("Malformed WisCode control response".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn prompt_handoff_is_private_and_removed() {
        let directory = tempfile::tempdir().unwrap();
        let inbox = directory.path().join("receipts");
        crate::os::private_directory(&inbox).unwrap();
        let prompt = PromptFile::new(&inbox, "test prompt").unwrap();
        assert_eq!(fs::read_to_string(&prompt.0).unwrap(), "test prompt");
        let path = prompt.0.clone();
        drop(prompt);
        assert!(!path.exists());
    }

    #[test]
    fn a_receipt_requires_the_exact_native_request_and_target() {
        let mut receipt = json!({
            "requestId": "request", "sessionId": "session", "projectId": "project",
            "operation": "continue", "status": "completed"
        });
        assert_eq!(
            bound_state(&receipt, "request", "session", "project"),
            Some(DeliveryState::Started)
        );
        assert_eq!(bound_state(&receipt, "wrong", "session", "project"), None);
        assert_eq!(bound_state(&receipt, "request", "wrong", "project"), None);
        assert_eq!(bound_state(&receipt, "request", "session", "wrong"), None);
        receipt["status"] = json!("accepted");
        assert_eq!(
            bound_state(&receipt, "request", "session", "project"),
            Some(DeliveryState::Queued)
        );
        receipt["status"] = json!("unknown");
        assert_eq!(bound_state(&receipt, "request", "session", "project"), None);
        receipt["operation"] = json!("create");
        receipt["status"] = json!("completed");
        assert_eq!(bound_state(&receipt, "request", "session", "project"), None);
    }
}
