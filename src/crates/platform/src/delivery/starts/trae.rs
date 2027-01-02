//! Starting one new TRAE CN Auto task through the locally installed, explicitly
//! enabled receiver. The request carries no body and no guessed id: the
//! receiver creates once, proves the actual native id through the real hook,
//! registers it, and persists only its own HUD binding. The first body goes
//! through Agent HUD's ordinary hook-channel delivery after this returns.
use super::*;
use serde_json::{json, Value};
use std::{
    path::Path,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const TRAE_CAP_MAX_AGE_MS: i64 = 15_000;
const TRAE_WAIT: Duration = Duration::from_secs(75);

fn now_ms() -> Option<i64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_millis()).ok())
}

fn valid_trae_native(raw: &str) -> bool {
    !raw.is_empty()
        && raw.len() <= 116
        && raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

pub(super) fn valid_trae_session(session: &str) -> bool {
    session
        .strip_prefix("trae-cn:")
        .is_some_and(valid_trae_native)
}

fn folder_key(path: &Path) -> Option<String> {
    let canonical = path.canonicalize().ok()?;
    let text = canonical.to_string_lossy();
    let text = text
        .strip_prefix(r"\\?\UNC\")
        .map(|tail| format!(r"\\{tail}"))
        .or_else(|| text.strip_prefix(r"\\?\").map(str::to_owned))
        .unwrap_or_else(|| text.into());
    Some(
        text.replace('/', "\\")
            .trim_end_matches('\\')
            .to_ascii_lowercase(),
    )
}

fn same_project(a: &str, b: &Path) -> bool {
    folder_key(Path::new(a)).is_some_and(|a| folder_key(b).is_some_and(|b| a == b))
}

impl SessionStarts {
    /// The receiver's explicit capability, fresh and valid only for its bound
    /// local project. It must declare start, name TRAE CN, and carry only
    /// syntactically valid bound ids. Missing, stale or malformed is no start.
    pub(super) fn trae_capability(&self) -> Option<Value> {
        let root = self.trae_channel.as_ref()?;
        let value = read_json(&root.join("trae-start/capability.json"));
        let now = now_ms()?;
        let at = value["at"].as_i64()?;
        if value["version"] != 1
            || value["client"] != "trae-cn"
            || value["allowStart"] != true
            || value["workspace"]
                .as_str()
                .is_none_or(|workspace| !Path::new(workspace).is_dir())
        {
            return None;
        }
        if !(0..=TRAE_CAP_MAX_AGE_MS).contains(&(now - at)) {
            return None;
        }
        let sessions = value["sessions"].as_array()?;
        if sessions.is_empty()
            || sessions.len() > 128
            || !sessions
                .iter()
                .all(|session| session.as_str().is_some_and(valid_trae_session))
        {
            return None;
        }
        Some(value)
    }

    pub fn starts_trae_cn(&self) -> bool {
        self.trae_capability().is_some()
    }

    /// One offer only: the project the receiver explicitly enabled, and only
    /// for a local agent or the person's own window (never a remote picker).
    pub(super) fn trae_offer(&self, by: By) -> Option<StartOffer> {
        if !matches!(by, By::Agent | By::Here)
            || !way::permitted(
                self.access,
                "trae-cn",
                by,
                Use::Starts,
                &agent_hud_agents::trae::brand::CN_RECEIVER_START,
            )
        {
            return None;
        }
        let capability = self.trae_capability()?;
        check_open(
            self.access,
            Provider::Trae,
            Use::Starts,
            Asked { by, agent: None },
        )
        .ok()?;
        let folder = self.offered_path(capability["workspace"].as_str()?)?;
        if !folder.is_dir() {
            return None;
        }
        Some(StartOffer {
            provider: Provider::Trae,
            app: StartApp::Desktop.as_str().into(),
            folders: vec![self.written(&folder)],
            without_folder: false,
            apps: Vec::new(),
            permissions: Vec::new(),
        })
    }

    pub(super) fn start_trae(&self, folder: &Path, request: &StartRequest) -> Result<StartReceipt> {
        // Recheck at launch: an offer or capability may have changed since it
        // was listed. No capability, wrong project or reuse is never a start.
        let capability = self.trae_capability().ok_or_else(|| {
            Failure::Unavailable("TRAE CN has no explicit start capability in this project".into())
        })?;
        if !capability["workspace"]
            .as_str()
            .is_some_and(|workspace| same_project(workspace, folder))
        {
            return Err(Failure::Rejected(
                "TRAE CN is enabled for another project".into(),
            ));
        }
        if request.folder.is_empty()
            || request.model.is_some()
            || request.reasoning_effort.is_some()
            || request.permission.is_some()
            || request.app.is_some_and(|app| app != StartApp::Desktop)
        {
            return Err(Failure::Unsupported(
                "TRAE CN starts a new Auto task only, in its bound project and without a model, effort or permission option".into(),
            ));
        }
        let root = self
            .trae_channel
            .as_ref()
            .ok_or_else(|| Failure::Unavailable("TRAE CN hook channel is unavailable".into()))?;
        let start = root.join("trae-start");
        private_dir(&start.join("requests"))?;
        private_dir(&start.join("results"))?;
        let request_file = start
            .join("requests")
            .join(format!("{}.json", request.request_id));
        let result_file = start
            .join("results")
            .join(format!("{}.json", request.request_id));
        if !request_file.exists() {
            atomic_json(
                &request_file,
                &json!({
                    "version": 1,
                    "requestId": request.request_id,
                    "workspace": folder.to_string_lossy(),
                    "at": now_ms().ok_or_else(|| Failure::Unavailable("clock".into()))?,
                }),
            )?;
        }
        let bound: Vec<&str> = capability["sessions"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        let deadline = Instant::now() + TRAE_WAIT;
        loop {
            let result = read_json(&result_file);
            if result.is_object() {
                if result["requestId"] != request.request_id
                    || !result["workspace"]
                        .as_str()
                        .is_some_and(|workspace| same_project(workspace, folder))
                {
                    return Err(Failure::AcceptanceUncertain);
                }
                if result["ok"] == true {
                    if result["version"] != 1 || result["auto"] != true {
                        return Err(Failure::AcceptanceUncertain);
                    }
                    let Some(session) = result["sessionId"]
                        .as_str()
                        .filter(|session| valid_trae_session(session))
                    else {
                        return Err(Failure::AcceptanceUncertain);
                    };
                    // A start must name a new task, never a previously bound
                    // one, and never an id the host guessed itself.
                    if bound.contains(&session) {
                        return Err(Failure::IdentityConflict);
                    }
                    let mut receipt =
                        StartReceipt::blank(Provider::Trae, request.request_id.clone());
                    receipt.channel = Some(agent_hud_agents::brand::Means::Hooks);
                    receipt.state = "started".into();
                    receipt.session_id = Some(session.to_owned());
                    return Ok(receipt);
                }
                let why = result["reason"]
                    .as_str()
                    .filter(|why| !why.is_empty())
                    .unwrap_or("TRAE CN could not create a new task")
                    .chars()
                    .take(300)
                    .collect::<String>();
                return Err(Failure::Rejected(why));
            }
            if Instant::now() >= deadline {
                return Err(Failure::TimedOut);
            }
            std::thread::sleep(Duration::from_millis(150));
        }
    }
}
