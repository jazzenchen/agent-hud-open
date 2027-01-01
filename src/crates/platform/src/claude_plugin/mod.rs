//! Agent HUD's Claude Code plugin: the files Claude Code installs, and the
//! folder the plugin and the app share. Every session that loaded the plugin
//! checks in there every five seconds; the app leaves words for a session as
//! its user's next message, and the plugin submits them once the session is
//! idle, or as a steer, which goes into the turn in progress
//! (`leave_steer`). Installing it is the user's own act in Settings, where the desktop
//! host runs Claude Code's `plugin install`; nothing here runs a client.
//!
//! The HUD's answers to the Claude desktop app's questions go in this way
//! (`ClaudeReplies`); a product build may leave its own messages with
//! `leave`, and reads how they went with `state`. A session of the Claude
//! app is archived and restored there the same way (`archives`).
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

mod archives;
mod channel;
mod records;
mod replies;
mod sweep;
mod take_back;

pub use archives::{AppAnswer, ARCHIVE_LIFETIME};
pub use channel::ClaudeChannel;
pub use records::{
    behind, enable_arguments, enabled, install_arguments, installed, installed_at, installed_from,
    installed_version, marketplace_folder, remove_arguments, update_arguments,
};
pub use replies::ClaudeReplies;
pub(crate) use sweep::queued;
pub use sweep::QUEUED_LIFETIME;
pub use take_back::{TakenBack, SETTLE, UNTAKEN_LIFETIME};

/// A session that has not checked in for this long no longer runs the plugin.
pub const CHECK_IN_LIFETIME: Duration = Duration::from_secs(20);
/// Words not taken within an hour expire.
pub const PROMPT_LIFETIME: Duration = Duration::from_secs(3600);
/// How long a steer may wait for the plugin to take it: past this the plugin
/// drops it, so a steer the app gave up on never goes in late.
pub const STEER_LIFETIME: Duration = Duration::from_secs(8);
/// A prompt a sender claimed (`ClaudeChannel::claim`) and said nothing more
/// of is kept this long, well past the minute or so its send may take, so
/// it is still there to give back.
pub const CLAIM_LIFETIME: Duration = Duration::from_secs(300);
/// How Claude Code names the plugin once installed: plugin@marketplace.
pub const PLUGIN_ID: &str = "agent-hud@agent-hud";
/// The plugin's version this build writes (`.claude-plugin/plugin.json`).
pub const PLUGIN_VERSION: &str = "1.5.2";
const SCRIPT: &str = include_str!("register.ts");

/// Why words could not be left for a session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    InvalidInput(String),
    /// Claude Code would run it as a command: it starts with a slash.
    Rejected(String),
    /// The session has not checked in lately.
    NotLoaded,
    /// The same identity was used before.
    IdentityConflict,
    Unsupported(String),
    Io(String),
    Protocol(String),
}
impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidInput(reason)
            | Self::Rejected(reason)
            | Self::Unsupported(reason)
            | Self::Io(reason)
            | Self::Protocol(reason) => f.write_str(reason),
            Self::NotLoaded => f.write_str("Claude plugin check-in is missing or expired"),
            Self::IdentityConflict => f.write_str("This identity was used before"),
        }
    }
}
impl From<std::io::Error> for Refusal {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error.to_string())
    }
}

/// Where words left for a session stand, as the plugin wrote it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromptState {
    Waiting,
    CancelRequested,
    /// Claimed by the plugin, which submits it once the session is idle, or
    /// handed to Claude Code for its turn in progress, which has not taken it
    /// in yet (`queuedAt`).
    Taken,
    Started,
    /// It went into a turn in progress (`ClaudeChannel::steered_into`).
    Steered,
    Refused,
    Cancelled,
    Expired,
}

