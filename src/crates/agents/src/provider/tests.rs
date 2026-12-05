//! The table held to this crate's own tables (`Agent`, `split`, `ACCOUNTS`,
//! `access::route`), and the routes the owner asked for. Platform's and
//! messaging's `provider_pins` hold it to theirs.
use super::quota::{From, Quota, Window, WindowKind};
use super::route::{Passed, Way};
use super::table::ALL;
use super::*;
use crate::access::route::ROUTES;
use crate::account::QuotaReading;
use serde_json::json;

fn provider(id: &str) -> &'static Provider {
    by_id(id).unwrap_or_else(|| panic!("{id}"))
}
fn hooks(provider: &Provider) -> Vec<&'static Channel> {
    let all = provider.channels().into_iter().map(|(_, channel)| channel);
    all.filter(|channel| channel.means == Means::Hooks).collect()
}
fn has(provider: &Provider, means: Means) -> bool {
    provider.channels().iter().any(|(_, c)| c.means == means)
}

// ---- The table against the tables of this crate ----------------------

#[test]
fn every_agent_is_a_provider_in_the_same_order() {
    let agents = crate::ALL.iter().map(|agent| (agent.id, agent.name));
    let providers = ALL.iter().map(|provider| (provider.id, provider.name));
    assert_eq!(agents.collect::<Vec<_>>(), providers.collect::<Vec<_>>());
}

/// A provider's clients carry the ids Settings lists today: an agent split
/// into clients has exactly those, any other its own id.
#[test]
fn clients_are_the_ones_settings_lists() {
    for provider in ALL {
        let mut ids: Vec<_> = provider.clients.iter().map(|client| client.id).collect();
        ids.dedup();
        let mut listed = crate::split::ids(provider.id);
        if crate::split::family(provider.id).is_empty() {
            // One row today, whatever clients it has; none for a plan.
            ids.dedup();
            assert!(ids.is_empty() || ids == listed, "{}", provider.id);
            continue;
        }
        ids.sort_unstable();
        listed.sort_unstable();
        assert_eq!(ids, listed, "{}", provider.id);
        for client in provider.clients {
            let split = crate::split::family(provider.id)
                .iter()
                .find(|split| split.id == client.id);
            assert_eq!(split.map(|split| split.name), Some(client.name));
        }
    }
}

#[test]
fn channels_say_what_the_descriptors_say() {
    for (agent, provider) in crate::ALL.iter().zip(ALL) {
        let id = agent.id;
        let hooks = hooks(provider);
        // DeepSeek Harness has a descriptor and no hook that is launched.
        let launched = agent.hooks.is_some_and(|hooks| {
            [Os::MacOs, Os::Windows, Os::Linux]
                .iter()
                .any(|os| hooks.launch.on(*os).value().is_some())
        });
        assert_eq!(!hooks.is_empty(), launched, "{id} hooks");
        assert_eq!(has(provider, Means::Files), agent.sessions, "{id} files");
        assert_eq!(provider.can(Can::Read), agent.sessions, "{id} reads");
        assert_eq!(has(provider, Means::Observer), agent.observer.is_some(), "{id} observer");
        assert_eq!(has(provider, Means::Acp), agent.acp.is_some(), "{id} acp");
        let Some(described) = agent.hooks.filter(|_| launched) else {
            continue;
        };
        let any = |can| hooks.iter().any(|channel| channel.can(can));
        assert_eq!(any(Can::Answer), described.permission.is_some(), "{id} asks");
        assert_eq!(any(Can::Idle), described.rewake.is_some(), "{id} rewake");
        // A stop hook hands a message over only where there is one.
        assert!(!any(Can::TurnEnd) || described.completion.is_some(), "{id}");
        for os in [Os::MacOs, Os::Windows, Os::Linux] {
            let launches = described.launch.on(os).value().is_some();
            for channel in &hooks {
                assert_eq!(channel.runs_on(os), launches, "{id} hooks on {os:?}");
            }
        }
    }
}

