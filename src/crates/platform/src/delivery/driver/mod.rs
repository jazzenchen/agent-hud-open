//! What may be done with a session in its own agent: archive it, restore it,
//! take it over, let it go, and who has it open. Each agent has one driver,
//! in its own folder (`delivery/<agent>/session.rs`), and all of them answer
//! alike (`Came`); which agent has one is said once, in `SessionDrivers::of`.
//! An agent without a driver takes none of these, so its sessions are
//! archived in Agent HUD alone; its descriptor says why (`Cannot`).
//!
//! An agent goes by its id here, as the lists have it (a session's `source`):
//! more of them archive than take messages (`Provider`). Only those that take
//! messages are taken over.
//!
//! The rules are the same for every agent and stand here:
//! - a session Agent HUD itself runs is handed back before it is archived;
//! - one that another program has open is left to it: nobody's program is
//!   ended to archive a session, or for a click on "Take over". Only the
//!   person's own message ends one, between turns (`delivery::seize`);
//! - nothing is deleted for any of it.
//!
//! The host's `sessions` is the one entry above this: it looks the session
//! up, asks here, and keeps what no agent could do.
use super::*;
use agent_hud_core::SessionAction;
use std::path::Path;

mod answers;
pub(in crate::delivery) mod failures;
pub(in crate::delivery) mod record;
mod return_to;
pub use answers::{Along, Came, Cannot, Hold, Holder, SessionRef, Takeover, WayIn, Why};

/// Whether Agent HUD itself runs a session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::delivery) enum Ours {
    No,
    Idle,
    /// A turn of it runs, which letting it go would end.
    Busy,
}

/// What the person's own message does to a session that Agent HUD does not
/// run (`delivery::seize`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::delivery) enum Seize {
    /// Nothing: the message goes the usual way.
    No,
    /// It is taken now, the process that has it alone ended first.
    Now,
    /// The same, once the turn that runs there has ended.
    AfterTurn,
}

/// One agent's way to act on its sessions. What an agent does not take is
/// left as it is here.
pub(in crate::delivery) trait SessionDriver: Send + Sync {
    /// Who has `session` open now; None where nothing says. It looks at the
    /// processes and lock files, so it is asked when a person looks at the
    /// session, never on a pass.
    fn holder(&self, _session: &str) -> Option<Hold> {
        None
    }
    /// Whether Agent HUD itself runs `session` now.
    fn ours(&self, _session: &str) -> Ours {
        Ours::No
    }
    /// Whether the agent is asked only on a person's word, never for an
    /// agent's message: it is the person's own app that does it, or a server
    /// would be started for it.
    fn asks_for_a_person(&self) -> bool {
        false
    }
    /// Which way the agent is asked to archive, where it can be.
    fn way_in(&self) -> Option<WayIn> {
        None
    }
    /// Whether a session archived now goes along in the agent.
    fn along(&self) -> Along {
        Along::No(Cannot::NotYet)
    }
    /// The same for one session, which its client may have in use now.
    fn along_session(&self, _session: &SessionRef) -> Along {
        self.along()
    }
    /// Archives `sessions` in the agent: what came of each, in their order.
    fn archive(&self, sessions: &[SessionRef]) -> Vec<Came> {
        vec![Came::Unsupported; sessions.len()]
    }
    /// Restores `sessions` in the agent.
    fn restore(&self, sessions: &[SessionRef]) -> Vec<Came> {
        vec![Came::Unsupported; sessions.len()]
    }
    /// Whether a taken session runs in a job of its agent's own
    /// (`Takeover::runs_there`).
    fn runs_there(&self) -> bool {
        false
    }
    /// Takes `session`, which nobody has open: where it stands then.
    fn take(&self, _session: &SessionRef) -> Result<Hold> {
        Err(Failure::Unsupported(NOT_TAKEN_OVER.into()))
    }
    /// Whether the person's own message may take `session` over. A program
    /// counts only where it has the session alone in a process of its own.
    fn may_seize(&self, _session: &str) -> Seize {
        Seize::No
    }
    /// Ends the process that has `session`, where `may_seize` said `Now`,
    /// which is looked at again right before. Nothing to do while nothing
    /// has it.
    fn end_holder(&self, _session: &str) -> Result<()> {
        Ok(())
    }
    /// Lets `session` go, for the program the person goes on with it in.
    /// True when handed back, false when there was nothing to release.
    fn release(&self, _session: &str) -> Result<bool> {
        Ok(false)
    }
}

