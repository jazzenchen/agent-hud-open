//! Opt-in bridge to a paired local MausBot desktop. The configured stdio
//! relay proves the origin of each call before dispatching it.
use super::*;
use agent_hud_agents::mausbot::id_part as id;
use std::collections::BTreeSet;

mod api;
mod context;
mod dispatch;
#[cfg(test)]
pub(crate) mod fixtures;
mod ledger;
mod presence;
pub use ledger::Ledger;
mod setup;
pub(crate) use api::Reply;
pub(crate) use context::Route;
pub use presence::read_presence;
pub use setup::{Setup, SetupRequest};

pub(crate) use agent_hud_agents::mausbot::ID as CLIENT;
pub(crate) const WORKER_REPLY_ONLY: &str =
    "Report this MausBot assignment with reply_to on its original HUD message";
const SHARED_SERVER: &str = "hud-mausbot";
const ROUTE: &str = "_mausbotRoute";
const UNPAIRED: &str = "MausBot is not paired with this Agent HUD";
const NO_ROUTE: &str = "The original MausBot reply conversation is unavailable";
const DISABLED: &str = "MausBot is disabled in Agent HUD";

#[derive(Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Pairing {
    url: String,
    session_token: String,
    relay_key: uuid::Uuid,
    #[serde(default)]
    paused: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    shared_tools: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Mount {
    relay_key: uuid::Uuid,
    server: String,
    tag: String,
    claim: Option<context::Proof>,
}

pub fn pairing_path(data: &Path) -> PathBuf {
    data.join("extensions/mausbot/pairing.json")
}

/// Called on the local IPC boundary, before any messaging locks. A caller or
/// folder supplied directly through IPC cannot claim the reserved identity.
pub fn authenticate(params: &mut Value, path: Option<&Path>) -> Result<Option<Value>> {
    let Some(frame) = params.as_object_mut() else {
        return Ok(None);
    };
    if let Some(arguments) = frame.get_mut("arguments").and_then(Value::as_object_mut) {
        arguments.remove(ROUTE);
    }
    let mount = frame.remove("mausbot");
    if frame
        .get("caller")
        .is_some_and(|caller| caller["client"] == CLIENT)
    {
        return Err(UNPAIRED.into());
    }
    let Some(mount) = mount else {
        return Ok(None);
    };
    let mount = serde_json::from_value::<Mount>(mount).map_err(|_| UNPAIRED.to_owned())?;
    let pairing = Pairing::load(path.ok_or(UNPAIRED)?)?;
    pairing.check_mount(&mount)?;
    let name = frame
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if !matches!(
        name,
        "send_message" | "start_session" | "list_sent_messages" | "mausbot_context"
    ) {
        return Err("This tool is not available to MausBot".into());
    }
    let name = name.to_owned();
    context::authenticate(frame, &name, pairing, mount)
}

pub(crate) fn route(caller: &Caller, arguments: &Value) -> Option<Route> {
    (caller.client == CLIENT)
        .then(|| serde_json::from_value(arguments[ROUTE].clone()).ok())
        .flatten()
}

pub(crate) fn operation(params: &Value) -> Option<&str> {
    (params["caller"]["client"] == CLIENT)
        .then(|| params["arguments"][ROUTE]["operation"].as_str())
        .flatten()
}

pub(crate) fn dispatch_operation(message: &Message) -> Option<&str> {
    message
        .mausbot_route
        .as_ref()
        .filter(|_| message.follows.is_none())
        .map(|route| route.operation.as_str())
}

fn folder_path(value: &Value) -> Option<&Path> {
    value
        .as_str()
        .map(Path::new)
        .filter(|path| path.is_absolute())
}

fn automatic_folder(
    profile: &Value,
    thread: &str,
    explicit: Option<&Value>,
) -> Result<Option<PathBuf>> {
    if let Some(value) = explicit {
        if value.as_str() == Some("") {
            return Ok(Some(PathBuf::new()));
        }
        let folder =
            folder_path(value).ok_or("Enter an absolute path to an existing task folder")?;
        if !folder.is_dir() {
            return Err("The task folder is not an accessible directory".into());
        }
        return Ok(Some(folder.to_owned()));
    }
    let conversation = profile["tasks"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|task| task["threadId"] == thread)
        .or_else(|| (profile["threadId"] == thread).then_some(profile));
    Ok(conversation
        .and_then(|task| folder_path(&task["cwd"]))
        .filter(|folder| folder.is_dir())
        .map(Path::to_owned))
}

pub(crate) fn same_folder(a: &Path, b: &Path) -> bool {
    a.is_absolute()
        && b.is_absolute()
        && a.canonicalize()
            .ok()
            .zip(b.canonicalize().ok())
            .is_some_and(|(a, b)| a == b)
}

pub(crate) fn direct_target(to: &str) -> Option<&str> {
    to.strip_prefix("mausbot:")
}

pub(crate) fn worker(client: &str) -> bool {
    matches!(client, "codex" | "antigravity" | "deepseek")
}

impl Pairing {
    fn load(path: &Path) -> Result<Self> {
        Self::read(path)?.ok_or_else(|| UNPAIRED.to_owned())
    }

    fn read(path: &Path) -> Result<Option<Self>> {
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err("Could not read the local MausBot settings".into()),
        };
        let pairing: Self =
            serde_json::from_slice(&bytes).map_err(|_| "Invalid MausBot pairing file")?;
        // The desktop auth resolver interprets this prefix as a device
        // session. A different bearer scheme would let local reads fall back
        // to unauthenticated loopback access.
        if !pairing.session_token.starts_with("omb_sess_") {
            return Err("Invalid MausBot pairing file".into());
        }
        Ok(Some(pairing))
    }

    fn check_mount(&self, mount: &Mount) -> Result<()> {
        if !self.shared_tools || mount.relay_key != self.relay_key || mount.server != SHARED_SERVER
        {
            return Err(UNPAIRED.into());
        }
        if self.paused {
            return Err(DISABLED.into());
        }
        Ok(())
    }

    fn route_identity<'a>(&self, session: &'a str) -> Option<(&'a str, &'a str)> {
        let (bot, thread) = session.split_once('/')?;
        (self.shared_tools && !self.paused && id(bot) && id(thread)).then_some((bot, thread))
    }
}
