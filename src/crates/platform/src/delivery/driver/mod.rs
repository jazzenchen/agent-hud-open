//! What may be done with a session in its own agent: archive it, restore it,
//! take it over, let it go, and who has it open. Each agent has one driver,
//! in its own folder (`delivery/<agent>/session.rs`), and all of them answer
//! alike (`Came`); which agent has one is said once, in `SessionDrivers::of`.
//! An agent without a driver takes none of these, so its sessions are
//! archived in Agent HUD alone.
//!
//! The rules are the same for every agent and stand here:
//! - a session Agent HUD itself runs is handed back before it is archived;
//! - one that another program has open is left to it: nobody's program is
//!   ended to archive or to take a session;
//! - nothing is deleted for any of it.
//!
//! The host's `sessions` is the one entry above this: it looks the session
//! up, asks here, and keeps what no agent could do.
use super::*;
use std::path::Path;

mod answers;
pub(in crate::delivery) mod failures;
pub(in crate::delivery) mod record;
pub use answers::{Along, Came, Hold, Holder, SessionRef, Takeover, Why};

/// Whether Agent HUD itself runs a session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::delivery) enum Ours {
    No,
    Idle,
    /// A turn of it runs, which letting it go would end.
    Busy,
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
    /// agent's message: it is the person's own app that does it.
    fn asks_for_a_person(&self) -> bool {
        false
    }
    /// Whether a session archived now goes along in the agent.
    fn along(&self) -> Along {
        Along::No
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
    /// Lets `session` go, for the program the person goes on with it in.
    /// Nothing to do for one Agent HUD does not run.
    fn release(&self, _session: &str) -> Result<()> {
        Ok(())
    }
}

/// Every agent's driver, over the senders and the starts of this app.
pub struct SessionDrivers {
    /// Where the starts keep their receipts, and the drivers their notes.
    receipts: PathBuf,
    claude: claude::SessionDriver,
    codex: codex::SessionDriver,
    antigravity: antigravity::SessionDriver,
    deepseek: Option<deepseek::SessionDriver>,
    kimi: Option<kap::SessionDriver>,
}

impl SessionDrivers {
    pub fn new(clients: &LocalClients, starts: &SessionStarts) -> Self {
        let (config, receipts, runner) = starts.parts();
        Self {
            receipts: receipts.to_path_buf(),
            claude: claude::SessionDriver::new(
                config.clone(),
                receipts.to_path_buf(),
                Arc::clone(runner),
                crate::claude_plugin::ClaudeChannel::new(clients.paths.claude_channel.clone()),
            ),
            codex: codex::SessionDriver::new(
                config.codex_data.clone(),
                receipts.to_path_buf(),
                Arc::clone(&clients.codex),
                clients.timeout,
            ),
            antigravity: antigravity::SessionDriver::new(config.home.clone()),
            deepseek: clients.deepseek.clone().map(deepseek::SessionDriver::new),
            kimi: clients.kap.clone().map(kap::SessionDriver::new),
        }
    }

    /// The driver of `provider`'s sessions: the one place that names them.
    fn of(&self, provider: Provider) -> Option<&dyn SessionDriver> {
        match provider {
            Provider::Claude => Some(&self.claude),
            Provider::Codex => Some(&self.codex),
            Provider::Antigravity => Some(&self.antigravity),
            Provider::DeepSeek => Some(self.deepseek.as_ref()?),
            Provider::Kimi => Some(self.kimi.as_ref()?),
            _ => None,
        }
    }

    /// Whether the sessions of `client`, one of `provider`'s clients, are
    /// archived there too when Agent HUD archives them.
    pub fn along(&self, provider: Provider, client: &str) -> Along {
        let takes = provider.sessions().map(|sessions| sessions.archive);
        match self.of(provider) {
            Some(driver) if takes.is_some_and(|archive| archive.takes_of(client)) => driver.along(),
            _ => Along::No,
        }
    }

    /// The same for one session, which its client may have in use now.
    pub fn along_session(&self, provider: Provider, session: &SessionRef) -> Along {
        match self.archives(provider, session) {
            true => self
                .of(provider)
                .map_or(Along::No, |driver| driver.along_session(session)),
            false => Along::No,
        }
    }

    /// The program `session` waits for while it is `Along::WhenFree`, where
    /// it is known: none while a turn of Agent HUD's own runs in it.
    pub fn held_by(&self, provider: Provider, session: &str) -> Option<Holder> {
        match self.of(provider)?.holder(session)? {
            Hold::Held { holder, .. } => Some(holder),
            _ => None,
        }
    }