/// Every agent's driver, over the senders and the starts of this app.
pub struct SessionDrivers {
    config: StartConfig,
    claude_sessions: Arc<claude::managed::Pool>,
    /// Where the starts keep their receipts, and the drivers their notes.
    receipts: PathBuf,
    /// Each agent that has a driver here, by its id.
    drivers: Vec<(&'static str, Box<dyn SessionDriver>)>,
}

impl SessionDrivers {
    /// The one place that says which agent has a driver.
    pub fn new(clients: &LocalClients, starts: &SessionStarts) -> Self {
        use agent_hud_agents as agents;
        let (config, receipts, runner) = starts.parts();
        let _ = starts.claude_sessions.set(clients.claude_sessions.clone());
        let mut drivers: Vec<(&'static str, Box<dyn SessionDriver>)> = vec![
            (
                agents::claude::AGENT.id,
                Box::new(claude::SessionDriver::new(
                    config.clone(),
                    receipts.to_path_buf(),
                    Arc::clone(runner),
                    crate::claude_plugin::ClaudeChannel::new(clients.paths.claude_channel.clone()),
                    clients.claude_sessions.clone(),
                    clients.manager_folders.clone(),
                )),
            ),
            (
                agents::codex::AGENT.id,
                Box::new(codex::SessionDriver::new(
                    config.codex_data.clone(),
                    receipts.to_path_buf(),
                    Arc::clone(&clients.codex),
                    clients.timeout,
                )),
            ),
            (
                agents::antigravity::AGENT.id,
                Box::new(antigravity::SessionDriver::new(config.home.clone())),
            ),
            (
                agents::qwen::AGENT.id,
                Box::new(qwen::SessionDriver::new(config.clone(), starts.finds())),
            ),
        ];
        if let Some(channel) = clients.deepseek.clone() {
            let driver = deepseek::SessionDriver::new(channel);
            drivers.push((agents::deepseek::AGENT.id, Box::new(driver)));
        }
        if let Some(server) = clients.kap.clone() {
            let driver = kap::SessionDriver::new(server, config.clone(), starts.finds());
            drivers.push((agents::kimi::AGENT.id, Box::new(driver)));
        }
        Self {
            config: config.clone(),
            claude_sessions: clients.claude_sessions.clone(),
            receipts: receipts.to_path_buf(),
            drivers,
        }
    }

    /// The driver of `agent`'s sessions.
    fn of(&self, agent: &str) -> Option<&dyn SessionDriver> {
        let mut drivers = self.drivers.iter();
        let (_, driver) = drivers.find(|(id, _)| *id == agent)?;
        Some(driver.as_ref())
    }

    /// Whether the sessions of `client`, one of `agent`'s clients, are
    /// archived there too when Agent HUD archives them.
    pub fn along(&self, agent: &str, client: &str) -> Along {
        match archive_of(agent).map(|archive| archive.cannot_of(client)) {
            Some(None) => self.asked(agent, |driver| driver.along()),
            Some(Some(why)) => Along::No(why),
            None => Along::No(Cannot::NotYet),
        }
    }

    /// The same for one session, which its client may have in use now.
    pub fn along_session(&self, agent: &str, session: &SessionRef) -> Along {
        match cannot(agent, session) {
            None => self.asked(agent, |driver| driver.along_session(session)),
            Some(why) => Along::No(why),
        }
    }

    fn asked(&self, agent: &str, ask: impl FnOnce(&dyn SessionDriver) -> Along) -> Along {
        self.of(agent).map_or(Along::No(Cannot::NotYet), ask)
    }

    /// Which way `agent` is asked to archive a session, where `along` says
    /// that it is.
    pub fn way_in(&self, agent: &str, along: Along) -> Option<WayIn> {
        self.of(agent).filter(|_| along.told())?.way_in()
    }

    /// The program `session` waits for while it is `Along::WhenFree`, where
    /// it is known: none while a turn of Agent HUD's own runs in it.
    pub fn held_by(&self, agent: &str, session: &str) -> Option<Holder> {
        match self.of(agent)?.holder(session)? {
            Hold::Held { holder, .. } => Some(holder),
            _ => None,
        }
    }

    /// Whether `agent` is asked to archive or restore a session only on a
    /// person's word.
    pub fn asks_for_a_person(&self, agent: &str) -> bool {
        self.of(agent)
            .is_some_and(|driver| driver.asks_for_a_person())
    }

