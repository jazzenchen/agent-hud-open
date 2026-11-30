//! The clients Agent HUD can hand a message to, and how each takes one.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Hash, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    Claude,
    Codex,
    Antigravity,
    DeepSeek,
    WisCode,
    Cursor,
    Trae,
    WorkBuddy,
    ZCode,
    Qoder,
    Kimi,
    /// Pi and OpenCode take a message through Agent HUD's observer in them
    /// (its mailbox), at once even while the session is idle.
    Pi,
    OpenCode,
}
impl Provider {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
            Self::Antigravity => "antigravity",
            Self::DeepSeek => "deepseek",
            Self::WisCode => "wiscode",
            Self::Cursor => "cursor",
            Self::Trae => "trae",
            Self::WorkBuddy => "workbuddy",
            Self::ZCode => "zcode",
            Self::Qoder => "qoder",
            Self::Kimi => "kimi",
            Self::Pi => "pi",
            Self::OpenCode => "opencode",
        }
    }
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "claude" => Some(Self::Claude),
            "codex" => Some(Self::Codex),
            "antigravity" => Some(Self::Antigravity),
            "deepseek" => Some(Self::DeepSeek),
            "wiscode" => Some(Self::WisCode),
            "cursor" => Some(Self::Cursor),
            "trae" | "trae-cn" => Some(Self::Trae),
            "workbuddy" | "codebuddy" => Some(Self::WorkBuddy),
            "zcode" => Some(Self::ZCode),
            "qoder" | "qoder-cn" | "qoder-work" => Some(Self::Qoder),
            "kimi" => Some(Self::Kimi),
            "pi" => Some(Self::Pi),
            "opencode" => Some(Self::OpenCode),
            _ => None,
        }
    }
    /// Every client, in the order clients are offered.
    pub const ALL: [Provider; 13] = [
        Self::Claude,
        Self::Codex,
        Self::Antigravity,
        Self::DeepSeek,
        Self::Cursor,
        Self::Trae,
        Self::WorkBuddy,
        Self::ZCode,
        Self::Qoder,
        Self::Kimi,
        Self::Pi,
        Self::OpenCode,
        Self::WisCode,
    ];
    /// What the client can do with Agent HUD's messages: one row per client,
    /// which every place that decides it reads.
    #[rustfmt::skip]
    pub fn abilities(self) -> Abilities {
        use {Starts::*, Takes::*};
        let row = |takes, steer, model_per_message, starts| Abilities {
            takes, steer, model_per_message, starts,
        };
        match self {
            //                     takes     steer  model  starts
            Self::Claude      => row(Plugin,   false, false, Agents),
            Self::Codex       => row(App,      true,  false, Agents),
            Self::Antigravity => row(App,      false, true,  Agents),
            Self::DeepSeek    => row(Plugin,   true,  true,  Agents),
            Self::Cursor      => row(StopHook, false, false, Nobody),
            Self::Trae        => row(StopHook, false, false, Nobody),
            Self::WorkBuddy   => row(StopHook, false, false, Nobody),
            Self::ZCode       => row(StopHook, false, false, Nobody),
            Self::Qoder       => row(StopHook, false, false, Nobody),
            Self::Kimi        => row(StopHook, false, false, Nobody),
            Self::Pi          => row(Observer, false, false, Person),
            Self::OpenCode    => row(Observer, false, false, Person),
            Self::WisCode     => row(App,      false, false, Nobody),
        }
    }
    /// Whether the session takes a message through Agent HUD's hook channel:
    /// its own stop hook, or Agent HUD's observer in the client.
    pub fn uses_hook_channel(self) -> bool {
        matches!(self.abilities().takes, Takes::StopHook | Takes::Observer)
    }
    /// Whether Agent HUD's observer in the client takes the session's
    /// messages from the hook channel (`agents::hooks` mailbox.js), rather
    /// than its stop hook.
    pub fn uses_observer(self) -> bool {
        self.abilities().takes == Takes::Observer
    }
    /// Whether a message may go into the session's turn in progress
    /// (`Abilities::steer`).
    pub fn takes_steer(self) -> bool {
        self.abilities().steer
    }
    /// Whether a message waits in a channel Agent HUD keeps until the client
    /// takes it, rather than going to the client's own app.
    pub fn queues_in_channel(self) -> bool {
        self.abilities().takes != Takes::App
    }
}