/// A session or prompt identity safe to use as a file name.
pub fn valid_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// A prompt this plugin submitted, as Claude Code logs it: the words without
/// the lead and closing note Claude Code puts round a plugin's prompt. Other
/// text comes back as it is.
pub fn unwrap_prompt(text: &str) -> &str {
    const LEAD: &str = "The agent-hud plugin sent a message:\n";
    const NOTE: &str = "\n\nThis is how Claude Code surfaces a prompt a plugin submits";
    if let Some(rest) = text.strip_prefix(LEAD) {
        return rest.rfind(NOTE).map_or(rest, |end| &rest[..end]);
    }
    if let Some((_, rest)) = text.rsplit_once("<user_query>") {
        if let Some((inner, _)) = rest.split_once("</user_query>") {
            return inner;
        }
    }
    text
}

/// Claude Code's own folder: `$CLAUDE_CONFIG_DIR`, else `~/.claude`.
pub fn claude_config_directory(home: &Path) -> PathBuf {
    std::env::var_os("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home.join(".claude"))
}

pub(crate) fn millis(now: SystemTime) -> u64 {
    now.duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(u64::MAX as u128) as u64
}

pub(crate) fn file_age(path: &Path, now: SystemTime) -> Duration {
    fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|modified| now.duration_since(modified).ok())
        .unwrap_or_default()
}

/// A fresh identity shaped as a version-4 UUID, from the time, the process
/// and a counter.
fn identity(now: SystemTime) -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let mut hash = Sha256::new();
    hash.update(
        now.duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
            .to_le_bytes(),
    );
    hash.update(std::process::id().to_le_bytes());
    hash.update(COUNTER.fetch_add(1, Ordering::Relaxed).to_le_bytes());
    let mut bytes: [u8; 16] = hash.finalize()[..16].try_into().expect("16 bytes");
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex = bytes
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}

/// Writes through a temporary file in the same folder, readable only by this user.
pub(crate) fn write_private(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let temp = file.with_extension(format!("{}.tmp", identity(SystemTime::now())));
    let result = crate::os::private_file(&temp, true).and_then(|mut out| {
        out.write_all(bytes)?;
        out.sync_all()
    });
    if let Err(error) = result {
        let _ = fs::remove_file(&temp);
        return Err(error);
    }
    fs::rename(&temp, file)
}

pub(crate) fn write_json(file: &Path, value: &Value) -> Result<(), Refusal> {
    let parent = file
        .parent()
        .ok_or_else(|| Refusal::InvalidInput("path".into()))?;
    crate::os::private_directory(parent).map_err(Refusal::Io)?;
    write_private(file, value.to_string().as_bytes())?;
    Ok(())
}

impl ClaudeChannel {
    /// Claims the oldest waiting prompt for `session` in FIFO order, marking
    /// it taken and started, and returns its id and text. Each prompt is
    /// claimed once, however many processes ask at the same moment (a
    /// client's stop hook and its rewake hook): the one that creates its
    /// `<id>.claim` beside it takes it.
    pub fn take_next(
        &self,
        session: &str,
        now: SystemTime,
    ) -> Result<Option<(String, String)>, Refusal> {
        self.take_next_for(session, None, now)
    }