/// Each route the person turns on by hand is some channel's need, and no
/// channel needs another. One route may open several channels: `agy`'s
/// opens its server and a run of it.
#[test]
fn every_route_is_a_channels_need() {
    let mut needed = Vec::new();
    for provider in ALL {
        for (_, channel) in provider.channels() {
            if let Some(route) = channel.allowed_by() {
                assert_eq!(route.agent, provider.id);
                needed.push((route.agent, route.id));
            }
        }
    }
    let mut routes: Vec<_> = ROUTES.iter().map(|route| (route.agent, route.id)).collect();
    needed.sort_unstable();
    needed.dedup();
    routes.sort_unstable();
    assert_eq!(needed, routes);
}

/// What is described and not in use: Codex's own server, and Kimi's ACP
/// server, which KAP stands before.
#[test]
fn two_channels_are_defined_and_not_in_use() {
    let mut defined = Vec::new();
    for provider in ALL {
        for (client, channel) in provider.channels() {
            if !channel.live() {
                defined.push((provider.id, client.kind, channel.means));
            }
        }
    }
    assert_eq!(
        defined,
        [
            ("codex", Kind::Cli, Means::OwnServer),
            ("kimi", Kind::Cli, Means::Acp),
        ]
    );
}

/// Every account reader is one provider's quota, but the relays', which
/// are read for whichever clients send their calls through them.
#[test]
fn every_account_reader_is_one_providers_quota() {
    let mut readers = Vec::new();
    for provider in ALL {
        let quota: Option<&Quota> = provider.quota;
        for reader in quota.map_or(&[][..], |quota| quota.readers) {
            assert_eq!(*reader, provider.id);
            assert!(!quota.unwrap().sources.is_empty());
            readers.push(*reader);
        }
    }
    let mut accounts: Vec<_> = crate::ACCOUNTS.iter().map(|account| account.id).collect();
    accounts.retain(|id| *id != crate::relays::PROVIDER.id);
    readers.sort_unstable();
    accounts.sort_unstable();
    assert_eq!(readers, accounts);
    // A source that is a client's names a client the provider has.
    for provider in ALL {
        for source in provider.quota.map_or(&[][..], |quota| quota.sources) {
            if let From::Client(kind) = source.from {
                assert!(provider.client(kind).is_some(), "{}", provider.id);
            }
        }
    }
}

// ---- Routes ------------------------------------------------------------

/// Everything in use is ready but what `down` names.
fn all_but<'a>(down: &'a [(Means, Now)]) -> impl Fn(&Client, &Channel) -> Now + 'a {
    move |_, channel| {
        let found = down.iter().find(|(means, _)| *means == channel.means);
        found.map_or(Now::Ready, |(_, now)| *now)
    }
}
fn way(client: Kind, channel: Means) -> Option<Way> {
    Some(Way { client, channel })
}
const SEND: &[Can] = &[Can::Idle];

