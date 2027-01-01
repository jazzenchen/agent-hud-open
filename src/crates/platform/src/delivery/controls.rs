//! What a person may do to a session's turn in progress from a page or a
//! phone: put words into it (steer) and stop it, by what its client takes
//! now. Claude's plugin reports the exact main turn it can abort.
//! Only the live Codex writer can steer or interrupt its turn.
use super::*;
use agent_hud_agents::brand::Means;

/// Whether a turn in progress takes a steer, and a stop, now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TurnControls {
    pub steer: bool,
    pub stop: bool,
}

impl LocalClients {
    /// Refresh a row when the plugin observes a turn change between transcript updates.
    pub fn claude_turns(&self) -> std::collections::BTreeMap<String, String> {
        let mut turns = crate::claude_plugin::ClaudeChannel::new(self.paths.claude_channel.clone())
            .checked_in(SystemTime::now())
            .filter_map(|(session, check)| {
                crate::claude_plugin::ClaudeChannel::abortable(&check)
                    .or_else(|| {
                        check["stoppedPrompt"]
                            .as_str()
                            .map(|id| format!("stopped:{id}"))
                    })
                    .map(|turn| (session, turn))
            })
            .collect();
        self.claude_sessions.project(&mut turns);
        turns
    }
    pub fn managed_claude_turn(&self, session: &str) -> Option<String> {
        self.claude_sessions.turn(session)
    }
    /// Absence of a running turn alone is not evidence of interruption.
    pub fn claude_stopped(&self, session: &str, prompt: &str) -> bool {
        if self.claude_sessions.owns(session) {
            return self.claude_sessions.stopped(session, prompt);
        }
        !prompt.is_empty()
            && crate::claude_plugin::ClaudeChannel::new(self.paths.claude_channel.clone())
                .fresh_entry(session, SystemTime::now())
                .is_some_and(|entry| {
                    entry["stopTurn"].is_null() && entry["stoppedPrompt"] == prompt
                })
    }
    /// Native turn identities can change independently of transcript revisions.
    pub fn deepseek_turns(&self) -> impl Iterator<Item = (String, String)> + '_ {
        self.deepseek
            .iter()
            .flat_map(|channel| channel.live_turns())
    }
    /// Only an explicit idle check-in can supersede a running transcript.
    pub fn deepseek_idle(&self, session: &str) -> bool {
        self.deepseek
            .as_ref()
            .and_then(|channel| channel.live_turn(session))
            .is_some_and(|turn| turn.is_null())
    }
    pub fn deepseek_turn(&self, session: &str) -> Option<String> {
        Some(
            self.deepseek
                .as_ref()?
                .live_turn(session)?
                .as_str()?
                .to_owned(),
        )
    }
    pub fn codex_turns(&self) -> std::collections::BTreeMap<String, String> {
        codex::managed::turns(&self.paths.codex_data)
    }
    /// This includes Desktop's live turn on the shared daemon even without a
    /// HUD writer. An open transcript or a writer lock cannot grant controls.
    pub fn codex_turn(&self, session: &str) -> Option<String> {
        codex::managed::current(&self.paths.codex_data, session)
    }
    /// What session `session`'s turn in progress takes now. Asked only of a
    /// running session; a stop or steer is checked again when it comes.
    pub fn turn_controls(&self, provider: Provider, session: &str) -> TurnControls {
        self.turn_controls_for(provider, session, By::Here)
    }

    pub fn turn_controls_for(&self, provider: Provider, session: &str, by: By) -> TurnControls {
        let route = self.route(provider, session, true);
        let declared = |op| route.pick(self.access, by, op, false).means();
        let steer = declared(Operation::Steer);
        let stop = declared(Operation::Interrupt);
        if steer.is_none() && stop.is_none() {
            return TurnControls::default();
        }
        // Only the live writer of the selected channel can confirm a control.
        // Read each plugin once for both operations, even on a busy page.
        let running = |means, live| TurnControls {
            steer: steer == Some(means) && live,
            stop: stop == Some(means) && live,
        };
        match provider {
            Provider::Codex => running(Means::Run, route.codex_turn.is_some()),
            Provider::Claude if self.claude_sessions.owns(session) => {
                running(Means::Run, self.managed_claude_turn(session).is_some())
            }
            Provider::Claude => {
                use crate::claude_plugin::ClaudeChannel;
                let channel = ClaudeChannel::new(self.paths.claude_channel.clone());
                let Some(entry) = channel.fresh_entry(session, SystemTime::now()) else {
                    return TurnControls::default();
                };
                // Older plugins omit stopTurn. An explicit null reports idle.
                let abortable = ClaudeChannel::abortable(&entry).is_some();
                TurnControls {
                    steer: steer == Some(Means::Plugin)
                        && entry["steers"] == true
                        && entry["asleep"] != true
                        && (abortable || entry.get("stopTurn").is_none()),
                    stop: stop == Some(Means::Plugin) && abortable,
                }
            }
            Provider::DeepSeek => {
                let Some(channel) = self.deepseek.as_ref() else {
                    return TurnControls::default();
                };
                if !channel.runs(session, SystemTime::now()) || self.deepseek_idle(session) {
                    return TurnControls::default();
                }
                TurnControls {
                    steer: steer == Some(Means::Plugin) && channel.takes_steer(session),
                    stop: stop == Some(Means::Plugin) && channel.takes_stop(session),
                }
            }
            _ if self.to_server(provider, session) => running(
                Means::Acp,
                self.acp
                    .as_ref()
                    .is_some_and(|acp| acp.running(provider, session)),
            ),
            Provider::Antigravity => running(
                Means::LanguageServer,
                !antigravity::of_command_line(session),
            ),
            _ => TurnControls::default(),
        }
    }
    /// Whether the words of `request` may go into its session's turn in
    /// progress now. Not where they name a model, a thinking or permission
    /// level, or are one of Claude Code's slash commands: those run before a
    /// turn, so such a message waits for this one to end.
    pub fn steers(&self, request: &SendRequest) -> bool {
        self.steers_for(request, By::Here)
    }
    pub fn steers_for(&self, request: &SendRequest, by: By) -> bool {
        !request.needs_new_turn()
            && self
                .turn_controls_for(request.provider, &request.session_id, by)
                .steer
    }
}

