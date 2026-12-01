//! Agent messages: an agent session asks Agent HUD, through its MCP server, to
//! send words into another Claude Code, Codex, Antigravity or DeepSeek Harness
//! session on this computer, or to start one, in a model the user names or
//! else the client's own. A call says only whether the words were handed
//! over: an answer comes back when the other session sends one with
//! `send_message`, as a turn of its own. A tool group of its own, off until the user turns it on
//! (`Preferences`). Delivery goes through `agent_hud_platform::delivery`, the
//! same way as a message typed into a session from the HUD. A call runs on
//! the caller's thread and may outlast the relay's wait for it (Open #118):
//! the relay names each sending call (`call`), asks what became of one whose
//! answer never came (`call_result`), and a call it gave up on before it
//! began sends nothing.
//!
//! The words are kept only while they are delivered: the journal keeps who sent
//! what to whom, a fingerprint of the words and where the answer will be, and
//! an answer is read again from the other session's transcript each time.
mod deliver;
mod extra_cache;
mod extras;
mod flights;
mod follow_up;
mod held;
mod journal;
mod listing;
mod models;
mod outcome;
mod pass;
mod preferences;
mod send;
mod sender_commit;
mod sent;
mod snapshot;
mod start;
#[cfg(test)]
mod tests;
mod tools;
mod transcript;
mod user;
mod wake;
mod words;

pub use deliver::{Delivered, Pending, Step};
pub use held::{HeldStep, HELD};
pub use preferences::{Preferences, Replies, DEFAULT_LIMIT};
pub use sender_commit::with_sender_commit;
pub use transcript::{StoredTurn, Turns};
pub use user::{UserTarget, USER_CLIENTS};
pub use wake::hand_over;

use agent_hud_core::l10n::Language;
use agent_hud_platform::delivery::{
    self, Asked, By, DeliveryState, LocalClients, Operation, PromptForm, Provider, SendRequest,
    SessionStarts, SessionTarget, StartReceipt, StartRequest, Starts, Use, CLAUDE_MESSAGES_OFF,
    DEEPSEEK_MESSAGES_OFF,
};
use agent_hud_platform::repo::Commit;
use deliver::Prepared;
use extra_cache::ExtraCache;
pub use extra_cache::{QUERY_BUSY, QUERY_WAIT_MS};
use extras::*;
use flights::{flight, person_flight};
pub use flights::{Flight, PERSON};
use held::{Draft, HeldStore, ToldStore};
use journal::{Journal, Kind, Message, Party};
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

/// What a sending call answered when it sent `message`, as it stands now;
/// `waits` when the message waits for the user.
fn receipt(message: &Message, waits: bool) -> Value {
    let mut answer = json!({
        "state": message.state,
        "reason": message.reason,
        "waitsForUser": waits,
    });
    if message.kind == Kind::Start {
        answer["sessionId"] = match message.to.session_id.as_str() {
            "" => Value::Null,
            session => session.into(),
        };
    }
    answer
}

/// What a sending call tells its agent: `delivered` true once Agent HUD
/// handed the words over (queued, steered, or a session started with them),
/// with a reason when they still wait for the client to open the session,
/// false with the reason when nothing was sent, null with the reason when the
/// client may have taken them without saying so. `waitsForUser` when the user
/// has the message to send or cancel (`held`), so its sender does not send it
/// again. A started session's id when known. When the other side answers is its own affair: nothing here waits
/// for it or reads it.
fn handed(result: Value) -> Value {
    let delivered = match result["state"].as_str() {
        Some("refused" | "held" | "cancelled") => Value::Bool(false),
        Some("uncertain") => Value::Null,
        _ => Value::Bool(true),
    };
    let mut answer = json!({ "delivered": delivered });
    // A queued message that waits for its client to open the session says
    // so, as a refused or uncertain one says why (Open #154).
    if !result["reason"].is_null() {
        answer["reason"] = result["reason"].clone();
    }
    if result["waitsForUser"] == true {
        answer["waitsForUser"] = true.into();
    }
    if !result["sessionId"].is_null() {
        answer["sessionId"] = result["sessionId"].clone();
    }
    answer
}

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
    /// Whether a Codex command line is known to queue through when no shared
    /// daemon runs.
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
}

impl Messaging {
    pub fn new(
        directory: &Path,
        places: Places,
        clients: Arc<LocalClients>,
        starts: SessionStarts,
        follow: Follow,
        fly: Fly,
    ) -> Self {
        Self {
            preferences: Preferences::default(),
            journal: Journal::load(directory.join("messaging/messages.json")),
            places,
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
        }
    }

