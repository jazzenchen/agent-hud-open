//! Who has a session open now, and going on with one nobody has, from Agent
//! HUD. Agent HUD never ends another program's process: while one holds the
//! session, the person is told where to close it (`Holder`), and only then
//! may it be taken. Who runs a taken one differs: a Claude Code session goes
//! on in a background job of Claude Code's own, so it is Claude Code's as
//! before; a Codex thread's messages run in Agent HUD's own Codex, so it is
//! Agent HUD's (`Hold::Ours`) until it is handed back or opened elsewhere.
//!
//! How each client lets go, as tried on 2026-12-12:
//! - Claude Code: a terminal's process ends; the desktop app pauses an idle
//!   session after five minutes. A live process is in Claude Code's own
//!   registry (`sessions/<pid>.json`).
//! - Codex: the program that has the thread holds its writer lock; the
//!   desktop app keeps a thread three hours after it was last looked at.
//! - Antigravity: the app holds the conversation's presence lock while it
//!   has it open, and its agy reads none of that lock, so a conversation is
//!   taken only while the app is closed (`antigravity`).
use super::*;

mod antigravity;
mod claude;
mod codex;
mod failures;
mod record;
pub(in crate::delivery) use record::noted;

/// The program that has a session open, so the person knows where to close
/// it before Agent HUD may take it.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Holder {
    /// Claude Code in a terminal: the person exits it there.
    ClaudeTerminal,
    /// The Claude desktop app, which lets go of an idle session by itself.
    ClaudeDesktop,
    /// A background job of Claude Code's, whoever started it. It takes
    /// messages, and is stopped (`SessionStarts::hand_back`) for another
    /// program to open the session.
    ClaudeBackground,
    /// The Codex desktop app (ChatGPT).
    CodexApp,
    /// Codex's command line.
    CodexCli,
    /// The Antigravity app.
    AntigravityApp,
}

/// Where a session stands for a takeover.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", tag = "state")]
pub enum Hold {
    /// Nothing has it open: Agent HUD may take it now.
    Free,
    /// `holder` has it open; `name` is that program's, where known, and
    /// `job` the Claude Code background job `claude attach` opens.
    #[serde(rename_all = "camelCase")]
    Held {
        holder: Holder,
        #[serde(skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        job: Option<String>,
    },
    /// Agent HUD took it over and runs its messages itself.
    Ours,
}

impl Hold {
    fn held(holder: Holder, name: Option<String>) -> Self {
        Self::Held {
            holder,
            name,
            job: None,
        }
    }
}

/// A session's takeover as a page shows it: where it stands, and whether
/// Agent HUD takes this client's sessions over at all.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Takeover {
    #[serde(flatten)]
    pub hold: Hold,
    /// Whether the button works for this client: Antigravity's waits for
    /// the person's word on what its agy does to the app's folder.
    pub takes: bool,
}

impl Takeover {
    /// Whether Agent HUD may take the session now.
    pub fn may_take(&self) -> bool {
        self.takes && self.hold == Hold::Free
    }
}

impl SessionStarts {
    /// Where session `session` of `provider` stands for a takeover; none
    /// for a client whose sessions are not taken over. It looks at the
    /// processes and lock files, so it is asked when a page shows the
    /// session, not on every pass.
    pub fn takeover(&self, provider: Provider, session: &str) -> Option<Takeover> {
        let hold = match provider {
            Provider::Claude => claude::hold(self, session)?,
            Provider::Codex => codex::hold(self, session)?,
            Provider::Antigravity => antigravity::hold(self, session)?,
            _ => return None,
        };
        Some(Takeover {
            hold,
            takes: provider.sessions().is_some_and(|s| s.take.takes()),
        })
    }

    /// Takes session `session` over, its program having let go; `folder` is
    /// the session's own, where Claude Code's job starts while it is still
    /// there (`claude::job_folder`). Refused while another program holds it.
    /// Why it failed is kept (`failures`).
    pub fn take_over(&self, provider: Provider, session: &str, folder: &Path) -> Result<Takeover> {
        let taken = self.take(provider, session, folder);
        if let Err(why) = &taken {
            failures::keep(&self.receipts, "takeOver", provider, session, why);
        }
        taken
    }
    fn take(&self, provider: Provider, session: &str, folder: &Path) -> Result<Takeover> {
        let now = self
            .takeover(provider, session)
            .ok_or_else(|| Failure::Unsupported(NOT_TAKEN_OVER.into()))?;
        match now.hold {
            // Taken already: nothing to start.
            Hold::Ours
            | Hold::Held {
                holder: Holder::ClaudeBackground,
                ..
            } => return Ok(now),
            Hold::Held { holder, .. } => {
                return Err(Failure::Rejected(format!("{HELD}: {holder:?}")));
            }
            Hold::Free if !now.takes => {
                return Err(Failure::Unsupported(NOT_TAKEN_OVER.into()));
            }
            Hold::Free => {}
        }
        let hold = match provider {
            Provider::Claude => claude::take(self, session, folder)?,
            Provider::Codex => codex::take(self, session)?,
            _ => return Err(Failure::Unsupported(NOT_TAKEN_OVER.into())),
        };
        Ok(Takeover {
            hold,
            takes: now.takes,
        })
    }

    /// Hands session `session` back, so the person goes on in the program
    /// they choose: Agent HUD lets go of a Codex thread, and a Claude Code
    /// background job is stopped, whoever started it. Nothing to do for a
    /// session neither has. Why it failed is kept (`failures`).
    pub fn hand_back(&self, provider: Provider, session: &str) -> Result<()> {
        let back = match provider {
            Provider::Claude => claude::hand_back(self, session),
            Provider::Codex => codex::hand_back(self, session),
            _ => Ok(()),
        };
        if let Err(why) = &back {
            failures::keep(&self.receipts, "handBack", provider, session, why);
        }
        back
    }

    /// Whether Agent HUD took session `session` over and still runs its
    /// messages itself.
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
mod tests;