/// Codex's fallback as its delivery runs it (`delivery::codex::unix`): the
/// desktop app that has the thread, a terminal that has it loaded, the
/// shared daemon's queue, a short-lived app-server.
#[test]
fn codex_falls_back_in_the_order_its_delivery_does() {
    let codex = provider("codex");
    use Means::*;
    let absent = |means: &[Means]| means.iter().map(|m| (*m, Now::Absent)).collect::<Vec<_>>();
    for (down, took, reason) in [
        (absent(&[]), DesktopApp, Reason::First),
        (absent(&[DesktopApp]), Terminal, Reason::FellBack),
        (absent(&[DesktopApp, Terminal]), Daemon, Reason::FellBack),
        (absent(&[DesktopApp, Terminal, Daemon]), Queue, Reason::FellBack),
    ] {
        // A thread whose client is not known, as its delivery takes it.
        let receipt = route(codex, Preference::Smart, SEND, None, &all_but(&down));
        assert_eq!(receipt.took.map(|way| way.channel), Some(took));
        assert_eq!(receipt.reason, reason);
        assert_eq!(receipt.degraded, !down.is_empty());
        let passed: Vec<_> = receipt.passed.iter().map(|p| p.way.channel).collect();
        assert_eq!(passed, down.iter().map(|(m, _)| *m).collect::<Vec<_>>());
    }
    // On Windows the daemon and the terminal are not there: the app's pipe,
    // then the queue.
    let windows = |_: &Client, channel: &Channel| {
        route::unmet(channel, Os::Windows, &|_| true, None).unwrap_or(match channel.means {
            DesktopApp => Now::Absent,
            _ => Now::Ready,
        })
    };
    let receipt = route(codex, Preference::Smart, SEND, None, &windows);
    assert_eq!(receipt.took, way(Kind::Cli, Queue));
    let why: Vec<_> = receipt.passed.iter().map(|p| p.why).collect();
    assert_eq!(why, [Now::Absent, Now::OtherOs, Now::OtherOs]);
    // A steer has nowhere to go but the app or a terminal, and a model only
    // a terminal. The server of Agent HUD's own is named and never taken.
    let none = absent(&[DesktopApp, Terminal]);
    let receipt = route(codex, Preference::Smart, &[Can::Steer], None, &all_but(&none));
    assert_eq!((receipt.took, receipt.reason), (None, Reason::NothingReady));
    assert_eq!(receipt.passed.last().map(|p| p.why), Some(Now::NotEnabled));
    let receipt = route(codex, Preference::Smart, &[Can::Idle, Can::Model], None, &all_but(&[]));
    assert_eq!(receipt.took, way(Kind::Cli, Terminal));
}

/// A session follows the client it belongs to; the other one stands in
/// only over sessions they share, and the receipt says so.
#[test]
fn a_session_follows_its_client() {
    let codex = provider("codex");
    use Means::*;
    // A command line's thread starts with the command line's channels.
    let receipt = route(codex, Preference::Smart, SEND, Some(Kind::Cli), &all_but(&[]));
    assert_eq!((receipt.took, receipt.reason), (way(Kind::Cli, Terminal), Reason::First));
    // With none of them ready, the desktop app stands in: one store.
    let down = [(Terminal, Now::Absent), (Daemon, Now::Absent), (Queue, Now::Absent)];
    let receipt = route(codex, Preference::Smart, SEND, Some(Kind::Cli), &all_but(&down));
    assert_eq!(receipt.took, way(Kind::Desktop, DesktopApp));
    assert_eq!(receipt.reason, Reason::StoodIn);
    // Its own server is named among those passed, as not in use.
    assert!(receipt.degraded && receipt.passed.len() == 4);
    // A channel both have is the session's own client's: nobody stood in.
    let claude = provider("claude");
    let receipt = route(claude, Preference::Smart, SEND, Some(Kind::Desktop), &all_but(&[]));
    assert_eq!((receipt.took, receipt.reason), (way(Kind::Desktop, Plugin), Reason::First));
    // Qoder's clients keep their sessions apart: the command line's hook
    // that waits in a session is no way into one of the IDE's.
    let qoder = provider("qoder");
    let receipt = route(qoder, Preference::Smart, SEND, Some(Kind::Ide), &all_but(&[]));
    assert_eq!((receipt.took, receipt.reason), (None, Reason::CannotDo));
    let receipt = route(qoder, Preference::Smart, SEND, Some(Kind::Cli), &all_but(&[]));
    assert_eq!(receipt.took, way(Kind::Cli, Hooks));
    // `agy acp` is the command line's first channel, for the sessions
    // Agent HUD started through it: another `agy`'s session is none of its.
    let antigravity = provider("antigravity");
    let receipt = route_own(antigravity, Preference::Smart, SEND, Some(Kind::Cli), &all_but(&[]));
    assert_eq!((receipt.took, receipt.reason), (way(Kind::Cli, Acp), Reason::First));
    let receipt = route(antigravity, Preference::Smart, SEND, Some(Kind::Cli), &all_but(&[]));
    assert_eq!((receipt.took, receipt.reason), (way(Kind::Cli, LanguageServer), Reason::FellBack));
    assert_eq!(receipt.passed, [Passed { way: Way { client: Kind::Cli, channel: Acp }, why: Now::NotOurs }]);
    // With no other way, that is the reason it does not go.
    let receipt = route(antigravity, Preference::Smart, SEND, Some(Kind::Cli), &all_but(&[(LanguageServer, Now::NotAllowed)]));
    assert_eq!((receipt.took, receipt.reason), (None, Reason::NotAllowed));
    let receipt = route(antigravity, Preference::Smart, &[Can::Answer], Some(Kind::Cli), &all_but(&[(LanguageServer, Now::Absent)]));
    assert_eq!(receipt.took, None);
}

