//! The folder the plugin and the app share: check-ins and words for a
//! session, the notes that name a call's session, and the module itself.
use super::{file_name, HudTools, CALL_LIFETIME, SCRIPT};
use crate::claude_plugin::{file_age, valid_name, ClaudeChannel, Refusal};
use serde_json::Value;
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

/// Notes, answers and asks a crashed host left behind go after a day.
const LEFTOVER_LIFETIME: Duration = Duration::from_secs(86_400);

/// The folder the plugin and the app share.
#[derive(Clone, Debug)]
pub struct DeepSeekChannel {
    pub(super) directory: PathBuf,
    pub(super) prompts: ClaudeChannel,
}

impl DeepSeekChannel {
    pub fn new(directory: PathBuf) -> Self {
        Self {
            prompts: ClaudeChannel::new(directory.clone()),
            directory,
        }
    }

    pub(crate) fn turn(&self, session: &str, now: SystemTime) -> Option<Value> {
        self.prompts.fresh_entry(session, now)?.get("turn").cloned()
    }

    pub(crate) fn turns(&self, now: SystemTime) -> impl Iterator<Item = (String, String)> {
        self.prompts.checked_in(now).filter_map(|(id, entry)| {
            Some((format!("deepseek:{id}"), entry["turn"].as_str()?.to_owned()))
        })
    }

    pub fn directory(&self) -> &Path {
        &self.directory
    }

    /// The sessions that checked in lately and have not ended.
    pub fn loaded(&self, now: SystemTime) -> HashSet<String> {
        self.prompts.loaded(now)
    }

    pub(crate) fn takes_words(&self, session: &str, now: SystemTime) -> bool {
        self.prompts
            .fresh_entry(session, now)
            .is_some_and(|entry| entry["asleep"] != true)
    }

    /// When `session` last checked in; None when it never did or has ended.
    pub fn last_check_in(&self, session: &str) -> Option<SystemTime> {
        self.prompts.last_check_in(session)
    }

    /// Leaves `text` for `session` as its next message, under the caller's
    /// identity `id`, switching the session to `model` first when one is
    /// named (`{"provider","model"}`). The caller checks the session is
    /// loaded first, and that its plugin takes a model
    /// (`channel_version`).
    pub fn leave(
        &self,
        session: &str,
        id: &str,
        text: &str,
        model: Option<&Value>,
        now: SystemTime,
    ) -> Result<(), Refusal> {
        self.prompts.leave_with(
            session,
            id,
            text,
            false,
            model.map(|model| ("model", model.clone())),
            now,
        )
    }

    /// Leaves `text` for `session` to go into its turn in progress (a
    /// steer), under the caller's identity `id`: the plugin refuses it when
    /// no turn runs, or the session waits on an approval or a question, and
    /// never queues it instead. It names the turn it went into
    /// (`steer_outcome`). Taken only within `STEER_LIFETIME`, so a steer
    /// never lands late. The caller checks the session is loaded first, and
    /// that its plugin takes a steer (`channel_version`).
    pub fn leave_steer(
        &self,
        session: &str,
        id: &str,
        text: &str,
        now: SystemTime,
    ) -> Result<(), Refusal> {
        self.leave_pinned(session, id, text, None, now)
    }

    pub(crate) fn leave_pinned(
        &self,
        session: &str,
        id: &str,
        text: &str,
        turn: Option<&str>,
        now: SystemTime,
    ) -> Result<(), Refusal> {
        self.prompts
            .leave_for_turn(session, id, (text, false), "steer", turn, now)
    }

    /// Leaves a stop for `session`'s turn in progress, under the caller's
    /// identity `id`, with the same lifetime as a steer: the plugin ends the
    /// turn through Harness's own `cancel` and writes back the turn it
    /// stopped, or refuses when no turn runs (`outcome`). With `turn` named
    /// it stops only that turn, and refuses when another one runs. Only a
    /// plugin whose `channel_version` says so takes one.
    pub fn leave_stop(
        &self,
        session: &str,
        id: &str,
        turn: Option<&str>,
        now: SystemTime,
    ) -> Result<(), Refusal> {
        self.prompts
            .leave_for_turn(session, id, ("", false), "stop", turn, now)
    }

    /// What the plugin wrote back for the words `id` left for `session`:
    /// `takenAt`, then `steeredInto` (the turn a steer went into) with
    /// `startedAt`, or `stopped` (the turn a stop ended) with `stoppedAt`,
    /// or `refused`, or `expiredAt`. None when there is no file.
    pub fn outcome(&self, session: &str, id: &str) -> Result<Option<Value>, Refusal> {
        self.prompts.outcome(session, id)
    }

    /// The turn the steer `id` went into (`ClaudeChannel::steered_into`).
    pub fn steered_into(&self, session: &str, id: &str) -> Result<Option<String>, Refusal> {
        self.prompts.steered_into(session, id)
    }

    /// The process id of the Harness host that has `session` open: the one
    /// it checked in from lately, while it has not ended. A desktop app's
    /// host runs as the app's own program, so this names which app it is.
    pub fn host(&self, session: &str, now: SystemTime) -> Option<u32> {
        let at = self.last_check_in(session)?;
        if now.duration_since(at).unwrap_or_default() >= crate::claude_plugin::CHECK_IN_LIFETIME {
            return None;
        }
        u32::try_from(self.session_check_in(session)?["host"].as_u64()?).ok()
    }

    /// What `session` last wrote at its check-in.
    fn session_check_in(&self, session: &str) -> Option<Value> {
        if !valid_name(session) {
            return None;
        }
        let file = self
            .directory
            .join("sessions")
            .join(format!("{session}.json"));
        serde_json::from_slice(&fs::read(file).ok()?).ok()
    }

