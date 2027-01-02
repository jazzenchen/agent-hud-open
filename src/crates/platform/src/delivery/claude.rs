//! Claude Code sessions take a message through Agent HUD's Claude Code
//! plugin (`crate::claude_plugin`: its files, its install, its check-ins and
//! the HUD's answers). Here a message goes into an existing session: a send
//! is checked before it is journaled, left in the folder the plugin shares
//! with the app, and read back for how it went. It waits for the session to
//! be idle, or as a steer goes into the turn in progress (`steer`).
use super::*;
use crate::claude_plugin::{self as plugin, PromptState, Refusal};
use std::{collections::HashSet, path::PathBuf, time::SystemTime};

mod archive;
mod folder;
pub(super) mod managed;
mod session;
mod steer;
pub(in crate::delivery) use session::SessionDriver;

/// The most characters ZCode takes from a hook's reply.
const ZCODE_HOOK_TEXT: usize = 24_000;

pub(super) const UNAVAILABLE_REASON: &str = "Claude plugin check-in is missing or expired";

impl From<Refusal> for Failure {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::InvalidInput(reason) => Self::InvalidInput(reason),
            Refusal::Rejected(reason) => Self::Rejected(reason),
            Refusal::NotLoaded => Self::Unavailable(UNAVAILABLE_REASON.into()),
            Refusal::IdentityConflict => Self::IdentityConflict,
            Refusal::Unsupported(reason) => Self::Unsupported(reason),
            Refusal::Io(reason) => Self::Io(reason),
            Refusal::Protocol(reason) => Self::Protocol(reason),
        }
    }
}

/// The folder Agent HUD's Claude Code plugin shares with the app.
#[derive(Clone, Debug)]
pub struct ClaudeChannel(plugin::ClaudeChannel);

