mod listed;

use super::{
    identity, millis, valid_name, write_json, write_private, PromptState, Refusal,
    CHECK_IN_LIFETIME, PROMPT_LIFETIME, SCRIPT, STEER_LIFETIME,
};
use agent_hud_agents::access::By;
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// Keep the whole milliseconds older readers expect. In a burst (for
/// example, when releasing held messages), keep the fraction too so random
/// request ids do not decide which prompt starts the next turn.
fn prompt_body(id: &str, text: &str, as_user: bool, now: SystemTime, lifetime: Duration) -> Value {
    let at = millis(now);
    let fraction = now
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos()
        % 1_000_000;
    json!({
        "id": id, "text": text, "asUser": as_user,
        "at": at, "subMsNanos": fraction,
        "expiresAt": at.saturating_add(lifetime.as_millis() as u64),
    })
}

/// The folder the plugin and the app share.
#[derive(Clone, Debug)]
pub struct ClaudeChannel {
    directory: PathBuf,
}

impl ClaudeChannel {
    pub fn new(directory: PathBuf) -> Self {
        Self { directory }
    }

    pub fn directory(&self) -> &Path {
        &self.directory
    }

    /// The sessions that checked in within `CHECK_IN_LIFETIME` and have not
    /// ended, and take words: not one the Claude app only holds ready
    /// (`asleep` of its check-in), which runs nothing until the person writes
    /// there and loses what waits in it when the app closes it.
    pub fn loaded(&self, now: SystemTime) -> HashSet<String> {
        self.checked_in(now)
            .filter(|(_, check_in)| check_in["asleep"] != true)
            .map(|(session, _)| session)
            .collect()
    }

    /// The sessions that run the plugin now, those asleep too.
    pub fn running(&self, now: SystemTime) -> HashSet<String> {
        self.checked_in(now).map(|(session, _)| session).collect()
    }

    /// Only a fresh check-in from a plugin with a running, abortable main turn.
    pub(crate) fn stop_turn(&self, session: &str, now: SystemTime) -> Option<String> {
        Self::abortable(&self.fresh_entry(session, now)?)
    }
    pub(crate) fn fresh_entry(&self, session: &str, now: SystemTime) -> Option<Value> {
        let (at, value) = self.timed_entry(session)?;
        (now.duration_since(at).unwrap_or_default() < CHECK_IN_LIFETIME).then_some(value)
    }
    pub(crate) fn abortable(entry: &Value) -> Option<String> {
        if entry["asleep"] == true {
            return None;
        }
        entry["stopTurn"]
            .as_str()
            .filter(|id| !id.is_empty())
            .map(str::to_owned)
    }

    /// Whether the Claude app holds `session` ready and it waits for the
    /// person's first message there.
    pub fn asleep(&self, session: &str, now: SystemTime) -> bool {
        self.fresh_entry(session, now)
            .is_some_and(|entry| entry["asleep"] == true)
    }

    pub(crate) fn checked_in(&self, now: SystemTime) -> impl Iterator<Item = (String, Value)> {
        fs::read_dir(self.directory.join("sessions"))
            .into_iter()
            .flatten()
            .filter_map(move |entry| {
                let path = entry.ok()?.path();
                let id = path.file_stem()?.to_str()?;
                if path.extension()?.to_str()? != "json" || !valid_name(id) {
                    return None;
                }
                let metadata = fs::symlink_metadata(&path).ok()?;
                if !metadata.is_file() {
                    return None;
                }
                let age = now
                    .duration_since(metadata.modified().ok()?)
                    .unwrap_or_default();
                if age >= CHECK_IN_LIFETIME {
                    return None;
                }
                let value: Value = serde_json::from_slice(&fs::read(&path).ok()?).ok()?;
                let id = id.to_string();
                value.get("ended").is_none().then_some((id, value))
            })
    }

    /// When `session` last checked in, however long ago; None when it never
    /// did or has ended.
    pub fn last_check_in(&self, session: &str) -> Option<SystemTime> {
        self.timed_entry(session).map(|(at, _)| at)
    }

    fn timed_entry(&self, session: &str) -> Option<(SystemTime, Value)> {
        if !valid_name(session) {
            return None;
        }
        let path = self
            .directory
            .join("sessions")
            .join(format!("{session}.json"));
        let metadata = fs::symlink_metadata(&path).ok()?;
        if !metadata.is_file() {
            return None;
        }
        let value: Value = serde_json::from_slice(&fs::read(&path).ok()?).ok()?;
        value
            .get("ended")
            .is_none()
            .then_some((metadata.modified().ok()?, value))
    }