/// A channel two clients share is asked of each of them: one whose client
/// is not here does not close it for the other.
#[test]
fn a_shared_channel_is_asked_of_each_client() {
    use Means::*;
    let only = |here: Kind| {
        move |client: &Client, _: &Channel| if client.kind == here { Now::Ready } else { Now::Absent }
    };
    for id in ["claude", "deepseek", "kimi"] {
        let receipt = route(provider(id), Preference::Smart, SEND, None, &only(Kind::Cli));
        assert_eq!(receipt.took.map(|way| way.client), Some(Kind::Cli), "{id}");
        assert_eq!(receipt.reason, Reason::FellBack, "{id}");
        // The channel is named once among those passed, for the app.
        assert_eq!(receipt.passed.len(), 1, "{id}");
    }
    let receipt = route(provider("claude"), Preference::Smart, SEND, None, &only(Kind::Cli));
    assert_eq!(receipt.took, way(Kind::Cli, Plugin));
    assert_eq!(receipt.passed, [Passed { way: Way { client: Kind::Desktop, channel: Plugin }, why: Now::Absent }]);
}

/// A session nobody can place goes only where every client it may belong
/// to takes it: Qoder's command line wakes an idle session and its IDE does
/// not, so a message for an idle one is not sent on a guess.
#[test]
fn a_session_nobody_can_place_is_not_sent_on_a_guess() {
    let ready = |_: &Client, _: &Channel| Now::Ready;
    let qoder = provider("qoder");
    let receipt = route(qoder, Preference::Smart, &[Can::Idle], None, &ready);
    assert_eq!((receipt.took, receipt.reason), (None, Reason::OwnerUnknown));
    let receipt = route(qoder, Preference::Smart, &[Can::Idle], Some(Kind::Cli), &ready);
    assert_eq!(receipt.took, way(Kind::Cli, Means::Hooks));
    // Both hand a message over when a turn ends, so that goes.
    let receipt = route(qoder, Preference::Smart, &[Can::TurnEnd], None, &ready);
    assert!(receipt.reason.went());
    // Clients that share their sessions need no owner.
    let receipt = route(provider("codex"), Preference::Smart, &[Can::Steer], None, &ready);
    assert!(receipt.reason.went());
}

