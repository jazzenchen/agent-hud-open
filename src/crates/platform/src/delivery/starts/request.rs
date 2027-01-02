//! What a start is asked with, what a client offers to start, and what
//! became of a start.
use super::*;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartRequest {
    pub provider: Provider,
    pub request_id: String,
    pub text: String,
    /// Paths resolved by the host from completed uploads. Wire requests can
    /// never ask the host to read paths of their own.
    #[serde(skip)]
    pub images: Vec<std::path::PathBuf>,
    /// None is not an offered independent task; empty string explicitly selects it.
    pub folder: String,
    /// The new Codex or Grok Build thread's name, or the first line of the prompt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The model the new session runs, as `list_models` names it; none
    /// leaves it to the client's own choice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<crate::delivery::models::RequestedModel>,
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
impl StartRequest {
    /// Where hooks and history address the new session. The request itself
    /// stays keyed by the selected brand, including when it is repeated.
    pub(crate) fn session_provider(&self) -> Provider {
        match (self.provider, self.app) {
            (Provider::Grok, Some(StartApp::Desktop)) => Provider::Cursor,
            _ => self.provider,
        }
    }

    pub(crate) fn session_title(&self) -> String {
        self.title
            .as_deref()
            .unwrap_or(&self.text)
            .lines()
            .next()
            .unwrap_or("")
            .trim()
            .chars()
            .take(40)
            .collect()
    }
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
    /// its desktop app here, default first. Empty where only `app` can.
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
/// A client the person uses here that cannot start a session now
/// (`SessionStarts::unstarted`): a phone or page lists it greyed out with why,
/// beside the offers, which only ever hold clients that can start one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Unstarted {
    pub provider: Provider,
    /// Why, as a code a phone or page words itself: `notInstalled`, its
    /// command line is not installed (or not found); `notReady`, what starts
    /// it (its app, its plugin host) is not installed or not running.
    pub reason: String,
    /// The command that installs what is missing, where there is one to
    /// type in a terminal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub install: Option<String>,
}
impl Unstarted {
    /// Why, in English, for a caller that shows the sentence as it is.
    pub fn words(&self) -> String {
        let what = match self.provider {
            Provider::Claude => "Claude Code's command line is not installed here, and a Claude Code session starts only through it (the copy inside the Claude desktop app has no sign-in of its own)".to_owned(),
            provider if self.reason == "notInstalled" => format!(
                "The {} command line is needed to start a session here, and it was not found",
                provider.as_str()
            ),
            provider => format!(
                "What starts a {} session here is not installed or not running",
                provider.as_str()
            ),
        };
        match &self.install {
            Some(install) => format!("{what}. Install it with `{install}`, then try again."),
            None => format!("{what}."),
        }
    }
    pub(super) fn missing(provider: Provider) -> Self {
        let command_line = matches!(
            provider,
            Provider::Claude
                | Provider::Codex
                | Provider::Antigravity
                | Provider::Pi
                | Provider::OpenCode
        );
        Self {
            provider,
            reason: if command_line {
                "notInstalled"
            } else {
                "notReady"
            }
            .into(),
            install: match provider {
                Provider::Claude => Some(crate::os::CLAUDE_INSTALL.into()),
                Provider::Codex => Some("npm install -g @openai/codex".into()),
                _ => None,
            },
        }
    }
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
    /// The client refuses to start in this level until the person accepts
    /// its warning once in its own terminal interface: Claude Code's Bypass
    /// permissions (`SessionStarts::open_bypass_consent`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub needs_consent: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartReceipt {
    /// How the first prompt actually went, independent of where the session opens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<agent_hud_agents::brand::Means>,
    pub provider: Provider,
    pub request_id: String,
    pub session_id: Option<String>,
    pub thread_id: Option<String>,
    /// The native acknowledgement of the first prompt, when the host names its turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_id: Option<String>,
    pub state: String,
    pub reason: Option<String>,
    pub job_id: Option<String>,
    pub handoff_pending: bool,
    /// The permission level the session was started in, where the start
    /// named one (`StartRequest::permission`, the client's default filled in).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permission: Option<String>,
    /// For a start that was refused: the code a phone or page words it by,
    /// where Agent HUD knows one (`SessionStarts::refusal_code`)…
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// …and what the client or Agent HUD said of it, as they said it
    /// (`reason` keeps the failure's kind too).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<String>,
}
impl StartReceipt {
    /// A receipt for `request_id` with nothing said yet: no session, no
    /// reason, in no state.
    pub fn blank(provider: Provider, request_id: String) -> Self {
        Self {
            channel: None,
            provider,
            request_id,
            session_id: None,
            thread_id: None,
            turn_id: None,
            state: String::new(),
            reason: None,
            job_id: None,
            handoff_pending: false,
            permission: None,
            code: None,
            words: None,
        }
    }
}
