//! What the drivers are asked about and what they answer, the same for every
//! agent.
use super::super::process::Silent;
use super::*;
pub use agent_hud_agents::sessions::Cannot;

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
    /// messages, and is stopped (`SessionDrivers::release`) for another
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
    pub(in crate::delivery) fn held(holder: Holder, name: Option<String>) -> Self {
        Self::Held {
            holder,
            name,
            job: None,
        }
    }
    /// Whether it needs no taking: Agent HUD has it, or a background job of
    /// Claude Code's, which takes messages as it is.
    pub fn taken(&self) -> bool {
        matches!(
            self,
            Self::Ours
                | Self::Held {
                    holder: Holder::ClaudeBackground,
                    ..
                }
        )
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
    /// Whether a session taken over runs in its agent's own background job,
    /// whose turn ends where it is let go, and not in Agent HUD.
    pub runs_there: bool,
}

impl Takeover {
    /// Whether Agent HUD may take the session now.
    pub fn may_take(&self) -> bool {
        self.takes && self.hold == Hold::Free
    }
}

/// Whether a client archives one of its sessions along with Agent HUD, as
/// the windows, the cards and the agent tool say before anything is
/// archived: they read it here, where the telling itself is decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Along {
    Yes,
    /// Once the client runs again.
    WhenRunning,
    /// Once another session is open in the client: it is asked through one.
    /// Said as `whenRunning`, which a page from before knows, with what it
    /// waits for beside it (`waitsFor`).
    WhenSession,
    /// Once the client lets go of this session (`along_session`).
    WhenFree,
    /// Not before Agent HUD's plugin is in the client.
    NeedsPlugin,
    /// Never, as it stands now: why.
    No(Cannot),
}

impl Along {
    /// Whether the client is told, now or later.
    pub fn told(self) -> bool {
        !matches!(self, Self::NeedsPlugin | Self::No(_))
    }
    /// Why it never is, as a code the windows word.
    pub fn cannot(self) -> Option<Cannot> {
        match self {
            Self::No(why) => Some(why),
            _ => None,
        }
    }
}

impl Serialize for Along {
    fn serialize<S: serde::Serializer>(&self, to: S) -> std::result::Result<S::Ok, S::Error> {
        to.serialize_str(match self {
            Self::Yes => "yes",
            Self::WhenRunning | Self::WhenSession => "whenRunning",
            Self::WhenFree => "whenFree",
            Self::NeedsPlugin => "needsPlugin",
            Self::No(_) => "no",
        })
    }
}

/// Which way an agent is asked to archive a session, as a code the windows
/// word: what the person reads before they choose.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum WayIn {
    /// Agent HUD's plugin, in another session open in the Claude app.
    ClaudeSession,
    /// A `codex app-server` Agent HUD starts for it, and ends.
    CodexServer,
    /// Agent HUD's plugin in DeepSeek Harness.
    HarnessPlugin,
    /// The local server the Kimi Code that runs here has.
    KimiServer,
    /// The local language server of the Antigravity app that runs here.
    LanguageServer,
    /// A `kimi web` Agent HUD starts for it, as none runs, and ends.
    KimiWeb,
    /// A `qwen serve` Agent HUD starts for it, and ends.
    QwenServer,
}

/// What came of an action, the same answers for every agent and action.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "came", rename_all = "camelCase")]
pub enum Came {
    Done,
    /// Not now. What the person asked to archive is asked for again.
    Later {
        why: Why,
        #[serde(skip_serializing_if = "Option::is_none")]
        said: Option<String>,
    },
    /// Its agent would not: `said` is why, as a code the windows word
    /// (`said`), else in the agent's own words.
    Refused {
        #[serde(skip_serializing_if = "Option::is_none")]
        said: Option<String>,
    },
    /// The agent has no such thing to offer.
    Unsupported,
}

impl Came {
    pub(in crate::delivery) const IN_USE: Self = Self::later(Why::InUse);
    pub(in crate::delivery) const NOT_RUNNING: Self = Self::later(Why::NotRunning);
    pub(in crate::delivery) const NO_ANSWER: Self = Self::later(Why::NoAnswer);
    pub(in crate::delivery) const REFUSED: Self = Self::Refused { said: None };

    const fn later(why: Why) -> Self {
        Self::Later { why, said: None }
    }
    /// `program` was started to be asked and did not get so far (`silent`):
    /// one from before `since` had no way in, and whatever stopped another
    /// would stop it again. One that was only slow is asked again.
    pub(in crate::delivery) fn not_started(program: &Path, since: &str, silent: Silent) -> Self {
        use crate::installs::{older, version};
        match silent {
            Silent::Late => Self::NO_ANSWER,
            Silent::Ended if version(program).is_some_and(|here| older(&here, since)) => {
                Self::cannot(Cannot::NeedsUpdate)
            }
            Silent::Ended => Self::REFUSED,
        }
    }
    /// It was asked, and has no way in as it stands: the code is the reason.
    pub(in crate::delivery) fn cannot(why: Cannot) -> Self {
        let code = serde_json::to_value(why).ok();
        Self::Refused {
            said: code.and_then(|code| code.as_str().map(str::to_owned)),
        }
    }
    /// What came of taking a session or letting it go.
    pub(super) fn of<T>(result: &Result<T>) -> Self {
        match result {
            Ok(_) => Self::Done,
            Err(Failure::Unsupported(_)) => Self::Unsupported,
            Err(Failure::Rejected(why)) if why.starts_with(HELD) => Self::IN_USE,
            Err(why) => Self::Refused {
                said: Some(failure_words(why)),
            },
        }
    }
}

/// Why an agent does not do it now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Why {
    /// A program, or a turn of the session's, has it.
    InUse,
    /// The agent does not run, or nothing in it that could be asked.
    NotRunning,
    /// It did not answer.
    NoAnswer,
}

/// A session, as its driver is asked about it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SessionRef {
    pub id: String,
    /// The client it is of, one of its agent's (`agents::split`); its
    /// agent's id where that is one client.
    pub client: Option<String>,
    /// Its id in the list its agent keeps, where that list names it by one
    /// of its own (`agents::sessions::Named`).
    pub listed_as: Option<String>,
    /// The folder it works in.
    pub folder: Option<PathBuf>,
    /// The sessions that come from it, which its agent may put away with it:
    /// none of them is asked to do it.
    pub below: Vec<String>,
}

impl SessionRef {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            ..Self::default()
        }
    }
}