/// The language server is passed over until the person turns its route on,
/// and the receipt says that is why.
#[test]
fn antigravitys_language_server_waits_to_be_allowed() {
    let antigravity = provider("antigravity");
    let with = |on: &'static [&'static str], version: Option<&'static str>| {
        move |_: &Client, channel: &Channel| {
            route::unmet(channel, Os::MacOs, &|route| on.contains(&route.id), version)
                .unwrap_or(Now::Ready)
        }
    };
    let allowed = |on| with(on, None);
    use Means::*;
    // A session in the app: only the language server reaches it.
    let receipt = route(antigravity, Preference::Smart, SEND, Some(Kind::Desktop), &allowed(&[]));
    assert_eq!((receipt.took, receipt.reason), (None, Reason::NotAllowed));
    assert_eq!(receipt.words, Reason::NotAllowed.words());
    assert_eq!(receipt.passed[0].why, Now::NotAllowed);
    let receipt = route(antigravity, Preference::Smart, SEND, Some(Kind::Ide), &allowed(&["languageServer"]));
    assert_eq!((receipt.took, receipt.reason), (way(Kind::Ide, LanguageServer), Reason::First));
    // A new session goes by Antigravity's own order, its command line
    // first: `agy acp` where that route is on and the server new enough.
    let receipt = route(antigravity, Preference::Smart, &[Can::Start], None, &with(&["agy"], Some("1.5.24")));
    assert_eq!((receipt.took, receipt.reason), (way(Kind::Cli, Acp), Reason::First));
    assert!(receipt.passed.is_empty());
    // An older one, or one whose version is not known, leaves a run of it.
    // The receipt names what was passed over, each once.
    let receipt = route(antigravity, Preference::Smart, &[Can::Start], None, &with(&["agy"], Some("1.5.10")));
    assert_eq!((receipt.took, receipt.reason), (way(Kind::Cli, Run), Reason::FellBack));
    assert!(receipt.degraded);
    let passed: Vec<_> = receipt.passed.iter().map(|p| (p.way.channel, p.why)).collect();
    assert_eq!(passed, [(Acp, Now::TooOld), (LanguageServer, Now::NotAllowed)]);
    // With both turned on, `agy acp` still starts it: the language server
    // is for the sessions the apps already have.
    let both = with(&["agy", "languageServer"], Some("1.5.24"));
    let receipt = route(antigravity, Preference::Smart, &[Can::Start], None, &both);
    assert_eq!(receipt.took, way(Kind::Cli, Acp));
    let receipt = route(antigravity, Preference::Smart, SEND, Some(Kind::Desktop), &both);
    assert_eq!(receipt.took, way(Kind::Desktop, LanguageServer));
    // A preference for the desktop side leaves the command line out.
    let receipt = route(antigravity, Preference::DesktopOnly, &[Can::Start], None, &both);
    assert_eq!(receipt.took, way(Kind::Desktop, LanguageServer));
    // With neither route on, nothing starts one, and that is the reason.
    let receipt = route(antigravity, Preference::Smart, &[Can::Start], None, &allowed(&[]));
    assert_eq!((receipt.took, receipt.reason), (None, Reason::NotAllowed));
}

/// A preference for one side leaves the other's clients out: a session of
/// theirs is refused with that reason, and a new one starts on the side
/// that is left.
#[test]
fn a_preference_for_one_side_leaves_the_other_out() {
    let ready = all_but(&[]);
    for id in ["codex", "claude", "antigravity", "kimi"] {
        let receipt = route(provider(id), Preference::CliOnly, SEND, Some(Kind::Desktop), &ready);
        assert_eq!((receipt.took, receipt.reason), (None, Reason::OwnerLeftOut), "{id}");
        assert_eq!(receipt.preference, Preference::CliOnly);
        assert!(!receipt.degraded && receipt.passed.is_empty());
    }
    // An IDE counts with the desktop apps.
    let antigravity = provider("antigravity");
    let receipt = route(antigravity, Preference::CliOnly, SEND, Some(Kind::Ide), &ready);
    assert_eq!(receipt.reason, Reason::OwnerLeftOut);
    let receipt = route(antigravity, Preference::DesktopOnly, SEND, Some(Kind::Ide), &ready);
    assert_eq!(receipt.took, way(Kind::Ide, Means::LanguageServer));
    // A new session.
    let codex = provider("codex");
    let receipt = route(codex, Preference::Smart, &[Can::Start], None, &ready);
    assert_eq!(receipt.took, way(Kind::Desktop, Means::DesktopApp));
    let receipt = route(codex, Preference::CliOnly, &[Can::Start], None, &ready);
    assert_eq!((receipt.took, receipt.reason), (way(Kind::Cli, Means::Daemon), Reason::First));
    // Only a command line starts a Pi session.
    let receipt = route(provider("pi"), Preference::DesktopOnly, &[Can::Start], None, &ready);
    assert_eq!((receipt.took, receipt.reason), (None, Reason::SideLeftOut));
    // Nothing of Cursor's starts one at all.
    let receipt = route(provider("cursor"), Preference::Smart, &[Can::Start], None, &ready);
    assert_eq!((receipt.took, receipt.reason), (None, Reason::CannotDo));
}