    /// Archives `sessions` of `agent` in it: what came of each, in their
    /// order. One Agent HUD runs is handed back first, whether its agent
    /// archives it or not; while a turn of it runs, that waits. It may take
    /// seconds.
    pub fn archive(&self, agent: &str, sessions: &[SessionRef]) -> Vec<Came> {
        let Some(driver) = self.of(agent) else {
            return vec![Came::Unsupported; sessions.len()];
        };
        let held =
            |session: &SessionRef| (!self.put_down(agent, &session.id)).then_some(Came::IN_USE);
        self.each(
            agent,
            sessions,
            |session| held(session),
            |free| driver.archive(free),
        )
    }

    /// Hands `session` back if Agent HUD runs it, so nothing of ours goes on
    /// running in an archived one. Whether it runs it no more: not while a
    /// turn is under way.
    pub fn put_down(&self, agent: &str, session: &str) -> bool {
        match self.of(agent).map_or(Ours::No, |d| d.ours(session)) {
            Ours::No => true,
            Ours::Busy => false,
            // Only the sessions of a client that takes messages are ours.
            Ours::Idle => Provider::parse(agent)
                .is_some_and(|provider| self.release(provider, session).is_ok()),
        }
    }

    /// Restores `sessions` of `agent` in it.
    pub fn restore(&self, agent: &str, sessions: &[SessionRef]) -> Vec<Came> {
        match self.of(agent) {
            Some(driver) => self.each(
                agent,
                sessions,
                |_| None,
                |archived| driver.restore(archived),
            ),
            None => vec![Came::Unsupported; sessions.len()],
        }
    }

    /// Asks the driver (`act`) of those of `sessions` that `before` does not
    /// answer and whose agent archives them, all at once: Codex is started
    /// once for all. Nothing is asked, and nothing is waited for, where the
    /// agent has no way in here: its route is off, or it lacks the plugin.
    fn each(
        &self,
        agent: &str,
        sessions: &[SessionRef],
        before: impl Fn(&SessionRef) -> Option<Came>,
        act: impl FnOnce(&[SessionRef]) -> Vec<Came>,
    ) -> Vec<Came> {
        let here = self.of(agent).is_some_and(|driver| driver.along().told());
        let mut came = sessions
            .iter()
            .map(|session| match before(session) {
                None if !here || cannot(agent, session).is_some() => Some(Came::Unsupported),
                came => came,
            })
            .collect::<Vec<_>>();
        let asked = sessions.iter().zip(&came);
        let asked = asked
            .filter(|(_, came)| came.is_none())
            .map(|(session, _)| session.clone())
            .collect::<Vec<_>>();
        let mut answers = match asked.is_empty() {
            true => Vec::new(),
            false => act(&asked),
        }
        .into_iter();
        for came in came.iter_mut().filter(|came| came.is_none()) {
            *came = answers.next();
        }
        came.into_iter()
            .map(|came| came.unwrap_or(Came::NO_ANSWER))
            .collect()
    }

    /// Where session `session` of `provider` stands for a takeover; none
    /// for a client whose sessions are not taken over. It looks at the
    /// processes and lock files, so it is asked when a page shows the
    /// session, not on every pass.
    pub fn takeover(&self, provider: Provider, session: &str) -> Option<Takeover> {
        let driver = self.of(provider.as_str())?;
        Some(Takeover {
            hold: driver.holder(session)?,
            takes: provider.sessions().is_some_and(|s| s.take.takes()),
            runs_there: driver.runs_there(),
        })
    }

    /// Takes `session` over, its program having let go. Refused while
    /// another program holds it. Why it failed is kept (`failures`).
    pub fn take(&self, provider: Provider, session: &SessionRef) -> (Came, Option<Takeover>) {
        let taken = self.take_free(provider, session);
        if let Err(why) = &taken {
            failures::keep(&self.receipts, "takeOver", provider, &session.id, why);
        }
        (Came::of(&taken), taken.ok())
    }

    /// Whether the person's message may take `session` over (`seize`).
    pub(in crate::delivery) fn may_seize(&self, provider: Provider, session: &str) -> Seize {
        match provider.sessions().is_some_and(|s| s.take.takes()) {
            true => self
                .of(provider.as_str())
                .map_or(Seize::No, |driver| driver.may_seize(session)),
            false => Seize::No,
        }
    }