    /// Writes the plugin's files into `folder` (an absolute path), pointing
    /// it at this channel, and makes the channel's folders. Returns whether a
    /// file changed. Only what differs is written.
    pub fn prepare_plugin(&self, folder: &Path) -> Result<bool, String> {
        if !folder.is_absolute() {
            return Err("The plugin folder must be absolute".into());
        }
        crate::os::channel_directory(&self.directory)?;
        crate::os::channel_directory(&self.directory.join("sessions"))?;
        crate::os::channel_directory(&self.directory.join("prompts"))?;
        crate::os::channel_directory(&self.directory.join("commands"))?;
        crate::os::channel_directory(&self.directory.join("archives"))?;
        let channel = serde_json::to_string(&self.directory.to_string_lossy()).unwrap();
        let files = [
            (
                ".claude-plugin/marketplace.json",
                json!({"name":"agent-hud","owner":{"name":"Agent HUD"},"plugins":[{"name":"agent-hud","source":"./"}]}).to_string(),
            ),
            (
                ".claude-plugin/plugin.json",
                json!({"name":"agent-hud","version":super::PLUGIN_VERSION,"description":"Delivers user-authorized Agent HUD input to this existing session.","author":{"name":"Agent HUD"}}).to_string(),
            ),
            ("hooks/hooks.json", json!({"modules":["./register.ts"]}).to_string()),
            ("hooks/register.ts", SCRIPT.replace("__AGENT_HUD_CHANNEL_JSON__", &channel)),
        ];
        crate::os::private_directory(folder)?;
        let mut changed = false;
        for (relative, text) in files {
            let file = folder.join(relative);
            if fs::read(&file).ok().as_deref() == Some(text.as_bytes()) {
                continue;
            }
            crate::os::private_directory(file.parent().ok_or("The plugin folder is unavailable")?)?;
            write_private(&file, text.as_bytes()).map_err(|e| e.to_string())?;
            changed = true;
        }
        Ok(changed)
    }