impl ClaudeChannel {
    pub fn new(directory: PathBuf) -> Self {
        Self(plugin::ClaudeChannel::new(directory))
    }
    /// The sessions running the plugin now.
    pub fn loaded(&self, now: SystemTime) -> HashSet<String> {
        self.0.loaded(now)
    }
    /// Whether the Claude app only holds `session` ready
    /// (`plugin::ClaudeChannel::asleep`).
    pub fn asleep(&self, session: &str, now: SystemTime) -> bool {
        self.0.asleep(session, now)
    }
    /// Reject input that cannot be handed over before the caller journals a send.
    pub(super) fn check_request(&self, request: &SendRequest, now: SystemTime) -> Result<()> {
        if request.operation == Operation::Interrupt {
            if !request.text.is_empty()
                || request.sets_session()
                || request.model.is_some()
                || !request.images.is_empty()
                || request
                    .expected_turn_id
                    .as_deref()
                    .is_some_and(|s| s.trim().is_empty())
            {
                return Err(Failure::InvalidInput(
                    "A stop accepts only a turn identity".into(),
                ));
            }
            return self.stop_target(request, now).map(|_| ());
        }
        let steer = request.operation == Operation::Steer;
        if !steer
            && request.operation != Operation::Automatic
            && request.operation != Operation::Enqueue
        {
            return Err(Failure::Unsupported(
                "Claude's plugin submits a message once the session is idle or steers it into the turn in progress".into(),
            ));
        }
        let command = slash::parse(&request.text).is_some();
        if request.text.starts_with('/') && !command {
            return Err(Failure::Rejected(
                "Claude plugins cannot submit slash commands".into(),
            ));
        }
        let entry = self
            .0
            .fresh_entry(&request.session_id, now)
            .ok_or_else(|| Failure::Unavailable(UNAVAILABLE_REASON.into()))?;
        // A warm Desktop worker polls the durable inbox but won't claim
        // ordinary prompts until its first turn. Never defer a control.
        if entry["asleep"] == true
            && (steer || command || request.model.is_some() || request.reasoning_effort.is_some())
        {
            return Err(Failure::Unavailable(UNAVAILABLE_REASON.into()));
        }
        if steer {
            return self.check_steer(request);
        }
        // An older plugin would leave out what it does not know.
        let switches = command || request.model.is_some() || request.reasoning_effort.is_some();
        if switches && self.0.channel_version(&request.session_id) < Some(slash::SWITCHES_VERSION) {
            return Err(Failure::Unsupported(
                "This session's Agent HUD plugin is older: start a new session, or run /reload-plugins in Claude".into(),
            ));
        }
        Ok(())
    }
    fn stop_target(&self, request: &SendRequest, now: SystemTime) -> Result<String> {
        let active = self
            .0
            .stop_turn(&request.session_id, now)
            .ok_or_else(|| Failure::Unavailable("Claude has no interruptible turn".into()))?;
        Ok(request.expected_turn_id.clone().unwrap_or(active))
    }
    /// Leaves the words for the plugin, to read back later how they went; a
    /// steer is waited for, and names its turn.
    pub(super) fn leave(
        &self,
        request: &SendRequest,
        now: SystemTime,
    ) -> Result<(DeliveryState, Option<String>)> {
        if request.operation == Operation::Interrupt {
            let target = self.stop_target(request, now)?;
            let (session, id) = (&request.session_id, &request.request_id);
            self.0
                .leave_for_turn(session, id, ("", false), "stop", Some(&target), now)?;
            return super::steer::stopped(
                || Ok(self.0.outcome(session, id)?),
                "Claude did not take the stop in time",
            );
        }
        if request.operation == Operation::Steer {
            return self.steer(request, now);
        }
        Ok((self.leave_key(&request.session_id, request, now)?, None))
    }
    pub(super) fn check_hook_request(&self, request: &SendRequest) -> Result<()> {
        if request.operation != Operation::Automatic && request.operation != Operation::Enqueue {
            return Err(Failure::Unsupported(
                "Completion hook submits only when the current turn finishes".into(),
            ));
        }
        if request.text.starts_with('/') {
            return Err(Failure::Rejected(
                "Completion hooks cannot submit slash commands".into(),
            ));
        }
        if hook_session_key(request.provider, &request.session_id).is_none() {
            return Err(Failure::InvalidInput("identity".into()));
        }
        // ZCode cuts what a hook hands it at 24,000 characters; Agent HUD
        // never cuts a message, so a longer one is refused here.
        let length = request.text.chars().count();
        if request.provider == Provider::ZCode && length > ZCODE_HOOK_TEXT {
            return Err(Failure::Rejected(format!(
                "ZCode takes at most {ZCODE_HOOK_TEXT} characters from a hook; this message has {length}"
            )));
        }
        Ok(())
    }
    fn leave_key(
        &self,
        key: &str,
        request: &SendRequest,
        now: SystemTime,
    ) -> Result<DeliveryState> {
        // What the plugin runs before the words, or in their place.
        let mut more = Vec::new();
        if let Some(model) = &request.model {
            more.push(("model", serde_json::json!(model)));
        }
        if let Some(effort) = &request.reasoning_effort {
            more.push(("effort", serde_json::json!(effort)));
        }
        if let Some((name, args)) = slash::parse(&request.text) {
            more.push(("command", serde_json::json!({"name": name, "args": args})));
        }
        self.0.leave_all(
            key,
            &request.request_id,
            &request.text,
            request.form == PromptForm::Own,
            more,
            now,
        )?;
        Ok(DeliveryState::Waiting)
    }
    /// Leaves a message in the hook channel, with who asked for it.
    pub(super) fn leave_asked(
        &self,
        key: &str,
        request: &SendRequest,
        by: By,
        now: SystemTime,
    ) -> Result<DeliveryState> {
        let mut fields = vec![("by", serde_json::json!(by))];
        if request.provider == Provider::Trae && request.session_id.starts_with("trae-cn:") {
            fields.push(("targetSession", serde_json::json!(request.session_id)));
        }
        self.0.leave_all(
            key,
            &request.request_id,
            &request.text,
            request.form == PromptForm::Own,
            fields,
            now,
        )?;
        Ok(DeliveryState::Waiting)
    }
    pub(super) fn state(
        &self,
        session: &str,
        request: &str,
        now: SystemTime,
    ) -> Result<
        Option<(
            DeliveryState,
            Option<String>,
            Option<agent_hud_agents::brand::Means>,
        )>,
    > {
        Ok(self
            .0
            .state_with_channel(session, request, now)?
            .map(|(state, reason, channel)| (delivery(state), reason, channel)))
    }
    pub(super) fn cancel(&self, session: &str, request: &str) -> Result<DeliveryState> {
        match self.0.cancel(session, request) {
            Ok(state) => Ok(delivery(state)),
            // No file: acceptance cannot be inferred, so never claim a withdrawal.
            Err(Refusal::Unsupported(reason)) if reason.starts_with("Prompt file") => {
                Err(Failure::Unavailable(reason))
            }
            Err(refusal) => Err(refusal.into()),
        }
    }
    /// `plugin::ClaudeChannel::take_back`.
    pub(super) fn take_back(
        &self,
        session: &str,
        request: &str,
        claims: bool,
        now: SystemTime,
    ) -> Result<plugin::TakenBack> {
        Ok(self.0.take_back(session, request, claims, now)?)
    }
    /// Who asked for the message `request` (`plugin::ClaudeChannel::asked_by`).
    pub(super) fn asked_by(&self, key: &str, request: &str) -> By {
        self.0.asked_by(key, request)
    }
    /// Claims the waiting message `request` for a sender that hands it
    /// over itself (`plugin::ClaudeChannel::claim`): its text, or None.
    pub(super) fn claim(
        &self,
        key: &str,
        request: &str,
        now: SystemTime,
    ) -> Result<Option<String>> {
        Ok(self.0.claim(key, request, now)?)
    }
    /// The session took what `claim` took for it.
    pub(super) fn started(&self, key: &str, request: &str, now: SystemTime) -> Result<()> {
        Ok(self.0.started(key, request, now)?)
    }
    /// Gives back what `claim` took: the session's own hook takes it again.
    pub(super) fn put_back(&self, key: &str, request: &str) -> Result<()> {
        Ok(self.0.put_back(key, request)?)
    }
    pub fn sweep(&self, now: SystemTime) -> Result<()> {
        self.0.sweep(now);
        Ok(())
    }
}

