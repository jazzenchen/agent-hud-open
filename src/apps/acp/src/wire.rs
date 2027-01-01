//! What Agent HUD and its ACP helper (`agent-hud-acp`) say to each other:
//! one JSON object a line, orders on the helper's standard input and events
//! on its standard output. Each side's first line is its hello, and each
//! refuses a hello that names another protocol. The two share no crate, so
//! this file is kept the same word for word in both (the app's
//! `src/crates/platform/src/acp/wire.rs`, the helper's
//! `src/apps/acp/src/wire.rs`); a test of the app's compares them.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeMap, path::PathBuf};

/// Raised with every change the other side could misread.
pub const PROTOCOL: u32 = 5;

/// From the app to the helper.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Order {
    /// The first line. `grace_ms` is how long an agent's process stays up
    /// after its last order.
    Hello { protocol: u32, grace_ms: u64 },
    /// A new session in `folder` with `text` as its first prompt. The reply
    /// is the session's id, once the agent took the prompt.
    Start {
        id: u64,
        command: AgentCommand,
        folder: PathBuf,
        #[serde(flatten)]
        prompt: Prompt,
        /// Set on the new session before its first prompt, in this order:
        /// the agent's own option ids and values (`session/set_config_option`).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        options: Vec<SessionOption>,
    },
    /// `text` into the existing `session`, opened in `folder` for it.
    /// Replied to once the agent took it.
    Send {
        id: u64,
        command: AgentCommand,
        session: String,
        folder: PathBuf,
        #[serde(flatten)]
        prompt: Prompt,
        /// Set on the session first, in this order, as for `Start`: a mode
        /// the person changed it to since (`session/set_config_option`).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        options: Vec<SessionOption>,
    },
    /// `text` into the turn Agent HUD sent that runs in `session`, which is
    /// open: a second prompt, which an agent that takes one goes on with in
    /// place of the first (Antigravity). Replied to once the agent took it;
    /// `Failed` where no such turn runs.
    Steer {
        id: u64,
        command: AgentCommand,
        session: String,
        text: String,
    },
    /// The app waits no longer for the order `id`, which gets its reply at
    /// once. `Failed` when its words had not left for the agent, or it had
    /// turned them down: they never leave again. `Uncertain` otherwise.
    GiveUp { id: u64 },
    /// Stop a turn that a run of Agent HUD's which is over left in
    /// `session`: an agent may go on with such a turn by itself when its
    /// server starts again. The session is opened in `folder`, its turn
    /// cancelled, and it is closed. Replied to once that is done.
    Halt {
        id: u64,
        command: AgentCommand,
        session: String,
        folder: PathBuf,
    },
    /// Stop the turn Agent HUD sent that runs in `client`'s `session`, as
    /// the protocol's `session/cancel` does. Nothing is replied: the turn's
    /// end says how it ended. Nothing happens where no such turn runs.
    Cancel { client: String, session: String },
    /// The person's answer to `Event::Ask`: an option's id, or null to
    /// cancel the request.
    Answer { ask: u64, option: Option<String> },
    /// Close every open session, end every agent and exit. The end of the
    /// input means the same.
    Stop,
}

/// Attachments are read by the app that accepted the upload. The helper
/// never opens files named by a message.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Prompt {
    pub text: String,
    /// Grok carries this exact id through hooks and session updates.
    #[serde(default, rename = "turnId", skip_serializing_if = "Option::is_none")]
    pub turn_id: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<Image>,
}

impl From<&str> for Prompt {
    fn from(text: &str) -> Self {
        Self {
            text: text.into(),
            turn_id: None,
            images: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Image {
    pub mime_type: String,
    pub data: String,
}

/// One of a session's options as the agent names it (`configOptions`), and
/// the value it is set to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionOption {
    pub id: String,
    pub value: String,
}

/// From the helper to the app.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Event {
    /// The first line.
    Hello { protocol: u32 },
    /// What became of the order `id`. Each start and send gets one.
    Reply {
        id: u64,
        #[serde(flatten)]
        outcome: Outcome,
    },
    /// A permission request to put to the person.
    Ask {
        ask: u64,
        #[serde(flatten)]
        question: PermissionAsk,
    },
    /// Nobody waits for that answer any more: the agent withdrew its
    /// request, or its connection ended.
    Withdrawn { ask: u64 },
    /// Whether a turn Agent HUD sent runs in a session, which is open in
    /// the agent meanwhile. It is sent before the reply to the order.
    Running {
        client: String,
        session: String,
        running: bool,
        #[serde(default, rename = "turnId", skip_serializing_if = "Option::is_none")]
        turn_id: Option<String>,
    },
    /// What an agent's server said of itself when it was started
    /// (`initialize`): its version, and what it offers, as the protocol
    /// names them.
    Agent {
        client: String,
        #[serde(flatten)]
        about: AgentAbout,
    },
    /// How a turn the agent took ended, before `Running` says it runs no
    /// longer. An agent may end a turn that failed as it ends any other,
    /// with only its words to tell.
    Ended {
        client: String,
        session: String,
        #[serde(flatten)]
        end: TurnEnd,
    },
}

/// What an agent's server says of itself.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentAbout {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// What it offers: "image", "audio" and "embeddedContext" in a prompt;
    /// "load", "resume", "close" and "list" of its sessions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub offers: Vec<String>,
    /// The ways it can be signed in to, by their ids.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sign_ins: Vec<String>,
}

