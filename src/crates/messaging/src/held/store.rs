//! The messages that wait for the person, one private file each, so one
//! that cannot be read leaves the others, and deleting the file is all it
//! takes for its words to be gone.
use super::super::*;
use agent_hud_platform::delivery::undelivered;
use serde::Serialize;

/// The most that are kept: past it, a message is refused as before.
const MOST: usize = 100;

/// The rules a row's stage is decided by. From 1, Agent HUD calls a send to
/// Antigravity refused only when Antigravity itself refused it (Open
/// de6cf644). Before, it also called a timeout or a lost connection on
/// macOS and Linux a refusal, after the message may have gone in, so such a
/// refusal proves nothing about a row an older Agent HUD kept.
pub(crate) const RULES: u32 = 1;

/// What may have a message's words.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Stage {
    /// Its recipient's channel, which hands it over when it can.
    Queued,
    /// Taken from the channel, and not said to have gone in yet.
    Taken,
    /// Dispatching to a fresh session. A restart must not replay the start.
    Starting,
    /// Nothing: only this one is ever sent.
    Parked,
    /// A client, perhaps: the person's send is being made. Its request id
    /// was kept first, so one cut short is settled by its receipt.
    Sending,
    /// Nobody can tell: it is never sent again.
    #[serde(alias = "withdrawing")]
    Unsure,
    /// Its session: the person's withdrawal came too late. It stays to say
    /// so, or it would look withdrawn.
    TooLate,
}
impl Stage {
    /// Nothing more happens to it until the person does something.
    pub fn rests(self) -> bool {
        matches!(
            self,
            Self::Starting | Self::Parked | Self::Unsure | Self::TooLate
        )
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Held {
    /// The journal's record, which the journal itself forgets in a week.
    pub message: Message,
    /// When its sender sent it. `message` says when it was last sent: the
    /// person's own send does not make its words any newer.
    pub sent_at_ms: i64,
    /// The sender's own words, as the person reads them.
    pub text: String,
    /// How it is queued, with the last request id used.
    pub request: SendRequest,
    /// How many request ids were used for it.
    pub tries: u32,
    pub stage: Stage,
    /// When that stage began.
    pub at_ms: i64,
    /// Why it waits, in the words its sender was told: for logs and agents,
    /// never for the screen.
    pub reason: Option<String>,
    /// Why it waits, as a code the person's screen puts in their words
    /// (`shown`); none on a row an older Agent HUD kept.
    #[serde(default)]
    pub code: Option<String>,
    /// Whether the person sees it: one its session is about to take is only
    /// followed.
    pub shown: bool,
    /// Since when its session takes nothing, while only followed.
    pub stuck_ms: Option<i64>,
    /// The rules its stage was decided by (`RULES`); 0 for a row an older
    /// Agent HUD kept.
    #[serde(default)]
    pub rules: u32,
}

/// Why a held message waits, as the bubble says it: a delivery code
/// (`undelivered`, `reason`) or one of these, which only the bubble has.
pub mod shown {
    pub const WAITING: &str = "waiting";
    /// It was meant for a turn in progress, and none was running.
    pub const NO_TURN: &str = "noTurn";
    /// It is in its session's queue, which takes nothing now.
    pub const QUEUED: &str = "queued";
    /// The session had already taken it when the person cancelled it.
    pub const TAKEN: &str = "taken";
    /// Nothing has it, and nothing says more why.
    pub const NOT_SENT: &str = "notSent";
    /// The engine the person chose alone for the agent cannot take it.
    pub const NOT_CHOSEN: &str = "notChosen";
    /// Its session was archived since, so it can't be sent there.
    pub const ARCHIVED: &str = "archived";
}

impl Held {
    /// Why it waits, as a code for the person's screen.
    pub fn shown_code(&self) -> String {
        use agent_hud_platform::delivery::undelivered;
        // Earlier ACP receipts predate the shared no-turn reason.
        if self.stage == Stage::Parked && self.code.as_deref() == Some(shown::WAITING) {
            return shown::WAITING.into();
        }
        if self.stage == Stage::Parked
            && self.reason.as_deref().is_some_and(|r| {
                r.contains("No turn Agent HUD sent runs in this ") && r.contains(" session.")
            })
        {
            return shown::NO_TURN.to_owned();
        }
        self.code
            .clone()
            .or_else(|| match self.stage {
                Stage::Parked => self.message.code.clone(),
                _ => None,
            })
            .unwrap_or_else(|| {
                match self.stage {
                    Stage::Unsure => undelivered::MAY_HAVE_RUN,
                    Stage::TooLate => shown::TAKEN,
                    Stage::Parked => shown::NOT_SENT,
                    _ => shown::QUEUED,
                }
                .to_owned()
            })
    }
    /// A request id no try used: a client answers one it has seen as it did
    /// before, whatever comes with it.
    pub fn next_request(&self) -> String {
        match self.tries {
            0 => self.message.id.clone(),
            tries => format!("{}-{}", self.message.id, tries + 1),
        }
    }
}

pub(crate) struct HeldStore {
    folder: PathBuf,
    /// Oldest first.
    rows: Vec<Held>,
    revision: u64,
}

impl HeldStore {
    pub fn load(folder: PathBuf) -> Self {
        let files = std::fs::read_dir(&folder).into_iter().flatten().flatten();
        let mut rows = files
            .map(|file| file.path())
            .filter(|path| path.extension().is_some_and(|kind| kind == "json"))
            .filter_map(|path| serde_json::from_slice::<Held>(&std::fs::read(path).ok()?).ok())
            .collect::<Vec<_>>();
        for row in &mut rows {
            if row.stage == Stage::Starting {
                row.stage = Stage::Unsure;
            }
            if row.stage == Stage::Unsure {
                row.code = Some(undelivered::MAY_HAVE_RUN.into());
            }
        }
        rows.sort_by_key(|row| row.sent_at_ms);
        Self {
            folder,
            rows,
            revision: 0,
        }
    }

    pub fn rows(&self) -> &[Held] {
        &self.rows
    }

    pub fn get(&self, id: &str) -> Option<&Held> {
        self.rows.iter().find(|row| row.message.id == id)
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Adds a message; false when there is no room or it cannot be saved.
    pub fn add(&mut self, row: Held) -> bool {
        self.rows.len() < MOST && self.put(row).is_ok()
    }

    /// Saves `row` in place of the one with its id: what is here changes
    /// only once the file has.
    pub fn put(&mut self, row: Held) -> Result<()> {
        delivery::atomic_json(&self.path(&row.message.id), &row).map_err(|e| e.to_string())?;
        match self
            .rows
            .iter_mut()
            .find(|kept| kept.message.id == row.message.id)
        {
            Some(kept) => *kept = row,
            None => self.rows.push(row),
        }
        self.revision += 1;
        Ok(())
    }

    /// Lets a message go, and its words with it.
    pub fn remove(&mut self, id: &str) {
        let _ = std::fs::remove_file(self.path(id));
        self.rows.retain(|row| row.message.id != id);
        self.revision += 1;
    }

    fn path(&self, id: &str) -> PathBuf {
        self.folder.join(format!("{id}.json"))
    }
}

#[cfg(test)]
mod tests {
    use agent_hud_platform::delivery::undelivered;

    /// The HUD words every code the bubble may be sent; one it has no case
    /// for would read only as "It wasn't delivered."
    #[test]
    fn every_code_the_bubble_is_sent_is_worded_by_the_hud() {
        let hud = include_str!("../../../../packages/hud/src/held/held-reason.ts");
        let codes = [
            super::shown::WAITING,
            super::shown::NO_TURN,
            super::shown::NOT_CHOSEN,
            super::shown::QUEUED,
            super::shown::TAKEN,
            undelivered::NOT_TAKEN,
            undelivered::MESSAGES_OFF,
            undelivered::CLIENT_CLOSED,
            undelivered::NOT_STARTED_HERE,
            undelivered::LANGUAGE_SERVER_OFF,
            undelivered::REFUSED,
            undelivered::TIMED_OUT,
            undelivered::MAY_HAVE_RUN,
            undelivered::CANCELLED,
            undelivered::APP_PROBLEM,
            crate::reason::CLOSED,
            crate::reason::UNREACHABLE,
            crate::reason::PASS_LIMIT,
            crate::reason::HOOK_FAILED,
        ];
        for code in codes {
            assert!(
                hud.contains(&format!("case \"{code}\":")),
                "{code} is not worded in held-reason.ts"
            );
        }
        assert!(hud.contains(&format!("\"{}\"", super::shown::NOT_SENT)));
    }
}
