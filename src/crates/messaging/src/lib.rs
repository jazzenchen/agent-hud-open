//! Agent messages share discovery, receipts and a per-session journal.
//! Replies address the original message and follow its sender’s route.
//! Delivery goes through `agent_hud_platform::delivery`, the
//! same way as a message typed into a session from the HUD. A call runs on
//! the caller's thread and may outlast the relay's wait for it (Open #118):
//! the relay names each sending call (`call`), asks what became of one whose
//! answer never came (`call_result`), and a call it gave up on before it
//! began sends nothing.
//!
//! The week-long journal stores metadata and fingerprints. Explicit replies
//! remain readable by their original senders for one hour in memory.
mod consume;
mod deliver;
mod discovery;
mod exchanges;
mod extra_cache;
mod extras;
mod flights;
mod follow_up;
mod held;
mod journal;
mod journal_file;
mod listing;
mod listing_codex;
mod maintain;
mod models;
mod outcome;
mod pass;
mod pick_up;
mod preferences;
mod reach;
mod replaces;
mod send;
mod send_checks;
mod sender_commit;
mod sent;
mod snapshot;
pub use snapshot::find_in;
mod start;
mod starters;
mod steer_itself;
#[cfg(test)]
mod tests;
mod tools;
mod transcript;
mod under_way;
mod user;
mod wake;
mod words;

pub use deliver::{not_restored, Delivered, Pending, Step};
pub use exchanges::{reason, Exchange, Exchanges};
pub use held::{HeldStep, HELD};
pub use journal::Party;
pub use pick_up::{replies_settled, replies_wait, MOST_WAIT_S};
pub use preferences::{Preferences, Replies, Steering, DEFAULT_LIMIT};
pub use sender_commit::with_sender_commit;
pub use transcript::{StoredTurn, Turns};
pub use user::UserTarget;
pub use wake::hand_over;
pub use words::not_taken;

use agent_hud_core::l10n::Language;
use agent_hud_platform::delivery::{
    self, Asked, By, DeliveryState, LocalClients, Operation, PromptForm, Provider, SendRequest,
    SessionDrivers, SessionStarts, SessionTarget, StartReceipt, StartRequest, Starts, Use,
    CLAUDE_MESSAGES_OFF, DEEPSEEK_MESSAGES_OFF,
};
use agent_hud_platform::local_tools::sends_message;
use agent_hud_platform::repo::Commit;
use deliver::Prepared;
use extra_cache::ExtraCache;
pub use extra_cache::{QUERY_BUSY, QUERY_WAIT_MS};
use extras::*;
use flights::{flight, person_flight};
pub use flights::{Flight, PERSON};
use held::{Draft, HeldStore, ToldStore};
use journal::{Journal, Kind, Message};
use outcome::*;
use serde::Deserialize;
use serde_json::{json, Value};
use snapshot::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub type Result<T> = std::result::Result<T, String>;

/// How long after the message's own turn ended its answer is looked for, to
/// throw its plane back: about twelve looks of the 5-second maintenance.
const ANSWER_WAIT_MS: i64 = 60_000;

/// What a sending call is told when the relay stopped waiting for it before
/// it began.
const GAVE_UP: &str = "The caller stopped waiting for this call; nothing was sent";
/// How many given-up calls are remembered: far more than can wait at once.
const GIVEN_UP_KEPT: usize = 256;

/// The tag a phone's words start with. The owner's own instructions take it
/// as the owner speaking, so no agent may start with it.
pub const PHONE_TAG: &str = "[Agent HUD · iPhone]";

/// The facts a call reads from the host: the app's current snapshot (its
/// sessions, language and settings), a product's store of conversation turns
/// where there is one, and the app's queries (`session_detail` pages a
/// session's transcript, read where no store holds the session).
pub struct Host<'a> {
    pub snapshot: &'a Value,
    pub query: &'a dyn Fn(&str, Value) -> Result<Value>,
    pub conversations: Option<&'a dyn Turns>,
}

/// Where the clients keep what this module reads about them.
#[derive(Clone, Debug)]
pub struct Places {
    pub codex_data: PathBuf,
    /// Where Codex's desktop app is looked for.
    pub applications: Vec<PathBuf>,
    /// Whether a Codex is known to queue a message through: the person's
    /// own, or the copy the desktop app carries.
    pub codex_command: bool,
}