pub(super) fn delivery(state: PromptState) -> DeliveryState {
    match state {
        PromptState::Waiting => DeliveryState::Waiting,
        PromptState::CancelRequested => DeliveryState::CancelRequested,
        PromptState::Taken => DeliveryState::Taken,
        PromptState::Started => DeliveryState::Started,
        PromptState::Steered => DeliveryState::Steered,
        PromptState::Refused => DeliveryState::Refused,
        PromptState::Cancelled => DeliveryState::Cancelled,
        PromptState::Expired => DeliveryState::Expired,
    }
}

pub(super) const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

/// Claude Code's models: it has no list to ask, so the short names it
/// resolves itself (any full model name is taken too). Its own choice is
/// the `model` in its user settings; none leaves it to the account.
pub(super) fn models(claude_config: &std::path::Path) -> models::Models {
    let settings = std::fs::read(claude_config.join("settings.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .unwrap_or_default();
    // `/effort`'s levels; a model that takes fewer is lowered by Claude Code.
    let efforts = EFFORTS
        .map(|id| models::ReasoningEffort {
            id: id.into(),
            name: id.into(),
            description: None,
        })
        .to_vec();
    let alias = |id: &str, name: &str| models::Model {
        id: id.into(),
        name: name.into(),
        quota: None,
        supported_reasoning_efforts: Some(efforts.clone()),
        default_reasoning_effort: None,
    };
    models::Models {
        provider: Provider::Claude,
        default: models::text(&settings["model"]),
        default_reasoning_effort: None,
        models: vec![
            alias("opus", "Opus"),
            alias("sonnet", "Sonnet"),
            alias("haiku", "Haiku"),
        ],
        aliases: true,
    }
}