    /// Forgets every check-in and every word left, when the plugin is removed.
    pub fn clear(&self) -> Result<(), String> {
        for name in ["sessions", "prompts", "commands", "archives"] {
            match fs::remove_dir_all(self.directory.join(name)) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(error.to_string()),
            }
        }
        Ok(())
    }

    /// Leaves `text` for `session` under the caller's identity `id`, as its
    /// user's own words (`as_user`) or labelled as coming from Agent HUD. The
    /// caller checks the session is loaded first.
    pub fn leave(
        &self,
        session: &str,
        id: &str,
        text: &str,
        as_user: bool,
        now: SystemTime,
    ) -> Result<(), Refusal> {
        self.leave_with(session, id, text, as_user, None, now)
    }

    /// `leave`, with one more field of the same file, so nothing takes the
    /// words without it: the model the session goes on in (`model`; DeepSeek
    /// Harness's plugin switches it first), or who asked (`by`, `asked_by`).
    pub(crate) fn leave_with(
        &self,
        session: &str,
        id: &str,
        text: &str,
        as_user: bool,
        more: Option<(&str, Value)>,
        now: SystemTime,
    ) -> Result<(), Refusal> {
        self.leave_all(session, id, text, as_user, more.into_iter().collect(), now)
    }

    /// `leave`, with every field of `more` in the same file.
    pub(crate) fn leave_all(
        &self,
        session: &str,
        id: &str,
        text: &str,
        as_user: bool,
        more: Vec<(&str, Value)>,
        now: SystemTime,
    ) -> Result<(), Refusal> {
        let file = self.prompt(session, id)?;
        if file.exists() {
            return Err(Refusal::IdentityConflict);
        }
        let mut prompt = prompt_body(id, text, as_user, now, PROMPT_LIFETIME);
        for (field, value) in more {
            prompt[field] = value;
        }
        write_json(&file, &prompt)
    }

    /// Leaves `text` for `session` to go into its turn in progress (a steer),
    /// under the caller's identity `id`, as its user's own words (`as_user`)
    /// or labelled: the plugin refuses it when no turn runs, and never queues
    /// it instead. It is taken only within `STEER_LIFETIME`, so a steer never
    /// lands late. The caller checks that the session is loaded and that its
    /// plugin takes one (`takes_steer`).
    pub fn leave_steer(
        &self,
        session: &str,
        id: &str,
        text: &str,
        as_user: bool,
        now: SystemTime,
    ) -> Result<(), Refusal> {
        self.leave_for_turn(session, id, (text, as_user), "steer", None, now)
    }

    /// What a plugin does to `session`'s turn in progress: puts words into it
    /// (`mode` steer) or ends it (`stop`), naming
    /// the turn where the caller does.
    pub(crate) fn leave_for_turn(
        &self,
        session: &str,
        id: &str,
        (text, as_user): (&str, bool),
        mode: &str,
        turn: Option<&str>,
        now: SystemTime,
    ) -> Result<(), Refusal> {
        let file = self.prompt(session, id)?;
        if file.exists() {
            return Err(Refusal::IdentityConflict);
        }
        let mut prompt = prompt_body(id, text, as_user, now, STEER_LIFETIME);
        prompt["mode"] = json!(mode);
        if let Some(turn) = turn {
            prompt["turn"] = json!(turn);
        }
        write_json(&file, &prompt)
    }

    /// What the plugin wrote back for the words `id` left for `session`, as
    /// it stands: `takenAt`, then for a steer `steeredInto` (the turn it went
    /// into) with `startedAt`, or `refused`, or `expiredAt`. None when there
    /// is no file.
    pub fn outcome(&self, session: &str, id: &str) -> Result<Option<Value>, Refusal> {
        let path = self.prompt(session, id)?;
        read_outcome(|| fs::read(&path))
    }

    /// The turn the steer `id` went into, by the prompt id Claude Code's log
    /// and hooks know it by. None while it has not gone in, and for words
    /// that began a turn of their own.
    pub fn steered_into(&self, session: &str, id: &str) -> Result<Option<String>, Refusal> {
        let outcome = self.outcome(session, id)?;
        Ok(outcome.and_then(|outcome| outcome["steeredInto"].as_str().map(str::to_owned)))
    }

    /// Who asked for the message `id`: an agent, unless its file says. One
    /// left before Agent HUD kept this does not, nor does an unreadable one.
    pub fn asked_by(&self, session: &str, id: &str) -> By {
        let read = || {
            let bytes = fs::read(self.prompt(session, id).ok()?).ok()?;
            let mut prompt = serde_json::from_slice::<Value>(&bytes).ok()?;
            serde_json::from_value(prompt.get_mut("by")?.take()).ok()
        };
        read().unwrap_or_default()
    }

    /// Leaves `text` for `session` as the answer to its question: refused when
    /// it is empty, starts with a slash (Claude Code would run a command as the
    /// user) or the session is not running the plugin. Returns its identity.
    /// Each answer clears what earlier ones left, so the folder does not grow.
    pub fn hand(&self, session: &str, text: &str, now: SystemTime) -> Result<String, Refusal> {
        if text.trim().is_empty() {
            return Err(Refusal::InvalidInput("Nothing to send".into()));
        }
        if text.trim_start().starts_with('/') {
            return Err(Refusal::Rejected(
                "Claude plugins cannot submit slash commands".into(),
            ));
        }
        if !valid_name(session) {
            return Err(Refusal::InvalidInput("identity".into()));
        }
        if !self.loaded(now).contains(session) {
            return Err(Refusal::NotLoaded);
        }
        self.sweep(now);
        let id = identity(now);
        self.leave(session, &id, text, false, now)?;
        Ok(id)
    }

    /// How the words `id` left for `session` stand, and the plugin's reason
    /// when it refused them; None when there is no such file.
    pub fn state(
        &self,
        session: &str,
        id: &str,
        now: SystemTime,
    ) -> Result<Option<(PromptState, Option<String>)>, Refusal> {
        Ok(self
            .state_with_channel(session, id, now)?
            .map(|(state, reason, _)| (state, reason)))
    }

    pub(crate) fn state_with_channel(
        &self,
        session: &str,
        id: &str,
        now: SystemTime,
    ) -> Result<
        Option<(
            PromptState,
            Option<String>,
            Option<agent_hud_agents::brand::Means>,
        )>,
        Refusal,
    > {
        let Some(value) = self.outcome(session, id)? else {
            return Ok(None);
        };
        let reason = value
            .get("refused")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let state = if value.get("cancelledAt").is_some() {
            PromptState::Cancelled
        } else if value.get("expiredAt").is_some() {
            PromptState::Expired
        } else if value.get("refused").is_some() {
            PromptState::Refused
        } else if value.get("startedAt").is_some() {
            match value["steeredInto"].is_string() {
                true => PromptState::Steered,
                false => PromptState::Started,
            }
        } else if value.get("takenAt").is_some() {
            PromptState::Taken
        } else if value
            .get("expiresAt")
            .and_then(Value::as_u64)
            .is_some_and(|at| at <= millis(now))
        {
            PromptState::Expired
        } else if self.cancel_path(session, id)?.exists() {
            PromptState::CancelRequested
        } else {
            PromptState::Waiting
        };
        let channel = value
            .get("channel")
            .and_then(|v| serde_json::from_value(v.clone()).ok());
        Ok(Some((state, reason, channel)))
    }

    /// Asks the plugin not to submit `id`. Only the plugin can confirm a
    /// withdrawal; once it took the words, they can no longer be withdrawn.
    pub fn cancel(&self, session: &str, id: &str) -> Result<PromptState, Refusal> {
        let Some((state, _)) = self.state(session, id, SystemTime::now())? else {
            return Err(Refusal::Unsupported(
                "Prompt file no longer exists; acceptance cannot be inferred".into(),
            ));
        };
        match state {
            PromptState::Waiting | PromptState::CancelRequested => {
                write_json(
                    &self.cancel_path(session, id)?,
                    &json!({"cancelledAt":millis(SystemTime::now())}),
                )?;
                Ok(PromptState::CancelRequested)
            }
            PromptState::Cancelled | PromptState::Expired | PromptState::Refused => Ok(state),
            PromptState::Taken | PromptState::Started | PromptState::Steered => {
                Err(Refusal::Unsupported(
                    "The plugin already took this input; it cannot be withdrawn safely".into(),
                ))
            }
        }
    }

    pub(crate) fn prompt(&self, session: &str, id: &str) -> Result<PathBuf, Refusal> {
        if !valid_name(session) || !valid_name(id) {
            return Err(Refusal::InvalidInput("identity".into()));
        }
        Ok(self
            .directory
            .join("prompts")
            .join(session)
            .join(format!("{id}.json")))
    }

    pub(crate) fn cancel_path(&self, session: &str, id: &str) -> Result<PathBuf, Refusal> {
        Ok(self.prompt(session, id)?.with_extension("cancel"))
    }
}

