//! The messages that wait for the person, one private file each, so one
//! that cannot be read leaves the others, and deleting the file is all it
//! takes for its words to be gone.
use super::super::*;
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
    /// The channel, until the person's withdrawal is known to stand.
    Withdrawing,
    /// Nothing: only this one is ever sent.
    Parked,
    /// A client, perhaps: the person's send is being made. Its request id
    /// was kept first, so one cut short is settled by its receipt.
    Sending,
    /// Nobody can tell: it is never sent again.
    Unsure,
    /// Its session: the person's withdrawal came too late. It stays to say
    /// so, or it would look withdrawn.
    TooLate,
}
impl Stage {
    /// Nothing more happens to it until the person does something.
    pub fn rests(self) -> bool {
        matches!(self, Self::Parked | Self::Unsure | Self::TooLate)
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
    /// Why it waits, as the person reads it.
    pub reason: Option<String>,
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

impl Held {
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