// ---- Standing, quota and what is read from elsewhere --------------------

#[test]
fn a_provider_stands_by_what_agent_hud_can_do_with_it() {
    use install::{Install, Source};
    // The record's line for a provider's client of a kind, found.
    let found = |id: &str, kind| Install::here(provider(id).client(kind).unwrap().id, kind);
    let on = |routes: &'static [&'static str]| move |route: &Route| routes.contains(&route.id);
    let stands = |id, found: &[Install], os, quota| {
        standing(provider(id), found, os, &on(&[]), Preference::Smart, quota)
    };
    let cli = [found("claude", Kind::Cli)];
    assert_eq!(stands("claude", &cli, Os::MacOs, true), Standing::Talks);
    assert_eq!(stands("claude", &cli, Os::MacOs, false), Standing::Talks);
    // No client installed, and its quota still read.
    assert_eq!(stands("claude", &[], Os::MacOs, true), Standing::QuotaOnly);
    assert_eq!(stands("claude", &[], Os::MacOs, false), Standing::Unconnected);
    // A plan with no client; a client Agent HUD only reads.
    assert_eq!(stands("minimax", &[], Os::MacOs, true), Standing::QuotaOnly);
    let grok = [found("grok-cli", Kind::Cli)];
    assert_eq!(stands("grok-cli", &grok, Os::MacOs, true), Standing::QuotaOnly);
    // Its stop hook is not launched on Windows.
    let cursor = [found("cursor", Kind::Ide)];
    assert_eq!(stands("cursor", &cursor, Os::MacOs, true), Standing::Talks);
    assert_eq!(stands("cursor", &cursor, Os::Windows, true), Standing::QuotaOnly);
    // Antigravity talks only once the language server's route is on.
    let app = [found("antigravity", Kind::Desktop)];
    let antigravity = provider("antigravity");
    let with = |routes| standing(antigravity, &app, Os::MacOs, &on(routes), Preference::Smart, true);
    assert_eq!(with(&[]), Standing::QuotaOnly);
    assert_eq!(with(&["agy"]), Standing::QuotaOnly);
    assert_eq!(with(&["languageServer"]), Standing::Talks);
    // An extension's command line is the provider's command line, and so is
    // the copy a desktop app carries: the record says where each is from.
    for source in [Source::Extension, Source::App, Source::Manual] {
        let carried = [Install { source: Some(source), ..found("codex", Kind::Cli) }];
        assert_eq!(stands("codex", &carried, Os::MacOs, false), Standing::Talks);
    }
    // A line that was looked for and not found is no installation.
    let missing = [Install { found: false, ..found("codex", Kind::Cli) }];
    assert_eq!(stands("codex", &missing, Os::MacOs, false), Standing::Unconnected);
    // A client the person's preference leaves out is not one to talk to.
    let only = |preference| standing(provider("claude"), &cli, Os::MacOs, &on(&[]), preference, true);
    assert_eq!(only(Preference::CliOnly), Standing::Talks);
    assert_eq!(only(Preference::DesktopOnly), Standing::QuotaOnly);
}