    /// Takes `session` over for the person's message, the process that has
    /// it ended first. Why it failed is kept (`failures`).
    pub(in crate::delivery) fn seize(&self, provider: Provider, session: &str) -> Result<()> {
        // Capture the actual owner before it releases its lock.
        let mut target = SessionRef::new(session);
        target.client = self
            .held_by(provider.as_str(), session)
            .and_then(|holder| holder.client(provider))
            .map(str::to_owned);
        let taken = self
            .of(provider.as_str())
            .map_or(Ok(()), |driver| driver.end_holder(session))
            .and_then(|()| self.take_free(provider, &target));
        if let Err(why) = &taken {
            failures::keep(&self.receipts, "takeOver", provider, session, why);
        }
        taken.map(drop)
    }

    fn take_free(&self, provider: Provider, session: &SessionRef) -> Result<Takeover> {
        let unsupported = || Failure::Unsupported(NOT_TAKEN_OVER.into());
        let now = self
            .takeover(provider, &session.id)
            .ok_or_else(unsupported)?;
        // Taken already: nothing to start.
        if now.hold.taken() {
            return Ok(now);
        }
        if let Hold::Held { holder, .. } = now.hold {
            return Err(Failure::Rejected(format!("{HELD}: {holder:?}")));
        }
        if !now.takes {
            return Err(unsupported());
        }
        let driver = self.of(provider.as_str()).ok_or_else(unsupported)?;
        let hold = driver.take(session)?;
        if hold.taken() {
            events::session_action(SessionAction::TakenOver, provider, &session.id);
        }
        Ok(Takeover { hold, ..now })
    }

    /// Lets session `session` go, so the person goes on in the program they
    /// choose: Agent HUD lets go of a Codex thread, and a Claude Code
    /// background job is stopped, whoever started it. Nothing to do for a
    /// session neither has. Why it failed is kept (`failures`).
    pub fn release(&self, provider: Provider, session: &str) -> Result<()> {
        let back = self
            .of(provider.as_str())
            .map_or(Ok(false), |driver| driver.release(session));
        match &back {
            Ok(true) => events::session_action(SessionAction::Returned, provider, session),
            Ok(false) => {}
            Err(why) => failures::keep(&self.receipts, "handBack", provider, session, why),
        }
        back.map(drop)
    }

    /// `release`, answered as every action is, with where the session stands
    /// then.
    pub fn let_go(&self, provider: Provider, session: &str) -> (Came, Option<Takeover>) {
        self.hand_back(provider, &SessionRef::new(session))
    }

    pub fn hand_back(&self, provider: Provider, target: &SessionRef) -> (Came, Option<Takeover>) {
        let back = self.return_to_origin(provider, target);
        if let Err(why) = &back {
            failures::keep(&self.receipts, "handBack", provider, &target.id, why);
        }
        (Came::of(&back), self.takeover(provider, &target.id))
    }

    /// Whether Agent HUD took session `session` over and still runs its
    /// messages itself. The processes are looked at only for one with a note
    /// of it.
    pub fn taken_over(&self, provider: Provider, session: &str) -> bool {
        if provider == Provider::Claude {
            return self.claude_sessions.owns(session);
        }
        record::read(&self.receipts, provider, session).is_some()
            && matches!(
                self.takeover(provider, session),
                Some(Takeover {
                    hold: Hold::Ours,
                    ..
                })
            )
    }

    /// Every session with an active takeover note, for idle auto-release.
    pub(in crate::delivery) fn taken_notes(&self) -> Vec<(Provider, String, record::Note)> {
        record::list(&self.receipts)
    }
}

/// Whether `agent` archives its sessions, by what it says of them.
fn archive_of(agent: &str) -> Option<agent_hud_agents::sessions::Action> {
    let sessions = agent_hud_agents::by_id(agent)?.sessions?;
    Some(sessions.archive)
}

/// Why `agent` does not archive `session`, by what it says of its sessions;
/// None where it does.
fn cannot(agent: &str, session: &SessionRef) -> Option<Cannot> {
    let Some(archive) = archive_of(agent) else {
        return Some(Cannot::NotYet);
    };
    let client = session.client.as_deref().unwrap_or(agent);
    archive.cannot(session.listed_as.is_some(), client)
}

/// Why a takeover was refused: another program has the session open. The
/// holder follows after a colon.
pub const HELD: &str = "heldElsewhere";
/// Why a takeover was refused: Agent HUD takes no session of this client.
pub const NOT_TAKEN_OVER: &str = "Agent HUD does not take this client's sessions over";

#[cfg(test)]
mod archive_tests;
// They end processes, which only Unix does here.
#[cfg(all(test, unix))]
mod seize_tests;
#[cfg(test)]
mod take_tests;