    /// Whether `provider` is asked to archive or restore a session only on a
    /// person's word.
    pub fn asks_for_a_person(&self, provider: Provider) -> bool {
        self.of(provider)
            .is_some_and(|driver| driver.asks_for_a_person())
    }

    /// Whether `provider` archives `session`, by what it says of its own
    /// sessions.
    fn archives(&self, provider: Provider, session: &SessionRef) -> bool {
        provider
            .sessions()
            .is_some_and(|sessions| sessions.archive.takes_one(session.listed_as.is_some()))
    }

    /// Archives `sessions` of `provider` in it: what came of each, in their
    /// order. One Agent HUD runs is handed back first, whether its agent
    /// archives it or not; while a turn of it runs, that waits. It may take
    /// seconds.
    pub fn archive(&self, provider: Provider, sessions: &[SessionRef]) -> Vec<Came> {
        let Some(driver) = self.of(provider) else {
            return vec![Came::Unsupported; sessions.len()];
        };
        let held =
            |session: &SessionRef| (!self.put_down(provider, &session.id)).then_some(Came::IN_USE);
        self.each(
            provider,
            sessions,
            |session| held(session),
            |free| driver.archive(free),
        )
    }

    /// Hands `session` back if Agent HUD runs it, so nothing of ours goes on
    /// running in an archived one. Whether it runs it no more: not while a
    /// turn is under way.
    pub fn put_down(&self, provider: Provider, session: &str) -> bool {
        match self.of(provider).map_or(Ours::No, |d| d.ours(session)) {
            Ours::No => true,
            Ours::Busy => false,
            Ours::Idle => self.release(provider, session).is_ok(),
        }
    }

    /// Restores `sessions` of `provider` in it.
    pub fn restore(&self, provider: Provider, sessions: &[SessionRef]) -> Vec<Came> {
        match self.of(provider) {
            Some(driver) => self.each(
                provider,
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
        provider: Provider,
        sessions: &[SessionRef],
        before: impl Fn(&SessionRef) -> Option<Came>,
        act: impl FnOnce(&[SessionRef]) -> Vec<Came>,
    ) -> Vec<Came> {
        let here = self
            .of(provider)
            .is_some_and(|driver| driver.along().told());
        let mut came = sessions
            .iter()
            .map(|session| match before(session) {
                None if !here || !self.archives(provider, session) => Some(Came::Unsupported),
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
        let driver = self.of(provider)?;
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
        let driver = self.of(provider).ok_or_else(unsupported)?;
        Ok(Takeover {
            hold: driver.take(session)?,
            ..now
        })
    }

    /// Lets session `session` go, so the person goes on in the program they
    /// choose: Agent HUD lets go of a Codex thread, and a Claude Code
    /// background job is stopped, whoever started it. Nothing to do for a
    /// session neither has. Why it failed is kept (`failures`).
    pub fn release(&self, provider: Provider, session: &str) -> Result<()> {
        let back = self
            .of(provider)
            .map_or(Ok(()), |driver| driver.release(session));
        if let Err(why) = &back {
            failures::keep(&self.receipts, "handBack", provider, session, why);
        }
        back
    }

    /// `release`, answered as every action is, with where the session stands
    /// then.
    pub fn let_go(&self, provider: Provider, session: &str) -> (Came, Option<Takeover>) {
        let back = self.release(provider, session);
        (Came::of(&back), self.takeover(provider, session))
    }

    /// Whether Agent HUD took session `session` over and still runs its
    /// messages itself. The processes are looked at only for one with a note
    /// of it.
    pub fn taken_over(&self, provider: Provider, session: &str) -> bool {
        record::read(&self.receipts, provider, session).is_some()
            && matches!(
                self.takeover(provider, session),
                Some(Takeover {
                    hold: Hold::Ours,
                    ..
                })
            )
    }
}

/// Why a takeover was refused: another program has the session open. The
/// holder follows after a colon.
pub const HELD: &str = "heldElsewhere";
/// Why a takeover was refused: Agent HUD takes no session of this client.
pub const NOT_TAKEN_OVER: &str = "Agent HUD does not take this client's sessions over";

#[cfg(test)]
mod archive_tests;
#[cfg(test)]
mod take_tests;