/// How a client's session takes a message from Agent HUD.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Takes {
    /// Agent HUD's plugin in the client submits it once the session is idle
    /// (Claude Code), or into the session's own queue (DeepSeek Harness).
    Plugin,
    /// Agent HUD hands it to the client's own app or server, which queues it
    /// (Codex, Antigravity).
    App,
    /// The session's own stop hook hands it over when one of its turns ends;
    /// a rewake hook waiting in the session takes it at once (Qoder CLI).
    StopHook,
    /// Agent HUD's observer in the client hands it over as soon as the open
    /// session is idle.
    Observer,
}

/// Who may start a new session of a client through Agent HUD.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Starts {
    /// An agent with `start_session`, the phone and the person's own window.
    Agents,
    /// Only the phone and the person's own window.
    Person,
    Nobody,
}

/// What a client can do with Agent HUD's messages (`Provider::abilities`).
/// Whether a session takes one now is decided live, from these and what is
/// running (`LocalClients::targets`, messaging's listing).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Abilities {
    pub takes: Takes,
    /// A message may go into the session's turn in progress
    /// (`Operation::Steer` naming no turn), and is refused when no turn runs:
    /// Codex's desktop owner or command line, and DeepSeek Harness through
    /// Agent HUD's plugin.
    pub steer: bool,
    /// A message into a session it already runs can name the model it goes
    /// on in: Antigravity takes a model with each message and Harness's
    /// plugin switches the session first.
    pub model_per_message: bool,
    pub starts: Starts,
}

#[cfg(test)]
mod tests {
    use super::{Provider::*, *};

    fn with(test: impl Fn(Provider) -> bool) -> Vec<Provider> {
        Provider::ALL.into_iter().filter(|p| test(*p)).collect()
    }

    #[test]
    fn every_client_is_listed_once_by_its_own_name() {
        // A client added to `Provider` and not to `ALL` stops this compiling.
        let position = |provider| match provider {
            Claude => 0,
            Codex => 1,
            Antigravity => 2,
            DeepSeek => 3,
            Cursor => 4,
            Trae => 5,
            WorkBuddy => 6,
            ZCode => 7,
            Qoder => 8,
            Kimi => 9,
            Pi => 10,
            OpenCode => 11,
            WisCode => 12,
        };
        for provider in Provider::ALL {
            assert_eq!(Provider::ALL[position(provider)], provider);
            assert_eq!(Provider::parse(provider.as_str()), Some(provider));
        }
    }

    #[test]
    fn the_table_answers_what_each_client_did_before_it() {
        let hooks = [Cursor, Trae, WorkBuddy, ZCode, Qoder, Kimi, Pi, OpenCode];
        assert_eq!(with(Provider::uses_hook_channel), hooks);
        assert_eq!(with(Provider::uses_observer), [Pi, OpenCode]);
        assert_eq!(with(Provider::takes_steer), [Codex, DeepSeek]);
        assert_eq!(
            with(Provider::queues_in_channel),
            [&[Claude, DeepSeek][..], &hooks].concat()
        );
        assert_eq!(
            with(|p| p.abilities().model_per_message),
            [Antigravity, DeepSeek]
        );
        assert_eq!(
            with(|p| p.abilities().starts == Starts::Agents),
            [Claude, Codex, Antigravity, DeepSeek]
        );
        assert_eq!(
            super::super::starts::started().collect::<Vec<_>>(),
            [Claude, Codex, Antigravity, DeepSeek, Pi, OpenCode]
        );
    }
}