/// How a turn ended.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnEnd {
    /// Why the agent stopped, as the protocol names it ("end_turn",
    /// "refusal", "cancelled"); none where it gave no answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop: Option<String>,
    /// The agent's error, where the turn ended with one after it took the
    /// prompt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// The last words the agent wrote in the turn: what it said since its
    /// last tool call, its end at most; none where it said nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    /// A started session's id; nothing for a send.
    Ok(Option<String>),
    Error(AcpError),
}

/// How to run an agent's protocol server, such as `kimi acp`, and to
/// understand it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentCommand {
    /// The agent's provider id ("kimi"): one process serves each.
    pub client: String,
    pub executable: PathBuf,
    pub arguments: Vec<String>,
    /// Added to Agent HUD's own environment.
    pub environment: BTreeMap<String, String>,
    /// How the agent says that another of its processes changed a session
    /// since it was opened, and that it took nothing.
    pub stale: ErrorMark,
    /// The same, that the session is busy: another of its processes has it,
    /// or a turn runs there.
    pub in_use: ErrorMark,
    /// The oldest version of the agent's server that is driven, as its
    /// `initialize` names itself: an older one, or one that names none, is
    /// told nothing more, and its orders are `Unsupported`. None where any
    /// will do.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oldest: Option<String>,
    /// How long the agent's process stays up after its last order, where
    /// that is not the hello's `grace_ms`. Zero on Send requests a fresh
    /// process for this session only, released before idle is reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grace_ms: Option<u64>,
    /// A file the helper keeps locked while the agent's process runs, for
    /// an agent whose data folder only one process may work in. While
    /// another process holds it, nothing is started and the agent's orders
    /// are `Unsupported`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lock: Option<PathBuf>,
    /// The agent's server is known to speak protocol v1 alone: it is not
    /// started once more just to be asked for v2.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub v1: bool,
}

/// How one of an agent's own errors is told, as the protocol has no code for
/// it: by the code in its data, one of `codes`, or by a text of its that
/// holds all `words`, which are in lower case. One with neither marks no
/// error.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ErrorMark {
    pub codes: Vec<String>,
    pub words: Vec<String>,
}

/// Why an agent did not take a session or a message.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "words", rename_all = "camelCase")]
pub enum AcpError {
    /// The session is busy: another instance of the agent has it, or a turn
    /// runs there; the agent's words.
    InUse(String),
    /// It cannot be done here: the agent offers no way to open an existing
    /// session, say, or this copy of Agent HUD has no ACP helper.
    Unsupported(String),
    /// It was not done, as the agent or the helper reported, or it never
    /// left for the agent.
    Failed(String),
    /// Nobody can tell whether the agent took it: its words may have left,
    /// and no answer came. It must not be sent again.
    Uncertain(String),
    /// The agent's server is older than its command asks for: the version
    /// it named itself by, or nothing where it named none. It was told
    /// nothing after `initialize`.
    Old(String),
    /// The agent asks for a sign-in, by the protocol's own error for that
    /// (`auth_required`, -32000) or its words; the agent's words. It took
    /// nothing.
    SignedOut(String),
}

/// A request with a structured answer instead of permission options.
/// The answer travels as JSON in Answer.option, or null for cancellation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Interaction {
    Question,
    Plan,
}

/// A tool call or interactive request the agent wants the person to answer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PermissionAsk {
    pub client: String,
    pub session: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interaction: Option<Interaction>,
    /// The tool's kind as the protocol names it ("execute", "edit"), when given.
    pub kind: Option<String>,
    /// The tool's input as the agent reports it, or null.
    pub input: Value,
    pub options: Vec<PermissionChoice>,
    /// The tool call's id as the agent names it, when it names one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub call: Option<String>,
}

/// One answer the agent offers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PermissionChoice {
    pub id: String,
    pub name: String,
    pub kind: ChoiceKind,
}

/// What choosing an option does, as the agent labels it: the names are the
/// Agent Client Protocol's own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChoiceKind {
    AllowOnce,
    AllowAlways,
    RejectOnce,
    RejectAlways,
    /// A kind of the agent's own, which protocol v2 allows: its wire name.
    #[serde(untagged)]
    Other(String),
}
