//! What Agent HUD can do with one session beyond leaving it a message:
//! whether an Antigravity session takes a message at all or into its turn
//! in progress.
use super::*;

impl LocalClients {
    pub fn embedded_cascade(&self) -> Option<String> {
        let id = crate::os::gemini::embedded::current()?;
        gemini::available(None).then_some(id)
    }
    pub fn gemini_antigravity(&self, session: &str) -> bool {
        self.embedded_cascade().as_deref() == Some(antigravity_cascade_id(session))
            && self.managed_antigravity_ready(session).is_none()
    }
    pub fn bound_reply(&self, client: &str, id: &str, call: &str) -> bool {
        client == "gemini" && gemini::bound(id, call)
    }
    pub fn accepts_replies(&self, client: &str, id: &str) -> bool {
        match client {
            "antigravity" => self.antigravity_takes_replies(id),
            "gemini" => !id.starts_with("gemini:mcp:"),
            _ => true,
        }
    }

    /// Whether Agent HUD took session `session` over: its note is kept
    /// beside the start receipts, in `<receipts>/starts` as both apps keep
    /// them (`SessionDrivers::take`).
    pub fn taken_over(&self, provider: Provider, session: &str) -> bool {
        let starts = self.paths.receipts.join("starts");
        super::driver::record::noted(&starts, provider, session)
    }
    /// Why a session of `provider` takes no message where the person chose
    /// one engine alone for it and that engine cannot take one (in English,
    /// its key in the translations); none where nothing is chosen or the
    /// chosen engine can. Whether its program runs now is for each client's
    /// own check.
    /// `engine` is the engine the session belongs to (its row's
    /// `clientId`), where it is known.
    pub fn refused_by_choice(
        &self,
        provider: Provider,
        session_id: &str,
        engine: Option<&str>,
    ) -> Option<&'static str> {
        let on = crate::brand::switched_on;
        self.refused_by((provider, session_id, engine), &on, &crate::brand::chosen)
    }
    /// As [`Self::refused_by_choice`], with the switches on said by `on` and
    /// the choice by `chosen`.
    pub(super) fn refused_by(
        &self,
        (provider, session_id, engine): (Provider, &str, Option<&str>),
        on: &dyn Fn(&agent_hud_agents::brand::Switch) -> bool,
        chosen: &dyn Fn(&agent_hud_agents::brand::Brand) -> agent_hud_agents::brand::Choice,
    ) -> Option<&'static str> {
        use agent_hud_agents::{
            antigravity,
            brand::{Ask, Can, Choice},
            split,
        };
        let brand = agent_hud_agents::brand::by_id(provider.as_str())?;
        // Newer IDE conversations can be recorded in the desktop app's
        // shared store. Let the pinned IDE try to open such a GUI session;
        // message_session verifies the exact conversation on that service.
        // The separate CLI store and the language-server switch still apply.
        let engine = if provider == Provider::Antigravity
            && engine == Some(antigravity::AGENT.id)
            && chosen(brand) == Choice::Ide
        {
            Some(split::ANTIGRAVITY_IDE)
        } else {
            engine
        };
        let here = crate::brand::Here {
            os: crate::brand::OS,
            record: &[],
            on,
            known: &|_| true,
            chosen,
        };
        let ask = Ask {
            what: if provider == Provider::MiniMaxCode {
                &[Can::Idle]
            } else {
                &[Can::TurnEnd]
            },
            engine,
            ours: self.to_server(provider, session_id),
        };
        let pick = here.pick(brand, ask, &|_, _| true);
        (pick.chosen.is_some() && !pick.reason.went()).then(|| pick.words())
    }
    /// Only a verified, managed conversation can be retried on an ACP
    /// availability change. Other sessions retain their own route.
    pub fn managed_antigravity_ready(&self, session: &str) -> Option<bool> {
        let provider = Provider::Antigravity;
        self.acp
            .as_ref()?
            .is_own(provider, session)
            .then(|| self.server_ready(provider))
    }

    /// Whether a reply can come back into Antigravity session `session_id`:
    /// one Agent HUD started with its agy server takes it there. Gemini's
    /// visible code-mode conversation takes it through Accessibility. Other
    /// app sessions use the language server while its switch is on, never
    /// a conversation of its command line's. The agy route opens messages
    /// for Antigravity as a whole, so a session of its apps asking for a
    /// reply keeps it to pick up while the language server is off
    /// (agent-hud-open#245).
    pub fn antigravity_takes_replies(&self, session_id: &str) -> bool {
        let provider = Provider::Antigravity;
        self.managed_antigravity_ready(session_id)
            .unwrap_or_else(|| {
                self.gemini_antigravity(session_id)
                    || (closed_entirely(self.access, provider, Use::LocalService).is_none()
                        && !antigravity::of_command_line(session_id))
            })
    }
    /// Why Antigravity session `session_id` takes no message from the person
    /// while Antigravity's messages are open, as a code: Agent HUD did not
    /// start it with its agy server, and either it is the command line's,
    /// which nothing else reaches (`undelivered::NOT_STARTED_HERE`), or it
    /// is one of the apps', which the language server reaches but its switch
    /// is off (`undelivered::LANGUAGE_SERVER_OFF`). None where a message can
    /// go in, so a page offers its box only where it can.
    pub fn antigravity_refusal(&self, session_id: &str) -> Option<&'static str> {
        use super::undelivered::{LANGUAGE_SERVER_OFF, NOT_STARTED_HERE};
        let provider = Provider::Antigravity;
        let own = self
            .acp
            .as_ref()
            .is_some_and(|acp| acp.is_own(provider, session_id));
        if own || self.gemini_antigravity(session_id) {
            return None;
        }
        if antigravity::of_command_line(session_id) {
            return Some(NOT_STARTED_HERE);
        }
        // Only the language server's route opens it (`access`): closed, its
        // switch is off.
        closed_entirely(self.access, provider, Use::LocalService).map(|_| LANGUAGE_SERVER_OFF)
    }
    /// Whether Antigravity session `session_id` takes no message at all: a
    /// conversation of its command line's that Agent HUD did not start. Its
    /// language server has none of those, and its agy server takes words
    /// only into what it started.
    pub fn antigravity_out_of_reach(&self, session_id: &str) -> bool {
        self.antigravity_refusal(session_id) == Some(undelivered::NOT_STARTED_HERE)
    }
    /// Whether a message goes into a turn in progress of Antigravity session
    /// `session_id`: a session of Agent HUD's own agy server takes a second
    /// prompt while a turn Agent HUD sent runs there; one of the apps' goes
    /// through the language server, while the person has its switch on.
    pub fn antigravity_takes_steer(&self, session_id: &str) -> bool {
        let provider = Provider::Antigravity;
        // Asked of the helper itself: Antigravity is driven over ACP for the
        // sessions it started, though its idle ones are not woken that way
        // (`acp_running` asks only of a client whose are).
        if self.to_server(provider, session_id) {
            return self
                .acp
                .as_ref()
                .is_some_and(|acp| acp.running(provider, session_id));
        }
        super::way::offered(self, provider, Operation::Steer) == Some(true)
    }
}