    /// The channel version of the plugin `session` last checked in from:
    /// 2 and later choose a model for a message or a new session; 3 and
    /// later take a steer; 8 and later say whether Agent HUD's MCP tools
    /// are there (`hud_tools`).
    pub fn channel_version(&self, session: &str) -> u64 {
        self.session_check_in(session)
            .and_then(|value| value["channelVersion"].as_u64())
            .unwrap_or(0)
    }

    /// Whether `session` sees one of Agent HUD's MCP tools, as its last
    /// check-in says; None when it does not say.
    pub fn hud_tools(&self, session: &str) -> Option<bool> {
        self.session_check_in(session)?["hudTools"].as_bool()
    }

    /// How Agent HUD's MCP tools stand in the host that has `session` open,
    /// when the session has none of them because that host's entry is
    /// turned off, failed or never connected (`HudTools::cut`): the session
    /// takes messages but cannot reply. None when it has them, or nothing
    /// says.
    pub fn without_tools(&self, session: &str, now: SystemTime) -> Option<HudTools> {
        if self.hud_tools(session) != Some(false) {
            return None;
        }
        let host = self.host(session, now)?;
        let hosts = self.hosts(now).into_iter();
        let tools = hosts
            .filter(|it| it.process == host)
            .find_map(|it| it.hud_tools);
        tools.filter(HudTools::cut)
    }

    /// Leaves `text` for a loaded `session`; refused when it is empty or
    /// starts with a slash. Returns its identity.
    pub fn hand(&self, session: &str, text: &str, now: SystemTime) -> Result<String, Refusal> {
        self.prompts.hand(session, text, now)
    }

    /// The session calling `tool` with `arguments` in the Harness host whose
    /// process is `host`, from the note the plugin leaves while the call
    /// runs. None when no note matches, or when two sessions make the same
    /// call at once.
    pub fn caller(
        &self,
        host: u32,
        tool: &str,
        arguments: &Value,
        now: SystemTime,
    ) -> Option<String> {
        let folder = self.directory.join("calls").join(host.to_string());
        let mut found: Option<String> = None;
        for entry in fs::read_dir(folder).ok()?.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json")
                || file_age(&path, now) > CALL_LIFETIME
            {
                continue;
            }
            let Some(note) = fs::read(&path)
                .ok()
                .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
            else {
                continue;
            };
            if note["tool"] != tool || note["arguments"] != *arguments {
                continue;
            }
            let Some(session) = note["sessionId"].as_str().filter(|s| valid_name(s)) else {
                continue;
            };
            match &found {
                None => found = Some(session.to_owned()),
                Some(earlier) if earlier == session => {}
                Some(_) => return None,
            }
        }
        found
    }

    /// Writes the module into `folder` (an absolute path) and makes the
    /// channel's folders. Returns the module's path. Files of other versions
    /// stay (`update_other_versions`), so no row ever names a missing file.
    pub fn prepare_plugin(&self, folder: &Path) -> Result<PathBuf, String> {
        if !folder.is_absolute() {
            return Err("The plugin folder must be absolute".into());
        }
        for name in [
            "", "sessions", "prompts", "calls", "asks", "hosts", "starts", "archives",
        ] {
            crate::os::channel_directory(&self.directory.join(name))?;
        }
        crate::os::private_directory(folder)?;
        let file = folder.join(file_name());
        if fs::read(&file).ok().as_deref() != Some(SCRIPT.as_bytes()) {
            crate::claude_plugin::write_private(&file, SCRIPT.as_bytes())
                .map_err(|e| e.to_string())?;
        }
        Ok(file)
    }

    /// Forgets every check-in, word, note and ask, when the plugin is removed.
    pub fn clear(&self) -> Result<(), String> {
        self.prompts.clear()?;
        for name in ["calls", "asks", "hosts", "starts", "archives"] {
            match fs::remove_dir_all(self.directory.join(name)) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(error.to_string()),
            }
        }
        let _ = fs::remove_file(self.directory.join("app.json"));
        Ok(())
    }

    /// Removes old check-ins and words, notes of calls that ended long ago,
    /// and asks and answers a stopped host left behind.
    pub fn sweep(&self, now: SystemTime) {
        self.prompts.sweep(now);
        if let Ok(hosts) = fs::read_dir(self.directory.join("calls")) {
            for host in hosts.flatten() {
                if let Ok(notes) = fs::read_dir(host.path()) {
                    for note in notes.flatten() {
                        if file_age(&note.path(), now) > CALL_LIFETIME {
                            let _ = fs::remove_file(note.path());
                        }
                    }
                }
                let _ = fs::remove_dir(host.path());
            }
        }
        if let Ok(files) = fs::read_dir(self.directory.join("hosts")) {
            for file in files.flatten() {
                if file_age(&file.path(), now) > LEFTOVER_LIFETIME {
                    let _ = fs::remove_file(file.path());
                }
            }
        }
        for name in ["starts", "archives"] {
            let Ok(hosts) = fs::read_dir(self.directory.join(name)) else {
                continue;
            };
            for host in hosts.flatten() {
                if let Ok(requests) = fs::read_dir(host.path()) {
                    for request in requests.flatten() {
                        if file_age(&request.path(), now) > crate::claude_plugin::PROMPT_LIFETIME {
                            let _ = fs::remove_file(request.path());
                        }
                    }
                }
                let _ = fs::remove_dir(host.path());
            }
        }
        if let Ok(files) = fs::read_dir(self.directory.join("asks")) {
            for file in files.flatten() {
                if file_age(&file.path(), now) > LEFTOVER_LIFETIME {
                    let _ = fs::remove_file(file.path());
                }
            }
        }
    }
}
