//! The clients Agent HUD can hand a message to, and how each takes one.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Hash, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    Claude,
    Codex,
    Antigravity,
    #[serde(rename = "grok-cli")]
    Grok,
    Gemini,
    DeepSeek,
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
            Self::Grok => "grok-cli",
            Self::Gemini => "gemini",
            Self::DeepSeek => "deepseek",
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
    /// What its agent says of its sessions and takes on them; None where its
    /// sessions are not read.
    pub fn sessions(self) -> Option<&'static agent_hud_agents::Sessions> {
        agent_hud_agents::by_id(self.as_str())?.sessions
    }
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "claude" => Some(Self::Claude),
            "codex" => Some(Self::Codex),
            "antigravity" => Some(Self::Antigravity),
            "grok-cli" => Some(Self::Grok),
            "gemini" => Some(Self::Gemini),
            "deepseek" => Some(Self::DeepSeek),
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
    pub const ALL: [Provider; 14] = [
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
        Self::Gemini,
        Self::Grok,
    ];
    /// What the client can do with Agent HUD's messages. Where its clients
    /// differ it is the command line's row, and whoever asks for a session
    /// must ask for the client that is proven to have it (`abilities_of`).
    pub fn abilities(self) -> Abilities {
        self.abilities_of(Client::Cli)
    }
    /// What the client can do, for one of an agent's clients where they
    /// differ: read from its brand (`agents::brand`), which every client a
    /// message goes to has.
    pub fn abilities_of(self, client: Client) -> Abilities {
        let brand = agent_hud_agents::brand::by_id(self.as_str());
        of_brand(brand.expect("a brand"), client, crate::os::OS)
    }
    /// Whether Agent HUD drives the client's command line over ACP
    /// (`agents::acp::Acp`), into its idle sessions and to start one.
    pub fn over_acp(self) -> bool {
        self.abilities().idle == Idle::Acp
    }
    /// Whether Agent HUD reaches the client's sessions through its own KAP
    /// server (`delivery::kap`), into any idle session and to start one,
    /// where it has that driver: Kimi Code's desktop app and `kimi web`
    /// serve the command line's sessions too. Kimi is then never driven over
    /// ACP.
    pub fn over_kap(self) -> bool {
        use agent_hud_agents::brand::{by_id, Means};
        by_id(self.as_str()).is_some_and(|brand| {
            let mut ways = brand.engines.iter().flat_map(|engine| engine.ways.iter());
            ways.any(|way| way.means == Means::Kap)
        })
    }
    /// Whether the session takes a message through Agent HUD's hook channel:
    /// its own stop hook, or Agent HUD's observer in the client.
    pub fn uses_hook_channel(self) -> bool {
        matches!(self.abilities().takes, Takes::StopHook | Takes::Observer)
    }
    /// A second, hook-based way may serve an external terminal while ACP
    /// takes messages to sessions that Agent HUD itself drives.
    pub(crate) fn has_stop_hook(self) -> bool {
        use agent_hud_agents::brand::{by_id, Can, Means};
        by_id(self.as_str()).is_some_and(|brand| {
            brand
                .engines
                .iter()
                .any(|e| e.ways(Can::TurnEnd).any(|way| way.means == Means::Hooks))
        })
    }
    /// Whether Agent HUD's observer in the client takes the session's
    /// messages from the hook channel (`agents::hooks` mailbox.js), rather
    /// than its stop hook.
    pub fn uses_observer(self) -> bool {
        self.abilities().takes == Takes::Observer
    }
    /// Whether the client's tool hook notes which session calls
    /// a messaging tool (`hooks::call_note`), for a client whose MCP calls
    /// and environment name no session and whose sessions share one relay
    /// process.
    pub fn notes_calls(self) -> bool {
        matches!(self, Self::Cursor | Self::WorkBuddy | Self::ZCode)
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

/// A brand's abilities as delivery asks for them: for its command line, or
/// for its other engines (all of them where it has none of that kind).
fn of_brand(
    brand: &agent_hud_agents::brand::Brand,
    client: Client,
    os: agent_hud_agents::Os,
) -> Abilities {
    use agent_hud_agents::brand::{Can, Kind, Means};
    let cli = |engine: &&agent_hud_agents::brand::Engine| {
        (engine.kind == Kind::Cli) == (client == Client::Cli)
    };
    let mut engines: Vec<_> = brand.source_engines().filter(cli).collect();
    if engines.is_empty() {
        engines = brand.source_engines().collect();
    }
    // How a message goes in is what the client is, on every system: where
    // its way does not run here (hooks Agent HUD does not put in on
    // Windows), it takes none here (`targets::hook_supported_on`), and is
    // not to be taken for a client whose own app takes it.
    let kind_of = |can: Can| engines.iter().flat_map(|engine| engine.ways(can)).next();
    let turn_end = kind_of(Can::TurnEnd);
    let takes = match turn_end.map(|way| way.means) {
        Some(Means::Plugin) => Takes::Plugin,
        Some(Means::Hooks) => Takes::StopHook,
        Some(Means::Observer) => Takes::Observer,
        _ => Takes::App,
    };
    let idle = match (kind_of(Can::Idle), turn_end) {
        (None, _) => Idle::Nothing,
        // A hook that waits in the session hands a message over while it is
        // idle (Qoder's command line), though it is the stop hook's way too.
        (Some(idle), _) if idle.means == Means::Hooks => Idle::Rewake,
        (Some(idle), Some(end)) if std::ptr::eq(idle, end) => Idle::Same,
        // A server of the client's own that opens an idle session: its ACP
        // server, or Kimi Code's KAP server, which stands before it. Where
        // the KAP server is not there, only a session proven to be the
        // command line's is opened, so the other clients' row has none.
        (Some(idle), _) if idle.means == Means::Acp => Idle::Acp,
        (Some(idle), _) if idle.means == Means::Kap => match client {
            Client::Cli => Idle::Acp,
            Client::Other => Idle::Nothing,
        },
        (Some(_), _) => Idle::Same,
    };
    Abilities {
        takes,
        // A steer goes where any engine takes one. A model goes with a
        // message only where every engine has a way that takes both:
        // whichever of them has the session.
        steer: brand
            .source_engines()
            .any(|engine| engine.can_on(Can::Steer, os)),
        model_per_message: brand.source_engines().all(|engine| {
            engine
                .ways(Can::Model)
                .any(|way| way.runs_on(os) && way.can(Can::TurnEnd))
        }),
        // A new session is the brand's, whichever engine starts it; one
        // that only Kimi Code's KAP server starts is the command line's row.
        starts: match starts(brand, client, os) {
            Some(true) => Starts::Person,
            Some(false) => Starts::Agents,
            None => Starts::Nobody,
        },
        idle,
    }
}

/// Whether a way of `brand` starts a session on `os`, and whether it is for
/// the person alone (`Way::person`); none where no way does.
fn starts(
    brand: &agent_hud_agents::brand::Brand,
    client: Client,
    os: agent_hud_agents::Os,
) -> Option<bool> {
    use agent_hud_agents::brand::{Can, Means};
    let ways = brand
        .engines
        .iter()
        .flat_map(|engine| engine.ways(Can::Start));
    let mut ways = ways.filter(|way| {
        way.runs_on(os) && (!matches!(way.means, Means::Kap | Means::Acp) || client == Client::Cli)
    });
    let first = ways.next()?;
    Some(first.person && ways.all(|way| way.person))
}

/// Which of an agent's clients a row is for, where they differ. This is
/// never an id: an agent's own is its command line's as well, so an id
/// cannot say whether that is proven.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Client {
    /// The command line, where that is proven.
    Cli,
    /// Any other, and one that is not known.
    Other,
}