/// The session that called, as its client named it (the relay's `caller`).
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Caller {
    pub client: String,
    pub session_id: String,
    #[serde(default)]
    pub turn_id: Option<String>,
}
fn gemini_pickup(client: &str, id: &str) -> bool {
    client == "gemini" && id.starts_with("gemini:mcp:")
}

impl Caller {
    /// Where a message it sends was typed: another agent, through these
    /// tools (`mcp:codex`).
    pub fn surface(&self) -> agent_hud_core::naming::surfaces::Surface {
        agent_hud_core::naming::surfaces::Surface::new(
            agent_hud_core::naming::surfaces::Category::Mcp,
            &self.client,
        )
    }
}

/// Hands a start whose Claude job will move into the desktop app to the
/// owner that follows such moves.
pub type Follow = Arc<dyn Fn(StartReceipt) + Send + Sync>;
/// Asks every HUD for a flight between two agents' marks (the paper plane).
pub type Fly = Arc<dyn Fn(Flight) + Send + Sync>;

pub struct Messaging {
    /// The user's choices, as the snapshot of the call or look being
    /// answered says.
    preferences: Preferences,
    journal: Journal,
    places: Places,
    /// The one owner of sends into sessions, shared with everything else on
    /// this computer that sends into them.
    clients: Arc<LocalClients>,
    starts: Arc<SessionStarts>,
    /// Who has a session open, and what its own agent does with it.
    drivers: Arc<SessionDrivers>,
    follow: Follow,
    fly: Fly,
    /// The relay's name for the sending call being answered, kept with the
    /// message it sends.
    calling: Option<String>,
    /// Calls the relay asked about before they began: it stopped waiting and
    /// told its agent nothing was sent, so they send nothing. Newest last.
    given_up: std::collections::VecDeque<String>,
    /// Cached `session_detail` lookups for live sessions outside the snapshot.
    extra_cache: ExtraCache,
    /// Deliveries under way with the lock let go: the relay's call, and the
    /// session the words go into (none for a new one).
    flying: Vec<(Option<String>, Option<(String, String)>)>,
    /// The tries to open an idle session over ACP (`wake`).
    wakes: wake::Wakes,
    /// The messages that wait for the person, and what they decided that
    /// senders are still to be told.
    held: HeldStore,
    told: ToldStore,
    /// Replies kept for senders that take no messages (`pick_up`).
    kept: pick_up::Kept,
    /// Optional bidirectional custom agent bridge registry for `custom-*` discovery.
    custom_bridge: Option<Arc<agent_hud_platform::hooks::custom_bridge::BridgeHub>>,
}

impl Messaging {
    pub fn starts(&self) -> Arc<SessionStarts> {
        self.starts.clone()
    }
    pub fn new(
        directory: &Path,
        places: Places,
        clients: Arc<LocalClients>,
        starts: SessionStarts,
        follow: Follow,
        fly: Fly,
    ) -> Self {
        let drivers = Arc::new(SessionDrivers::new(&clients, &starts));
        clients.take_over_with(&drivers);
        Self {
            preferences: Preferences::default(),
            journal: Journal::load(directory.join("messaging/messages.json")),
            places,
            drivers,
            clients,
            starts: Arc::new(starts),
            follow,
            fly,
            calling: None,
            given_up: Default::default(),
            extra_cache: ExtraCache::default(),
            flying: Vec::new(),
            wakes: Default::default(),
            held: HeldStore::load(directory.join("messaging/held")),
            told: ToldStore::load(directory.join("messaging/told.json")),
            kept: Default::default(),
            custom_bridge: None,
        }
    }

    pub fn with_custom_bridge(
        mut self,
        bridge: Arc<agent_hud_platform::hooks::custom_bridge::BridgeHub>,
    ) -> Self {
        self.custom_bridge = Some(bridge);
        self
    }

    pub(crate) fn custom_bridge_sendable(&self, client: &str) -> bool {
        client.starts_with("custom-")
            && self
                .custom_bridge
                .as_ref()
                .and_then(|hub| hub.agent_info(client))
                .is_some_and(|info| info.capabilities.send)
    }