impl SendRequest {
    /// Check before withdrawing a queued message to steer it. Grok's
    /// interjection carries text alone, with no pictures or mode changes.
    pub(super) fn needs_new_turn(&self) -> bool {
        self.model.is_some()
            || self.sets_session()
            || (self.provider == Provider::Grok && !self.images.is_empty())
            || (self.provider == Provider::Claude && slash::parse(&self.text).is_some())
    }
}

/// Who has a session open now, asked when the person wants to know (a mark
/// on a session's page) or when a stop or steer comes: never on every pass,
/// since naming a holder looks at the processes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Holding {
    /// Nothing has it open: a message runs at once, in `codex exec resume`
    /// or the desktop app.
    Nobody,
    /// Agent HUD runs it itself.
    AgentHud,
    /// Another program has it open, named where known: it takes messages
    /// from the queue, and its turns are stopped and steered there.
    Elsewhere(Option<String>),
}

impl LocalClients {
    /// Who has Codex session `session` open now.
    pub fn codex_holding(&self, session: &str) -> Holding {
        if self.codex_turn(session).is_some() {
            return Holding::AgentHud;
        }
        let data = &self.paths.codex_data;
        if !valid_uuid(session) || !codex::thread_open(data, session) {
            return Holding::Nobody;
        }
        let lock = data
            .join("thread-writer-locks")
            .join(format!("{session}.lock"));
        match crate::os::file_holder(&lock) {
            Some(name) if name == crate::os::OURS => Holding::AgentHud,
            name => Holding::Elsewhere(name),
        }
    }

    /// Without a live turn from our own connection or the shared daemon,
    /// tell the person which program can steer or stop the turn.
    pub(super) fn codex_turn_refused(&self, request: &SendRequest) -> Option<Failure> {
        let turn = matches!(request.operation, Operation::Steer | Operation::Interrupt);
        (request.provider == Provider::Codex
            && turn
            && self.codex_turn(&request.session_id).is_none())
        .then(|| Failure::Rejected(self.codex_holding(&request.session_id).turn_refused()))
    }
}

impl Holding {
    /// The code a stop or a steer of this session's turn is refused with,
    /// naming who has it open.
    pub fn turn_refused(&self) -> String {
        undelivered::turn_elsewhere(match self {
            Self::Elsewhere(name) => name.as_deref(),
            Self::AgentHud => Some(crate::os::OURS),
            Self::Nobody => None,
        })
    }
}