impl Client {
    /// The client whose hooks the agent `id` has: only Qoder's command line
    /// has a hook that waits in a session (`Idle::Rewake`).
    fn with_hooks_of(id: &str) -> Self {
        match id {
            "qoder" | "qoder-cn" => Self::Cli,
            _ => Self::Other,
        }
    }
}

/// Whether the client with this id hands a session a message even while it
/// is idle, by what is in the session itself: Agent HUD's observer, or a
/// rewake hook that waits there (Qoder CLI's).
pub fn wakes_idle(client: &str) -> bool {
    Provider::parse(client).is_some_and(|provider| {
        let row = provider.abilities_of(Client::with_hooks_of(client));
        row.takes == Takes::Observer || row.idle == Idle::Rewake
    })
}

/// How a client's session takes a message from Agent HUD when a turn ends,
/// or, where it does not matter, at any time.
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

/// How a message gets into a client's idle session. Whether one can now is
/// decided live, from what runs and whose the session is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Idle {
    /// As when a turn ends (`Takes`).
    Same,
    /// A rewake hook, where one waits in the session.
    Rewake,
    /// Agent HUD opens the session over the client's ACP server, where it
    /// may (`LocalClients::may_wake`). Its stop hook takes one too, when a
    /// turn ends; the claim in the hook channel lets only one have it.
    Acp,
    /// It does not: the message waits for a turn to end.
    Nothing,
}