    // A stop must not take a prompt tagged for another client sharing the same mailbox.
    pub(crate) fn take_next_for(
        &self,
        session: &str,
        target: Option<&str>,
        now: SystemTime,
    ) -> Result<Option<(String, String)>, Refusal> {
        if !valid_name(session) {
            return Err(Refusal::InvalidInput("identity".into()));
        }
        // No folder is an empty queue; one that cannot be read is not.
        let files = match fs::read_dir(self.directory().join("prompts").join(session)) {
            Ok(files) => files,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        let mut items: Vec<_> = files
            .filter_map(|entry| {
                let path = entry.ok()?.path();
                let id = path.file_stem()?.to_str()?.to_string();
                if path.extension()?.to_str()? != "json" || !valid_name(&id) {
                    return None;
                }
                let value: Value = serde_json::from_slice(&fs::read(&path).ok()?).ok()?;
                let sent = (
                    value["at"].as_u64().unwrap_or(0),
                    value["subMsNanos"].as_u64().unwrap_or(0),
                );
                Some((sent, id, path, value))
            })
            .collect();
        items.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
        let at = millis(now);
        for (_, id, path, mut value) in items {
            if value.get("targetSession").is_some() && value["targetSession"].as_str() != target {
                continue;
            }
            if [
                "cancelledAt",
                "expiredAt",
                "refused",
                "startedAt",
                "takenAt",
            ]
            .iter()
            .any(|key| value.get(*key).is_some())
            {
                continue;
            }
            let cancel = self.cancel_path(session, &id)?;
            if cancel.exists() {
                value["cancelledAt"] = serde_json::json!(at);
                write_json(&path, &value)?;
                let _ = fs::remove_file(cancel);
                continue;
            }
            if value["expiresAt"].as_u64().is_some_and(|exp| exp <= at) {
                value["expiredAt"] = serde_json::json!(at);
                write_json(&path, &value)?;
                continue;
            }
            if let Some(text) = value["text"].as_str().map(str::to_owned) {
                match crate::os::private_file(&path.with_extension("claim"), true) {
                    Ok(_) => {}
                    // Another process claimed it a moment ago.
                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                    Err(error) => return Err(error.into()),
                }
                value["takenAt"] = serde_json::json!(at);
                value["startedAt"] = serde_json::json!(at);
                value["channel"] = serde_json::json!(agent_hud_agents::brand::Means::Hooks);
                write_json(&path, &value)?;
                return Ok(Some((id, text)));
            }
        }
        Ok(None)
    }

    /// Claims the waiting prompt `id` for `session`, so no hook can take it
    /// as well, and returns its text: for a sender that hands it over itself
    /// (Kimi Code CLI over ACP) and then says so with `started`, or gives it
    /// back with `put_back`. It reads taken until then, and is kept for
    /// `CLAIM_LIFETIME`. None when it no longer waits: taken, withdrawn,
    /// expired or gone.
    pub fn claim(
        &self,
        session: &str,
        id: &str,
        now: SystemTime,
    ) -> Result<Option<String>, Refusal> {
        if !matches!(
            self.state(session, id, now)?,
            Some((PromptState::Waiting, _))
        ) {
            return Ok(None);
        }
        let path = self.prompt(session, id)?;
        match crate::os::private_file(&path.with_extension("claim"), true) {
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => return Ok(None),
            Err(error) => return Err(error.into()),
        }
        let mut value = read_prompt(&path)?;
        value["takenAt"] = serde_json::json!(millis(now));
        value["claimed"] = serde_json::json!(true);
        write_json(&path, &value)?;
        Ok(value["text"].as_str().map(str::to_owned))
    }

    /// The session took the prompt `claim` took for it: its turn began.
    pub fn started(&self, session: &str, id: &str, now: SystemTime) -> Result<(), Refusal> {
        let path = self.prompt(session, id)?;
        let mut value = read_prompt(&path)?;
        value["startedAt"] = serde_json::json!(millis(now));
        write_json(&path, &value)
    }

    /// Gives back a prompt `claim` took and could not hand over: it waits
    /// for the session's own hook again.
    pub fn put_back(&self, session: &str, id: &str) -> Result<(), Refusal> {
        let path = self.prompt(session, id)?;
        let mut value = read_prompt(&path)?;
        if let Some(prompt) = value.as_object_mut() {
            for key in ["takenAt", "startedAt", "claimed"] {
                prompt.remove(key);
            }
        }
        write_json(&path, &value)?;
        fs::remove_file(path.with_extension("claim"))?;
        Ok(())
    }
}

fn read_prompt(path: &Path) -> Result<Value, Refusal> {
    serde_json::from_slice(&fs::read(path)?).map_err(|e| Refusal::Protocol(e.to_string()))
}

#[cfg(test)]
mod tests;