#[test]
fn a_quota_is_read_from_its_sources_in_order() {
    let claude = provider("claude").quota.unwrap();
    let from = |level, preference| {
        let sources = claude.sources_for(level, preference);
        sources.map(|source| source.from).collect::<Vec<_>>()
    };
    let (cli, desktop) = (From::Client(Kind::Cli), From::Client(Kind::Desktop));
    assert_eq!(from(QuotaReading::Full, Preference::Smart), [cli, desktop]);
    assert_eq!(from(QuotaReading::Official, Preference::Smart), [cli]);
    // What any of its clients has stays, whichever side is left out.
    let codex = provider("codex").quota.unwrap();
    let left: Vec<_> = codex.sources_for(QuotaReading::Full, Preference::DesktopOnly).map(|source| source.from).collect();
    assert_eq!(left, [From::Clients, From::Credentials]);
    assert_eq!(from(QuotaReading::Full, Preference::DesktopOnly), [desktop]);
    assert_eq!(from(QuotaReading::Off, Preference::Smart), []);
    // A key the person gave is no client's, so no preference leaves it out.
    let glm = provider("glm").quota.unwrap();
    assert_eq!(glm.sources_for(QuotaReading::Full, Preference::CliOnly).count(), 2);
}

#[test]
fn a_window_is_read_from_a_readers_row() {
    let row = json!({"id":"acct:five_hour","name":"5-hour limit","usedPercent":41.5,
        "resetAt":"2026-12-05T18:00:00Z","windowDurationSeconds":18000});
    let window = Window::of_row(&row).unwrap();
    assert_eq!(window.kind, WindowKind::FiveHours);
    assert_eq!((window.seconds, window.used_percent), (Some(18000), Some(41.5)));
    for (seconds, kind) in [
        (json!(604_800.0), WindowKind::Week),
        (json!(2_592_000), WindowKind::Month),
        (json!(86_400), WindowKind::Other),
        (json!(null), WindowKind::Other),
    ] {
        let row = json!({"id":"a:b","windowDurationSeconds":seconds});
        assert_eq!(Window::of_row(&row).unwrap().kind, kind);
    }
    assert!(Window::of_row(&json!({"name":"no id"})).is_none());
}

/// What this build does not know reads as the weakest it has.
#[test]
fn an_unknown_value_reads_as_the_weakest() {
    let cans: Cans = serde_json::from_value(json!(["steer", "teleport", 7, "turnEnd"])).unwrap();
    assert_eq!(cans.0, [Can::Steer, Can::TurnEnd]);
    let read = |value| serde_json::from_value::<Standing>(value).unwrap();
    assert_eq!(read(json!("talks")), Standing::Talks);
    assert_eq!(read(json!("somethingNewer")), Standing::Unconnected);
    let read = |value| serde_json::from_value::<Preference>(value).unwrap();
    assert_eq!(read(json!("cliOnly")), Preference::CliOnly);
    assert_eq!(read(json!("fastest")), Preference::Smart);
    let read = |value| serde_json::from_value::<WindowKind>(value).unwrap();
    assert_eq!(read(json!("fortnight")), WindowKind::Other);
    assert!(install::at_least("1.5.21", "1.5.17") && !install::at_least("1.5", "1.5.17"));
}

/// Each provider's own order for a new session: the side it names first.
/// Only Antigravity puts its command line before its apps.
#[test]
fn only_antigravity_starts_with_its_command_line() {
    let cli_first: Vec<_> = ALL
        .iter()
        .filter(|provider| provider.smart == super::Side::Cli)
        .map(|provider| provider.id)
        .collect();
    assert_eq!(cli_first, ["antigravity"]);
}