    /// What acts on a session in its own agent, for the host's one entry to
    /// that (`sessions`).
    pub fn drivers(&self) -> Arc<SessionDrivers> {
        Arc::clone(&self.drivers)
    }

    fn answer(&mut self, params: &Value, host: &Host<'_>, now: i64) -> Result<Prepared> {
        self.preferences = Preferences::read(&host.snapshot["settings"]);
        let caller = serde_json::from_value::<Caller>(params["caller"].clone()).ok();
        let arguments = &params["arguments"];
        let name = params["name"].as_str().unwrap_or("");
        if !self.preferences.enabled
            && name == "list_sessions"
            && host.snapshot["settings"]["hudTools"] == true
        {
            return self
                .list(caller.as_ref(), arguments, host, &[])
                .map(Prepared::Answer);
        }
        if !self.preferences.enabled {
            let mut answer = refused_as(
                delivery::undelivered::MESSAGES_OFF,
                &words::off(language(host.snapshot)),
            );
            if let Some(caller) = caller.filter(|_| sends_message(name)) {
                self.record_refusal(&caller, params, &mut answer, (host, &[]), now);
            }
            return Ok(Prepared::Answer(answer));
        }
        let call = params["call"].as_str().filter(|call| !call.is_empty());
        // Journal lookups can answer before live extras,
        // whose lookups may wait on the application's data. The journal finds
        // a sender by the same session under any of its id's spellings, so
        // the caller needs no canonical id here.
        if name == "call_result" {
            return Ok(Prepared::Answer(
                self.call_result(call.ok_or("call is required")?),
            ));
        }
        if matches!(name, "get_message" | "list_messages") {
            let Some(caller) = caller else {
                return Ok(Prepared::Answer(refused(&words::no_caller(language(
                    host.snapshot,
                )))));
            };
            if name == "get_message" {
                let answer = self.get_message(&caller, arguments, host, now)?;
                return Ok(self.prepare_read(&caller, answer));
            }
            return self
                .list_messages(&caller, arguments, host)
                .map(Prepared::Answer);
        }
        if let Some(call) = call.filter(|_| sends_message(name)) {
            if self.given_up.iter().any(|given_up| given_up == call) {
                return Err(GAVE_UP.into());
            }
            // The same call again: what it sent the first time, sent once.
            if let Some(message) = self.journal.by_call(call) {
                let language = language(host.snapshot);
                return Ok(Prepared::Answer(receipt(
                    message,
                    self.waits(message),
                    language,
                )));
            }
        }
        let extras = self.live_extras(host);
        self.sync_targets(host, &extras);
        let caller = caller.map(|caller| self.canonical_caller(host.snapshot, &extras, caller));
        match name {
            "list_sessions" => self
                .list(caller.as_ref(), arguments, host, &extras)
                .map(Prepared::Answer),
            "list_models" => self
                .models(arguments, language(host.snapshot))
                .map(Prepared::Answer),
            name if sends_message(name) => {
                let Some(caller) = caller else {
                    return Ok(Prepared::Answer(refused(&words::no_caller(language(
                        host.snapshot,
                    )))));
                };
                if let Err(why) = send_checks::destination(name, arguments) {
                    if name == "reply_message" {
                        let mut answer = refused_as(reason::INVALID, &why);
                        self.record_refusal(&caller, params, &mut answer, (host, &extras), now);
                        return Ok(Prepared::Answer(answer));
                    }
                    return Err(why);
                }
                self.calling = call.map(str::to_owned);
                let commit = sender_commit::sender_commit(params);
                let mut answer = if name != "start_session" {
                    self.send(&caller, commit.as_ref(), arguments, host, &extras, now)
                } else {
                    self.start(&caller, commit.as_ref(), arguments, host, now, None)
                };
                self.calling = None;
                if let Ok(Prepared::Answer(refusal)) = &mut answer {
                    self.record_refusal(&caller, params, refusal, (host, &extras), now);
                }
                answer
            }
            _ => Err("Unknown local application tool".into()),
        }
    }
}
