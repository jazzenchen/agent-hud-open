//! Native conversation facts shared by readers, lifecycle observers and Remote.
use std::{collections::HashMap, path::PathBuf, sync::Arc};

/// Who wrote an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// The user's words that reached a running turn (the prompt itself is
    /// `Fact::TurnStarted`).
    User,
    Assistant,
}

/// What an item is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Text,
    Tool,
    Thinking,
    /// A receipt visible only to the timeline, separate from activity and chat.
    Timeline,
}

/// One unit the agent or the user wrote inside a turn.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Item {
    /// The turn it belongs to, as its log names the turn; None before the
    /// log's first prompt.
    pub turn: Option<String>,
    /// The client's own id for it, or `o<offset>` where its log gives none.
    pub id: String,
    /// Where it is in its log: the line's byte offset times 64 plus the
    /// block's index within the line, so items sort in the order written.
    pub order: u64,
    pub role: Role,
    pub kind: Kind,
    /// Text items: the words. Tool items: the tool's name, or nothing for
    /// what a call returned. Thinking: what the log holds (Claude logs none).
    pub text: String,
    /// Tool items of a call that is a plan step, an edit or a command: JSON
    /// `{"call","actions":[…]}`, the actions as `agents::transcript::actions`
    /// shapes them. What such a call returned: `{"result":{"call","failed",
    /// "output"?,"outputCut"?}}`. Timeline items carry a TimelineEvent.
    pub detail: Option<String>,
    /// When the line says it was written, in Unix milliseconds.
    pub at_ms: Option<i64>,
}

/// Extra facts carried by tool receipts. Never include the CLI command,
/// its prompt or its output in these records.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TimelineEvent {
    Message(String),
    Cli {
        client: String,
        failed: bool,
        completed_at_ms: Option<i64>,
        /// Separate shell results live on another line. Native completions
        /// carry both halves at the receipt's own position.
        result_offset: Option<u64>,
    },
}

impl TimelineEvent {
    pub(crate) fn receipt(
        self,
        turn: Option<String>,
        id: &str,
        order: u64,
        at_ms: Option<i64>,
    ) -> Item {
        Item {
            turn,
            id: format!("timeline:{id}"),
            order,
            role: Role::Assistant,
            kind: Kind::Timeline,
            text: String::new(),
            detail: serde_json::to_string(&self).ok(),
            at_ms,
        }
    }
}

/// A change in one session's conversation, in the order its log holds it.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Fact {
    /// A prompt started a turn.
    TurnStarted {
        turn: String,
        /// The user's words, where the prompt line holds them.
        prompt: Option<String>,
        /// Where the prompt came from, where the client says: Claude Code
        /// names `human` for what the user typed and `task-notification`
        /// for a background task's notice, among others.
        origin: Option<String>,
        at_ms: Option<i64>,
    },
    Item(Item),
    /// The agent stopped: `outcome` as the session's live facts name it
    /// (completed, interrupted, failed, limited).
    TurnEnded {
        turn: String,
        at_ms: Option<i64>,
        outcome: Option<String>,
    },
}

/// What one read of one log yielded, up to `end_offset`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Batch {
    pub source: String,
    pub session: String,
    pub path: PathBuf,
    /// The byte offset in `path` the facts reach: a store that holds this
    /// batch holds everything before it.
    pub end_offset: u64,
    pub facts: Vec<Fact>,
}

/// Lightweight subscriber to facts already committed by the collector.
pub trait TurnObserver: Send + Sync {
    fn interested(&self, source: &str, session: &str) -> bool;
    /// The prompt can arrive one read after its turn started. Look up
    /// the original start in live facts only in that case.
    fn observe(
        &self,
        source: &str,
        session: &str,
        facts: &[Fact],
        started: &dyn Fn(&str) -> Option<i64>,
    );
}

impl crate::AgentHudCore {
    pub fn observe_turns(&mut self, observer: Arc<dyn TurnObserver>) {
        self.turn_observer = Some(observer);
    }
}

/// A consumer of native changes. Called outside the collector and backend lock.
pub trait ConversationSink: Send + Sync {
    /// An initial read stopped short of the beginning of this native log.
    fn history(&self, _cursor: crate::ConversationHistory) {}
    /// Keeps a batch. An error leaves the store's position where it was, and
    /// core replays from there on a later pass.
    fn deliver(&self, batch: Batch) -> Result<(), String>;
    /// Where the store's knowledge of each log ends, by path. A log absent
    /// here is one the store has never seen.
    fn positions(&self) -> Result<HashMap<PathBuf, u64>, String>;
}

pub type Sink = Arc<dyn ConversationSink>;