/// The whole table, channel by channel, as text: which client has which
/// channel, what each does, what it needs, whether it is in use and whether
/// it serves only Agent HUD's own sessions; then where each quota is read
/// from. A change to any of them shows here as a changed line, to be read
/// against what delivery really does before the text is brought up to date
/// (`PROVIDER_TABLE=write cargo test -p agent-hud-agents the_table_reads`).
#[test]
fn the_table_reads_as_it_was_last_checked() {
    let mut text = String::new();
    for provider in ALL {
        text += &format!("{} smart={:?} sessions={:?}\n", provider.id, provider.smart, provider.sessions);
        for client in provider.clients {
            for channel in client.channels {
                let cans: Vec<_> = channel.can.iter().map(|can| format!("{can:?}")).collect();
                let needs: Vec<_> = channel.needs.iter().map(|need| match need {
                    Needs::Allowed(route) => format!("allowed:{}", route.id),
                    Needs::Version(least) => format!("version:{least}"),
                    Needs::Os(systems) => format!("os:{systems:?}"),
                }).collect();
                let built = if channel.live() { "live" } else { "defined" };
                let own = if channel.own { " own" } else { "" };
                text += &format!(
                    "  {:?} {} {} [{}] needs[{}] {built}{own}\n",
                    client.kind, client.id, channel.means.id(), cans.join(","), needs.join(",")
                );
            }
        }
        for source in provider.quota.iter().flat_map(|quota| quota.sources) {
            text += &format!("  quota {:?} {:?} {:?}: {}\n", source.from, source.fetch, source.level, source.what);
        }
    }
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/src/provider/table.golden.txt");
    if std::env::var("PROVIDER_TABLE").as_deref() == Ok("write") {
        std::fs::write(path, &text).unwrap();
    }
    let kept = std::fs::read_to_string(path).unwrap_or_default();
    for (line, (now, then)) in text.lines().zip(kept.lines()).enumerate() {
        assert_eq!(now, then, "line {}", line + 1);
    }
    assert_eq!(text.lines().count(), kept.lines().count());
}

/// A channel that drives a client's ACP server is in use only for a client
/// with an ACP definition (`Agent::acp`), and Antigravity's is: its needs
/// are that definition's own oldest version and its route.
#[test]
fn an_acp_channel_in_use_has_an_acp_definition_behind_it() {
    for provider in ALL {
        for (_, channel) in provider.channels() {
            if channel.means != Means::Acp {
                continue;
            }
            let acp = crate::by_id(provider.id).and_then(|agent| agent.acp);
            assert!(acp.is_some(), "{}", provider.id);
            if channel.live() {
                let oldest = channel.needs.iter().find_map(|need| match need {
                    Needs::Version(least) => Some(*least),
                    _ => None,
                });
                assert_eq!(oldest, acp.and_then(|acp| acp.oldest), "{}", provider.id);
                assert!(channel.own && channel.allowed_by().is_some(), "{}", provider.id);
            }
        }
    }
    let live = |id: &str| provider(id).channels().iter().any(|(_, c)| c.means == Means::Acp && c.live());
    assert!(live("antigravity") && !live("kimi"));
}

/// Where a reader is split into ways the person can choose between
/// (`account::ways`), the table's sources are those ways, one for one and
/// in their order: whose each is, who asks, and the level that allows it.
#[test]
fn a_quotas_sources_are_its_readers_ways() {
    use crate::account::ways::Kind as Way;
    use super::quota::Fetch;
    let mut split = Vec::new();
    for account in crate::ACCOUNTS.iter().filter(|account| !account.ways.is_empty()) {
        let provider = provider(account.id);
        let sources = provider.quota.unwrap().sources;
        let ways = account.ways;
        assert_eq!(sources.len(), ways.len(), "{}", account.id);
        for (source, way) in sources.iter().zip(ways) {
            let fetch = match way.kind {
                Way::ClientAsks => Fetch::ClientAsks,
                Way::ClientRecord => Fetch::Record,
                _ => Fetch::WeAsk,
            };
            // A way of one of the provider's own clients is that client's;
            // one of no client is any of theirs; another program's file is
            // a credentials file.
            let own = way.client.and_then(|id| provider.clients.iter().find(|one| one.id == id));
            let from = match (own, way.client) {
                (Some(client), _) => From::Client(client.kind),
                (None, None) => From::Clients,
                (None, Some(_)) => From::Credentials,
            };
            let named = format!("{} {}", account.id, way.id);
            assert_eq!((source.from, source.fetch, source.level), (from, fetch, way.level), "{named}");
        }
        split.push(account.id);
    }
    assert_eq!(split, ["claude", "codex", "antigravity"]);
}
