//! What a person may do to a session's turn in progress from a page or a
//! phone: put words into it (steer) and stop it, by what its client takes
//! now. Claude's plugin reports the exact main turn it can abort.
//! Only the live Codex writer can steer or interrupt its turn.
use super::*;
use agent_hud_agents::brand::{Can, Way};

impl TurnControls {
    fn enabled(way: &Way, steer: bool, stop: bool) -> Self {
        Self {
            steer: steer && way.can(Can::Steer),
            stop: stop && way.can(Can::Stop),
        }
    }
}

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
    /// Pin controls to this writer's exact native turn, never a session origin.
    pub fn codex_turn(&self, session: &str) -> Option<String> {
        codex::managed::current(&self.paths.codex_data, session)
    }
    /// What session `session`'s turn in progress takes now. Asked only of a
    /// running session; a stop or steer is checked again when it comes.
    pub fn turn_controls(&self, provider: Provider, session: &str) -> TurnControls {
        match provider {
            Provider::Codex if self.codex_turn(session).is_some() => {
                TurnControls::enabled(&agent_hud_agents::codex::brand::MANAGED, true, true)
            }
            Provider::Antigravity => {
                let takes = self.antigravity_takes_steer(session);
                TurnControls {
                    steer: takes,
                    stop: takes,
                }
            }
            Provider::DeepSeek
                if self
                    .deepseek
                    .as_ref()
                    .and_then(|channel| channel.live_turn(session))
                    .is_some_and(|turn| turn.is_null()) =>
            {
                TurnControls::default()
            }
            Provider::DeepSeek => TurnControls {
                steer: self.deepseek_takes_steer(session),
                stop: self
                    .deepseek
                    .as_ref()
                    .is_some_and(|channel| channel.takes_stop(session)),
            },
            Provider::Claude => {
                if self.claude_sessions.owns(session) {
                    let running = self.managed_claude_turn(session).is_some();
                    return TurnControls::enabled(
                        &agent_hud_agents::claude::brand::MANAGED,
                        running,
                        running,
                    );
                }
                use crate::claude_plugin::ClaudeChannel;
                let channel = ClaudeChannel::new(self.paths.claude_channel.clone());
                let Some(entry) = channel.fresh_entry(session, SystemTime::now()) else {
                    return TurnControls::default();
                };
                // A null stopTurn explicitly reports idle even if the transcript
                // still shows a running turn. Older plugins omit the field.
                let stop = ClaudeChannel::abortable(&entry).is_some();
                TurnControls::enabled(
                    &agent_hud_agents::claude::brand::PLUGIN,
                    entry["steers"] == true
                        && entry["asleep"] != true
                        && (stop || entry.get("stopTurn").is_none()),
                    stop,
                )
            }
            provider if self.to_server(provider, session) => TurnControls {
                steer: false,
                stop: self.acp_running(provider, session),
            },
            _ => TurnControls::default(),
        }
    }
    /// Whether the words of `request` may go into its session's turn in
    /// progress now. Not where they name a model, a thinking or permission
    /// level, or are one of Claude Code's slash commands: those run before a
    /// turn, so such a message waits for this one to end.
    pub fn steers(&self, request: &SendRequest) -> bool {
        let before_a_turn = request.model.is_some()
            || request.sets_session()
            || (request.provider == Provider::Claude && slash::parse(&request.text).is_some());
        !before_a_turn
            && self
                .turn_controls(request.provider, &request.session_id)
                .steer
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

    /// A stop or a steer of a Codex turn, refused naming the program that
    /// has it open: Codex's turns are stopped and steered only there.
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