/// Who may start a new session of a client through Agent HUD.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Starts {
    /// An agent with `start_session`. The phone and the person's own window
    /// too, where they offer the client: the window leaves Kimi Code out
    /// (messaging's `USER_CLIENTS`).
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
    /// Claude Code and DeepSeek Harness through Agent HUD's plugin, and
    /// Antigravity.
    pub steer: bool,
    /// A message into a session it already runs can name the model it goes
    /// on in: Antigravity takes a model with each message, and Harness's
    /// plugin and Claude Code's switch the session first.
    pub model_per_message: bool,
    pub starts: Starts,
    pub idle: Idle,
}

#[cfg(test)]
mod tests {
    use super::{Provider::*, *};
    use agent_hud_agents::access::{Access, Basis, By, Closed, Use};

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
            Gemini => 12,
            Grok => 13,
        };
        for provider in Provider::ALL {
            assert_eq!(Provider::ALL[position(provider)], provider);
            assert_eq!(Provider::parse(provider.as_str()), Some(provider));
        }
    }

    /// Hook providers still use the stop hook on Windows. A supported
    /// launch contract does not give Cursor an idle wake-up route.
    #[test]
    fn a_client_takes_messages_the_same_way_on_every_system() {
        use agent_hud_agents::{brand::by_id, Os};
        for os in [Os::MacOs, Os::Linux, Os::Windows] {
            for id in ["cursor", "trae", "workbuddy", "zcode", "qoder", "kimi"] {
                let row = of_brand(by_id(id).unwrap(), Client::Cli, os);
                assert_eq!(row.takes, Takes::StopHook, "{id} on {os:?}");
            }
            let qoder = of_brand(by_id("qoder").unwrap(), Client::Cli, os);
            assert_eq!(qoder.idle, Idle::Rewake, "{os:?}");
        }
        assert!(super::super::targets::takes_messages_on(
            "cursor",
            Os::Windows
        ));
    }

    #[test]
    fn the_table_answers_what_each_client_did_before_it() {
        let hooks = [Cursor, Trae, WorkBuddy, ZCode, Qoder, Kimi, Pi, OpenCode];
        assert_eq!(with(Provider::uses_hook_channel), hooks);
        assert_eq!(with(Provider::uses_observer), [Pi, OpenCode]);
        assert_eq!(with(Provider::notes_calls), [Cursor, WorkBuddy, ZCode]);
        assert_eq!(
            with(Provider::takes_steer),
            [Claude, Antigravity, DeepSeek, Grok]
        );
        assert_eq!(
            with(Provider::queues_in_channel),
            [&[Claude, DeepSeek][..], &hooks].concat()
        );
        assert_eq!(
            with(|p| p.abilities().model_per_message),
            [Claude, Antigravity, DeepSeek, Grok]
        );
        assert_eq!(with(Provider::over_acp), [Kimi]);
        let mut agents = vec![Claude, Codex, Antigravity, DeepSeek, Kimi];
        let mut started = agents.clone();
        started.extend([Pi, OpenCode]);
        if crate::GEMINI_DESKTOP {
            agents.push(Gemini);
            started.push(Gemini);
        }
        agents.push(Grok);
        started.push(Grok);
        assert_eq!(with(|p| p.abilities().starts == Starts::Agents), agents);
        assert_eq!(super::super::starts::started().collect::<Vec<_>>(), started);
    }

    /// Kimi Code and Grok can start via their CLI server. On macOS
    /// Grok Build can also start through its own local agent host.
    #[test]
    fn abilities_by_provider_and_client() {
        use super::{Client::*, Idle, Starts, Takes};
        let was = |provider| match provider {
            // Its plugin runs `/model` before the words (`slash`), and puts
            // a steer's into the turn in progress.
            Claude => (Takes::Plugin, true, true, Starts::Agents),
            Gemini => (
                Takes::App,
                false,
                false,
                if crate::GEMINI_DESKTOP {
                    Starts::Agents
                } else {
                    Starts::Nobody
                },
            ),
            Codex => (Takes::App, false, false, Starts::Agents),
            Grok => (Takes::App, true, true, Starts::Nobody),
            // Its language server takes a message into a turn in progress.
            Antigravity => (Takes::App, true, true, Starts::Agents),
            DeepSeek => (Takes::Plugin, true, true, Starts::Agents),
            Cursor | Trae | WorkBuddy | ZCode | Qoder | Kimi => {
                (Takes::StopHook, false, false, Starts::Nobody)
            }
            Pi | OpenCode => (Takes::Observer, false, false, Starts::Person),
        };
        for provider in Provider::ALL {
            for client in [Cli, Other] {
                let row = provider.abilities_of(client);
                let is = (row.takes, row.steer, row.model_per_message, row.starts);
                let (takes, steer, model, mut starts) = was(provider);
                if matches!((provider, client), (Kimi | Grok, Cli))
                    || (provider == Grok && crate::brand::OS == agent_hud_agents::Os::MacOs)
                {
                    starts = Starts::Agents;
                }
                assert_eq!(is, (takes, steer, model, starts), "{provider:?} {client:?}");
                let idle = match (provider, client) {
                    (Kimi, Cli) => Idle::Acp,
                    (Qoder, Cli) => Idle::Rewake,
                    _ if takes == Takes::StopHook => Idle::Nothing,
                    _ => Idle::Same,
                };
                assert_eq!(row.idle, idle, "{provider:?} {client:?}");
            }
        }
    }

    #[test]
    fn grok_build_starts_are_specific_to_the_macos_host() {
        use agent_hud_agents::{grok, Os};
        for os in [Os::MacOs, Os::Linux, Os::Windows] {
            let row = |client| of_brand(&grok::brand::BRAND, client, os).starts;
            assert_eq!(row(Client::Cli), Starts::Agents);
            assert_eq!(
                row(Client::Other),
                if os == Os::MacOs {
                    Starts::Agents
                } else {
                    Starts::Nobody
                },
                "{os:?}"
            );
        }
    }

    /// Whom a rule closes waking `agent` to, and not messages, though its
    /// sessions have no way in for an idle one beside the one for a turn's
    /// end (`Idle::Rewake`, `Idle::Acp`): `Use::Wake` is none of its.
    fn wake_rules_that_do_not_fit(access: Access) -> Vec<(&'static str, By)> {
        let mut found = Vec::new();
        for agent in agent_hud_agents::ALL.iter().map(|agent| agent.id) {
            let apart = Provider::parse(agent).is_some_and(|provider| {
                let hooks = provider.abilities_of(Client::with_hooks_of(agent));
                hooks.idle == Idle::Rewake || provider.over_acp()
            });
            for by in [By::Here, By::Remote, By::Agent] {
                let closed = |what| access.closed(agent, what, by).is_some();
                if !apart && closed(Use::Wake) && !closed(Use::Messages) {
                    found.push((agent, by));
                }
            }
        }
        found
    }

    #[test]
    fn a_rule_closes_waking_alone_only_where_it_is_a_way_in_of_its_own() {
        assert_eq!(wake_rules_that_do_not_fit(Access::BUILT_IN), []);
        assert_eq!(wake_rules_that_do_not_fit(Access::OPEN), []);
        const fn rule(agent: &'static str, uses: &'static [Use]) -> Closed {
            Closed {
                agent,
                uses,
                by: &[By::Remote],
                basis: Basis::Unclear,
                opened_by: &[],
                policy: "",
                about: None,
                checked: "",
            }
        }
        macro_rules! of {
            ($agent:literal, $($what:ident),+) => {{
                static RULES: [Closed; 1] = [rule($agent, &[$(Use::$what),+])];
                wake_rules_that_do_not_fit(Access::of(&RULES))
            }};
        }
        // With a way of its own: Kimi Code's ACP server, Qoder CLI's hook.
        assert_eq!(of!("kimi", Wake), []);
        assert_eq!(of!("qoder", Wake), []);
        assert_eq!(of!("qoder-cn", Wake), []);
        // Without one: QoderWork has no such hook, TRAE only its stop hook,
        // and one way does both in Pi and Codex. Grok Bot takes no messages.
        for (found, agent) in [
            (of!("qoder-work", Wake), "qoder-work"),
            (of!("trae-cn", Wake), "trae-cn"),
            (of!("pi", Wake), "pi"),
            (of!("codex", Wake), "codex"),
            (of!("grok-bot", Wake, Starts), "grok-bot"),
        ] {
            assert_eq!(found, [(agent, By::Remote)]);
        }
        // Closing messages closes waking too, which fits any client.
        assert_eq!(of!("trae", Messages), []);
        assert_eq!(of!("pi", Messages, Wake), []);
    }

    /// The table says what `wakes_idle` worked out from the agents' hooks.
    #[test]
    fn the_same_clients_wake_an_idle_session_as_before() {
        let before = |id: &str| {
            Provider::parse(id).is_some_and(Provider::uses_observer)
                || agent_hud_agents::hooks::hooks_by_id(id).is_some_and(|h| h.rewake.is_some())
        };
        let agents = agent_hud_agents::ALL.iter().map(|agent| agent.id);
        let split = agent_hud_agents::split::all().flatten();
        let mut waking = Vec::new();
        for id in agents
            .chain(split.map(|client| client.id))
            .chain(["nobody"])
        {
            assert_eq!(wakes_idle(id), before(id), "{id}");
            if wakes_idle(id) && !waking.contains(&id) {
                waking.push(id);
            }
        }
        waking.sort();
        assert_eq!(waking, ["opencode", "pi", "qoder", "qoder-cn"]);
    }
}