// A plugin can truncate the prompt before writing its acknowledgement.
// Only read again on an incomplete snapshot. Never submit the prompt twice.
fn read_outcome(
    mut read: impl FnMut() -> std::io::Result<Vec<u8>>,
) -> Result<Option<Value>, Refusal> {
    let mut delays = [5, 15, 30, 50].into_iter();
    loop {
        let data = match read() {
            Ok(data) => data,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        match serde_json::from_slice(&data) {
            Ok(value) => return Ok(Some(value)),
            Err(error) => {
                if error.is_eof() {
                    if let Some(ms) = delays.next() {
                        std::thread::sleep(std::time::Duration::from_millis(ms));
                        continue;
                    }
                }
                return Err(Refusal::Protocol(error.to_string()));
            }
        }
    }
}

#[cfg(test)]
mod receipt_tests {
    use super::*;

    #[test]
    fn incomplete_plugin_writes_are_read_again() {
        let mut snapshots =
            ["", r#"{"takenAt":"#, r#"{"takenAt":1,"steeredInto":"3"}"#].into_iter();
        let result = read_outcome(|| Ok(snapshots.next().unwrap().as_bytes().to_vec())).unwrap();
        assert_eq!(result.unwrap()["steeredInto"], "3");
    }

    #[test]
    fn invalid_or_permanently_truncated_receipts_are_protocol_errors() {
        for (bytes, expected) in [("!", 1), ("", 5)] {
            let mut reads = 0;
            let result = read_outcome(|| {
                reads += 1;
                Ok(bytes.as_bytes().to_vec())
            });
            assert!(matches!(result, Err(Refusal::Protocol(_))));
            assert_eq!(reads, expected);
        }
    }
}