    fn answer(&mut self, params: &Value, host: &Host<'_>, now: i64) -> Result<Prepared> {
        self.preferences = Preferences::read(&host.snapshot["settings"]);
        if !self.preferences.enabled {
            return Ok(Prepared::Answer(refused(&words::off(language(
                host.snapshot,
            )))));
        }
        let caller = serde_json::from_value::<Caller>(params["caller"].clone()).ok();
        let arguments = &params["arguments"];
        let name = params["name"].as_str().unwrap_or("");
        let call = params["call"].as_str().filter(|call| !call.is_empty());
        // These two read only the journal, so they answer before live extras,
        // whose lookups may wait on the application's data. The journal finds
        // a sender by the same session under any of its id's spellings, so
        // the caller needs no canonical id here.
        if name == "call_result" {
            return Ok(Prepared::Answer(
                self.call_result(call.ok_or("call is required")?),
            ));
        }
        if name == "list_sent_messages" {
            return Ok(Prepared::Answer(self.sent(
                caller.as_ref(),
                arguments,
                host,
            )));
        }
        if let Some(call) = call.filter(|_| matches!(name, "send_message" | "start_session")) {
            if self.given_up.iter().any(|given_up| given_up == call) {
                return Err(GAVE_UP.into());
            }
            // The same call again: what it sent the first time, sent once.
            if let Some(message) = self.journal.by_call(call) {
                return Ok(Prepared::Answer(receipt(message, self.waits(message))));
            }
        }
        let extras = self.live_extras(host);
        self.sync_targets(host, &extras);
        let caller = caller.map(|caller| self.canonical_caller(host.snapshot, &extras, caller));
        match name {
            "list_sessions" => Ok(Prepared::Answer(self.list(caller.as_ref(), host, &extras))),
            "list_models" => self
                .models(arguments, language(host.snapshot))
                .map(Prepared::Answer),
            "send_message" | "start_session" => {
                let Some(caller) = caller else {
                    return Ok(Prepared::Answer(refused(&words::no_caller(language(
                        host.snapshot,
                    )))));
                };
                self.calling = call.map(str::to_owned);
                let commit = sender_commit::sender_commit(params);
                let answer = if name == "send_message" {
                    self.send(&caller, commit.as_ref(), arguments, host, &extras, now)
                } else {
                    self.start(&caller, commit.as_ref(), arguments, host, now)
                };
                self.calling = None;
                answer
            }
            _ => Err("Unknown local application tool".into()),
        }
    }

    /// Captures each waiting Claude Code or DeepSeek Harness message's state
    /// while the plugin's file still says it (its files go a minute after
    /// they are taken), and forgets messages older than a week.
    /// Whether any message still waits for something maintenance does: its
    /// delivery to be captured, its answer to be thrown back, or its session
    /// to be opened for it.
    pub fn waiting(&self) -> bool {
        self.journal.pending() || self.holding() || self.wakeable().next().is_some()
    }
    /// The 5-second look under the lock; the checks and follow-ups it plans
    /// are delivered with the lock let go, then `finish`ed.
    pub fn plan_maintenance(&mut self, host: &Host<'_>, now: i64) -> Vec<Pending> {
        self.preferences = Preferences::read(&host.snapshot["settings"]);
        let clients = self.clients.clone();
        let mut planned = Vec::new();
        // Until a call names the sessions, as after the app opens, none reads
        // loaded: a waiting message would seem stuck.
        if self.holding() {
            clients.add_targets(sessions_targets(host.snapshot));
        }
        // While agent messages are off, only what the person has goes on.
        if !self.preferences.enabled {
            if self.look_at_held(host, now) {
                self.journal.save();
            }
            self.plan_told(host, now, &mut planned);
            return planned;
        }
        let mut changed = self.journal.prune(now);
        changed |= self.fly_answers(host, now);
        changed |= self.follow_ups(host, now, &mut planned);
        for message in self.journal.messages_mut() {
            if message.kind != Kind::Send
                || !Provider::parse(&message.to.client).is_some_and(Provider::queues_in_channel)
                || !matches!(message.state.as_str(), "queued" | "taken")
            {
                continue;
            }
            if let Ok(Some(receipt)) = clients.receipt(
                provider(&message.to.client),
                &message.to.session_id,
                &message.request_id,
            ) {
                let state = delivered(receipt.state).to_owned();
                if state != message.state {
                    message.state = state;
                    message.reason = receipt.reason.clone();
                    changed = true;
                }
            }
        }
        changed |= self.look_at_held(host, now);
        if changed {
            self.journal.save();
        }
        self.plan_told(host, now, &mut planned);
        self.plan_wakes(host, now, &mut planned);
        planned
    }
}
