//! What a start is asked with, what a client offers to start, and what
//! became of a start.
use super::*;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartRequest {
    pub provider: Provider,
    pub request_id: String,
    pub text: String,
    /// None is not an offered independent task; empty string explicitly selects it.
    pub folder: String,
    /// The new Codex thread's name; its first line of text when not given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The model the new session runs, as `list_models` names it; none
    /// leaves it to the client's own choice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// An effort from the selected model, when the start route supports it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_effort: Option<String>,
    /// Where the session runs, where the client has both and the person
    /// chose (`StartOffer::apps`); none leaves the offer's `app`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<StartApp>,
    /// One of the permission levels the client offers this start
    /// (`SessionStarts::permission_levels`); none leaves the client's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permission: Option<String>,
}
/// Where a new session runs: the client's command line, or its desktop app.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StartApp {
    Cli,
    Desktop,
}
impl StartApp {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cli => "cli",
            Self::Desktop => "desktop",
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartOffer {
    pub provider: Provider,
    /// Where a start that names no app runs: `desktop` or `cli`.
    pub app: String,
    /// Where a start may run, when the client has both its command line and
    /// its desktop app here: `["cli","desktop"]`. Empty where only `app` can.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub apps: Vec<String>,
    pub folders: Vec<String>,
    pub without_folder: bool,
    /// The permission levels a start that runs as `app` takes, in the
    /// client's own order and by its own names, its default marked: what a
    /// phone's picker offers and preselects. Empty where it takes none; a
    /// start then names none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub permissions: Vec<OfferedLevel>,
}
/// One permission level as an offer lists it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OfferedLevel {
    pub id: String,
    pub name: String,
    /// The level the client starts in when none is named; one per list.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub default: bool,
    /// A level that skips every request, never preselected.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub never_asks: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartReceipt {
    pub provider: Provider,
    pub request_id: String,
    pub session_id: Option<String>,
    pub thread_id: Option<String>,
    pub state: String,
    pub reason: Option<String>,
    pub job_id: Option<String>,
    pub handoff_pending: bool,
    /// The permission level the session was started in, where the start
    /// named one (`StartRequest::permission`, the client's default filled in).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permission: Option<String>,
}
