use super::*;
use agent_hud_agents::brand::{self, Choice, Kind, Means, Reason};

fn found(id: &str, kind: Kind) -> Install {
    Install::here(id, kind)
}

fn here<'a>(record: &'a [Install]) -> Here<'a> {
    Here {
        os: Os::MacOs,
        record,
        on: &|_| false,
        known: &|_| false,
        chosen: &|_| brand::Choice::Smart,
    }
}

#[test]
fn grok_settings_join_build_and_cli_without_sharing_sessions_or_the_bot() {
    let record = [
        found("cursor", Kind::Ide),
        found("grok-build", Kind::Ide),
        found("grok-cli", Kind::Cli),
        found("grok-bot", Kind::Desktop),
    ];
    let rows = rows::rows(&here(&record), &|_, _| true);
    let row = |name| rows.iter().find(|r| r.name == name).unwrap();
    let order: Vec<_> = rows.iter().map(|brand| brand.id).collect();
    assert!(order
        .windows(4)
        .any(|group| group == ["deepseek", "grok-cli", "grok-bot", "kimi"]));
    let grok = row("Grok");
    assert_eq!(grok.id, "grok-cli");
    assert_eq!(
        grok.engines
            .iter()
            .map(|e| (e.id, e.name, e.here))
            .collect::<Vec<_>>(),
        [
            ("grok-build", "Grok Build", true),
            ("grok-cli", "Grok CLI", true)
        ]
    );
    assert_eq!(
        grok.engine_choices,
        [Choice::Smart, Choice::Ide, Choice::Cli]
    );
    assert_eq!(grok.engines[0].source, "cursor");
    assert_eq!(grok.engines[1].source, "grok-cli");
    assert_eq!(grok.quota, ["grok-cli", "cursor"]);
    assert!(!rows.iter().any(|r| r.id == "cursor"));
    let legacy = rows::rows(&here(&[found("cursor", Kind::Ide)]), &|_, _| true);
    let cursor = legacy.iter().find(|row| row.id == "cursor").unwrap();
    let messages = cursor.agents.as_ref().unwrap();
    assert_eq!(grok.switches.len(), 1);
    assert_eq!(grok.switches[0].id, messages.id);
    assert_eq!(grok.switches[0].on, messages.on);
    assert!(grok.switches[0].name.contains("Grok Build"));
    assert_ne!(grok.switches[0].line, messages.line);
    assert!(grok.agents.is_none());
    assert_eq!(cursor.engines.len(), 1);
    assert_eq!(cursor.engines[0].id, "cursor");
    assert_eq!(row("Grok Bot").engines.len(), 1);
    assert_eq!(row("Grok Bot").quota, ["grok-bot"]);
    let how = |engine, can, ours| {
        grok.abilities
            .iter()
            .find(|a| a.engine == engine && a.can == can && a.ours == ours)
            .and_then(|a| a.receipt.means)
    };
    assert_eq!(how(None, Can::Start, true), Some(Means::Acp));
    assert_eq!(
        how(Some("grok-build"), Can::TurnEnd, false),
        Some(Means::AgentHost)
    );
    assert_eq!(how(Some("grok-build"), Can::Steer, false), None);
    assert_eq!(how(Some("grok-cli"), Can::Steer, true), Some(Means::Acp));
    assert_eq!(
        how(Some("grok-cli"), Can::TurnEnd, false),
        Some(Means::Hooks)
    );
}

#[test]
fn grok_single_engine_starts_only_through_its_own_service() {
    for (id, kind) in [("grok-cli", Kind::Cli), ("grok-build", Kind::Ide)] {
        let rows = rows::rows(&here(&[found(id, kind)]), &|_, _| true);
        let row = rows.iter().find(|r| r.id == "grok-cli").unwrap();
        assert!(row.here);
        assert_eq!(row.switches.is_empty(), kind == Kind::Cli);
        assert_eq!(row.engines.iter().filter(|engine| engine.here).count(), 1);
        let starts = row.abilities.iter().find(|a| a.can == Can::Start).unwrap();
        assert_eq!(
            starts.receipt.means,
            Some(if kind == Kind::Cli {
                Means::Acp
            } else {
                Means::AgentHost
            })
        );
    }
}

/// Claude with only its command line here: a message goes through the
/// plugin, a new session is a run of `claude`, and a request is answered by
/// its hooks.
#[test]
fn claude_goes_by_its_plugin_its_command_line_and_its_hooks() {
    let claude = brand::by_id("claude").unwrap();
    let record = [found("claude", Kind::Cli)];
    let here = here(&record);
    let message = for_message(
        claude,
        &here,
        message_ask(&[Can::TurnEnd], Some("claude"), false),
        &|_, _| true,
    );
    assert_eq!(
        (message.means(), message.reason),
        (Some(Means::Plugin), Reason::First)
    );
    let start = for_start(claude, &here, true, &|_, _| true);
    assert_eq!(start.means(), Some(Means::Run));
    assert_eq!(start.took.map(|(engine, _)| engine.id), Some("claude"));
    assert_eq!(
        for_answer(claude, &here, Some("claude"), false).means(),
        Some(Means::Hooks)
    );
    // Nothing of it installed: nothing goes, and it says why.
    let nothing = for_start(
        claude,
        &Here {
            record: &[],
            ..here
        },
        false,
        &|_, _| true,
    );
    assert_eq!(
        (nothing.means(), nothing.reason),
        (None, Reason::NothingReady)
    );
    // The same plugin can steer or stop when the session reports support.
    let into_a_turn = |can| {
        let ask = message_ask(std::slice::from_ref(can), Some("claude"), false);
        for_message(claude, &here, ask, &|_, _| true)
    };
    assert_eq!(into_a_turn(&Can::Steer).means(), Some(Means::Plugin));
    assert_eq!(into_a_turn(&Can::Stop).means(), Some(Means::Plugin));
}

#[test]
fn a_desktop_session_goes_through_the_plugin_it_shares() {
    let claude = brand::by_id("claude").unwrap();
    let record = [found("claude-desktop", Kind::Desktop)];
    let here = here(&record);
    let ask = message_ask(&[Can::Idle], Some("claude-desktop"), false);
    assert_eq!(
        for_message(claude, &here, ask, &|_, _| true).means(),
        Some(Means::Plugin)
    );
    // Only the command line starts one, and it is not here.
    assert_eq!(
        for_start(claude, &here, false, &|_, _| true).reason,
        Reason::NothingReady
    );
}

#[test]
fn a_row_lists_each_engine_and_what_goes_which_way() {
    let record = [found("claude", Kind::Cli)];
    let rows = rows::rows(&here(&record), &|_, _| true);
    let claude = rows.iter().find(|row| row.id == "claude").unwrap();
    assert!(claude.here);
    let engines: Vec<_> = claude
        .engines
        .iter()
        .map(|engine| (engine.id, engine.here))
        .collect();
    assert_eq!(engines, [("claude-desktop", false), ("claude", true)]);
    let start = claude
        .abilities
        .iter()
        .find(|one| one.can == Can::Start)
        .unwrap();
    assert_eq!(start.receipt.means, Some(Means::Run));
    use agent_hud_agents::brand::Fitting::*;
    assert_eq!(claude.fittings, [Hooks, Plugin, Tools]);
}

#[test]
fn only_a_saved_true_turns_a_way_on_and_agents_go_by_their_own_rule() {
    static SWITCH: Switch = Switch {
        id: "test.way",
        name: String::new,
        line: String::new,
        source: None,
    };
    let none = serde_json::Value::Null;
    follow_switches(&serde_json::json!({"test.way": "yes", "other": true}));
    assert!(!switched_on(&SWITCH));
    assert!(agents_allowed("claude"));
    follow_switches(&serde_json::json!({"test.way": true, "claude.agents": false}));
    assert!(switched_on(&SWITCH) && !agents_allowed("claude"));
    follow_switches(&none);
    assert!(!switched_on(&SWITCH) && agents_allowed("claude"));
}

/// Antigravity with its language server off: a session Agent HUD started
/// with `agy acp` takes a message, one started elsewhere waits for the
/// switch, and the row says both.
#[test]
fn a_row_tells_agent_huds_own_sessions_from_the_rest() {
    let record = [found("antigravity-cli", Kind::Cli)];
    let rows = rows::rows(&here(&record), &|_, _| true);
    let row = rows.iter().find(|row| row.id == "antigravity").unwrap();
    let message = |ours| {
        let mut all = row.abilities.iter();
        let one = all
            .find(|one| one.can == Can::Idle && one.ours == ours)
            .unwrap();
        (one.receipt.means, one.receipt.reason)
    };
    assert_eq!(message(true), (Some(Means::Acp), Reason::First));
    assert_eq!(message(false), (None, Reason::Off));
    let start = row
        .abilities
        .iter()
        .find(|one| one.can == Can::Start)
        .unwrap();
    assert_eq!(start.receipt.means, Some(Means::Acp));
    assert_eq!(row.switches.len(), 1);
    assert!(!row.switches[0].on && row.agents.is_some());
}

/// Everything installed, every switch on, with the person's `choice`.
fn chosen_here<'a>(record: &'a [Install], choice: &'a dyn Fn(&Brand) -> Choice) -> Here<'a> {
    Here {
        os: Os::MacOs,
        record,
        on: &|_| true,
        known: &|_| false,
        chosen: choice,
    }
}

fn took(pick: &Pick) -> (Option<&'static str>, Option<Means>, Reason) {
    (
        pick.took.map(|(engine, _)| engine.id),
        pick.means(),
        pick.reason,
    )
}

/// Claude: smart goes by its order; the desktop app alone starts nothing and
/// says so with the choice named, and still answers and messages through
/// what it shares; the command line alone starts as smart does.
#[test]
fn claude_under_each_choice_of_engine() {
    let claude = brand::by_id("claude").unwrap();
    let record = [
        found("claude", Kind::Cli),
        found("claude-desktop", Kind::Desktop),
    ];
    let offered = brand::choice::offered(claude, Os::MacOs);
    assert_eq!(offered, [Choice::Smart, Choice::Desktop, Choice::Cli]);
    let smart = chosen_here(&record, &|_| Choice::Smart);
    let desktop = chosen_here(&record, &|_| Choice::Desktop);
    let cli = chosen_here(&record, &|_| Choice::Cli);
    let start = |here: &Here| for_start(claude, here, false, &|_, _| true);
    assert_eq!(
        took(&start(&smart)),
        (Some("claude"), Some(Means::Run), Reason::First)
    );
    assert_eq!(
        took(&start(&cli)),
        (Some("claude"), Some(Means::Run), Reason::First)
    );
    let refused = start(&desktop);
    assert_eq!(took(&refused), (None, None, Reason::ChosenCannot));
    assert_eq!(refused.chosen, Some(Kind::Desktop));
    assert_eq!(
        refused.receipt().words,
        "Only the desktop app is chosen for this agent in Settings, and it cannot do this."
    );
    // A command-line session, with the desktop app alone chosen: refused,
    // naming the choice. The plugin both engines load would run it in the
    // command line itself.
    let ask = message_ask(&[Can::Idle], Some("claude"), false);
    let other = for_message(claude, &desktop, ask, &|_, _| true);
    assert_eq!(took(&other), (None, None, Reason::NotChosen));
    assert_eq!(
        other.words(),
        "Only the desktop app is chosen for this agent in Settings, and this session belongs to another app of it."
    );
    // Its own engine's session goes as before; so do approvals.
    let ask = message_ask(&[Can::Idle], Some("claude-desktop"), false);
    assert_eq!(
        took(&for_message(claude, &desktop, ask, &|_, _| true)),
        (Some("claude-desktop"), Some(Means::Plugin), Reason::First)
    );
    assert_eq!(
        took(&for_answer(claude, &cli, Some("claude"), false)),
        (Some("claude"), Some(Means::Hooks), Reason::First)
    );
    assert_eq!(
        for_answer(claude, &cli, Some("claude-desktop"), false).reason,
        Reason::NotChosen
    );
    // Reading what sessions do is never governed by the choice.
    let status = message_ask(&[Can::Status], Some("claude"), false);
    assert_eq!(
        for_message(claude, &desktop, status, &|_, _| true).chosen,
        None
    );
}

/// Codex: a message goes into its queue through whichever engine is
/// chosen, its own copy of Codex; neither engine steers or stops a turn or
/// takes a model with a message.
#[test]
fn codex_under_each_choice_of_engine() {
    let codex = brand::by_id("codex").unwrap();
    let record = [
        found("codex", Kind::Cli),
        found("codex-desktop", Kind::Desktop),
    ];
    let desktop = chosen_here(&record, &|_| Choice::Desktop);
    let cli = chosen_here(&record, &|_| Choice::Cli);
    let smart = chosen_here(&record, &|_| Choice::Smart);
    let ask = |what| message_ask(what, None, false);
    let idle = [Can::Idle];
    for (here, engine) in [
        (&smart, "codex-desktop"),
        (&desktop, "codex-desktop"),
        (&cli, "codex"),
    ] {
        let (by, means, _) = took(&for_message(codex, here, ask(&idle), &|_, _| true));
        assert_eq!((by, means), (Some(engine), Some(Means::Queue)));
        for can in [[Can::Steer], [Can::Stop], [Can::Model]] {
            let refused = for_message(codex, here, message_ask(&can, None, false), &|_, _| true);
            assert_eq!(took(&refused).1, None, "{can:?}");
        }
    }
    let answer = for_answer(codex, &cli, Some("codex-desktop"), false);
    assert_eq!(
        answer.reason,
        Reason::NotChosen,
        "only the hooks both share answer"
    );
}

/// Antigravity: smart and the command line alone start with `agy acp`;
/// the desktop app alone starts through the language server, and while its
/// switch is off refuses rather than running `agy`. A session of the IDE
/// is not reached with the command line alone chosen, since each app keeps
/// its own.
#[test]
fn antigravity_under_each_choice_of_engine() {
    let antigravity = brand::by_id("antigravity").unwrap();
    let record = [
        found("antigravity-cli", Kind::Cli),
        found("antigravity", Kind::Desktop),
        found("antigravity-ide", Kind::Ide),
    ];
    assert_eq!(
        brand::choice::offered(antigravity, Os::MacOs),
        [Choice::Smart, Choice::Cli, Choice::Desktop, Choice::Ide]
    );
    let start = |choice: Choice, on: bool| {
        let chosen = move |_: &Brand| choice;
        let here = Here {
            on: if on { &|_| true } else { &|_| false },
            ..chosen_here(&record, &chosen)
        };
        took(&for_start(antigravity, &here, false, &|_, _| true))
    };
    assert_eq!(
        start(Choice::Smart, true),
        (Some("antigravity-cli"), Some(Means::Acp), Reason::First)
    );
    assert_eq!(start(Choice::Cli, true).1, Some(Means::Acp));
    assert_eq!(
        start(Choice::Desktop, true),
        (
            Some("antigravity"),
            Some(Means::LanguageServer),
            Reason::First
        )
    );
    assert_eq!(start(Choice::Desktop, false), (None, None, Reason::Off));
    let ide = message_ask(&[Can::Idle], Some("antigravity-ide"), false);
    let cli = chosen_here(&record, &|_| Choice::Cli);
    let refused = for_message(antigravity, &cli, ide, &|_, _| true);
    assert_eq!(took(&refused), (None, None, Reason::NotChosen));
    assert_eq!(
        refused.words(),
        "Only the command line is chosen for this agent in Settings, and this session belongs to another app of it."
    );
}

/// The engine chosen is not installed: refused with the choice named, and
/// the engine that is here is not used.
#[test]
fn a_chosen_engine_not_installed_is_refused_not_replaced() {
    let claude = brand::by_id("claude").unwrap();
    let record = [found("claude-desktop", Kind::Desktop)];
    let cli = chosen_here(&record, &|_| Choice::Cli);
    let start = for_start(claude, &cli, false, &|_, _| true);
    assert_eq!(took(&start), (None, None, Reason::NothingReady));
    assert_eq!(start.receipt().chosen, Some(Kind::Cli));
    assert!(start.words().starts_with("Only the command line is chosen"));
    let antigravity = brand::by_id("antigravity").unwrap();
    let record = [found("antigravity", Kind::Desktop)];
    let ide = chosen_here(&record, &|_| Choice::Ide);
    let message = message_ask(&[Can::Idle], Some("antigravity-ide"), false);
    let refused = for_message(antigravity, &ide, message, &|_, _| true);
    assert_eq!(took(&refused), (None, None, Reason::NothingReady));
    assert_eq!(refused.chosen, Some(Kind::Ide));
}

/// The saved choice: missing or unknown is smart, and so is a kind the
/// brand does not offer; a row shows what is offered and chosen.
#[test]
fn a_saved_choice_is_read_and_shown_in_the_row() {
    let claude = brand::by_id("claude").unwrap();
    let saved = serde_json::json!({"claude": "desktop", "codex": "phone", "kimi": "cli"});
    assert_eq!(
        brand::choice::saved(claude, &saved, Os::MacOs),
        Choice::Desktop
    );
    let codex = brand::by_id("codex").unwrap();
    assert_eq!(
        brand::choice::saved(codex, &saved, Os::MacOs),
        Choice::Smart
    );
    let ide = serde_json::json!({"claude": "ide"});
    assert_eq!(brand::choice::saved(claude, &ide, Os::MacOs), Choice::Smart);
    let record = [found("claude", Kind::Cli)];
    let rows = rows::rows(
        &chosen_here(&record, &|brand| {
            if brand.id == "claude" {
                Choice::Desktop
            } else {
                Choice::Smart
            }
        }),
        &|_, _| true,
    );
    let row = rows.iter().find(|row| row.id == "claude").unwrap();
    assert_eq!(row.engine_choice, Choice::Desktop);
    assert_eq!(
        row.engine_choices,
        [Choice::Smart, Choice::Desktop, Choice::Cli]
    );
    let start = row
        .abilities
        .iter()
        .find(|one| one.can == Can::Start)
        .unwrap();
    assert_eq!(start.receipt.reason, Reason::ChosenCannot);
    // One engine only: nothing offered.
    let pi = rows.iter().find(|row| row.id == "pi").unwrap();
    assert!(pi.engine_choices.is_empty());
}

/// A Codex command line older than its queue needs (`QUEUE_FROM`): the
/// card passes its way over as not offered. Smart goes the desktop app's
/// way; the command line alone says the version lacks it.
#[test]
fn a_way_the_installed_version_does_not_offer_is_passed_over_as_such() {
    let record = [
        found("codex-desktop", Kind::Desktop),
        found("codex", Kind::Cli),
    ];
    let too_old = |engine: &'static brand::Engine, way: &'static brand::Way| {
        engine.id != "codex" || way.means != Means::Queue
    };
    let ability = |rows: &[rows::Row]| {
        let row = rows.iter().find(|row| row.id == "codex").unwrap();
        let one = row
            .abilities
            .iter()
            .find(|one| one.can == Can::Start && one.engine.is_none());
        one.unwrap().receipt.clone()
    };
    let smart = ability(&rows::rows(&here(&record), &too_old));
    assert_eq!(smart.means, Some(Means::Queue));
    let cli = chosen_here(&record, &|brand| {
        if brand.id == "codex" {
            Choice::Cli
        } else {
            Choice::Smart
        }
    });
    let receipt = ability(&rows::rows(&cli, &too_old));
    assert_eq!((receipt.means, receipt.reason), (None, Reason::Unoffered));
    assert!(receipt.words.contains("installed version"));
    // Where its version offers it, the command line starts through it.
    let receipt = ability(&rows::rows(&cli, &|_, _| true));
    assert_eq!(receipt.means, Some(Means::Queue));
}

#[test]
fn a_shared_session_prefers_desktop_and_a_new_one_prefers_managed() {
    let brand = brand::by_id("codex").unwrap();
    let record = [
        found("codex", Kind::Cli),
        found("codex-desktop", Kind::Desktop),
    ];
    let here = chosen_here(&record, &|_| Choice::Smart);
    let ask = message_ask(&[Can::Idle], Some("codex"), false);
    assert_eq!(
        took(&for_message(brand, &here, ask, &|_, _| true)).0,
        Some("codex-desktop")
    );
    assert_eq!(
        took(&for_start(brand, &here, false, &|_, _| true)).0,
        Some("codex")
    );
    assert_eq!(
        took(&for_start(brand, &here, false, &|engine, _| engine.kind != Kind::Cli)).0,
        Some("codex-desktop")
    );
}

#[test]
fn rows_report_os_support_for_single_os_and_cross_platform_brands() {
    let on = |os| {
        rows::rows(
            &Here {
                os,
                record: &[],
                on: &|_| false,
                known: &|_| false,
                chosen: &|_| Choice::Smart,
            },
            &|_, _| true,
        )
    };
    fn find<'a>(rows: &'a [rows::Row], id: &str) -> &'a rows::Row {
        rows.iter().find(|r| r.id == id).unwrap()
    }

    for (os, expected_supported, expected_only) in [
        (Os::MacOs, true, None),
        (Os::Windows, false, Some("macOS")),
        (Os::Linux, false, Some("macOS")),
    ] {
        let rows = on(os);
        let gemini = find(&rows, "gemini");
        assert_eq!(gemini.supported_on_os, expected_supported);
        assert_eq!(gemini.only_os, expected_only);
        for id in ["muse", "gemini-web"] {
            let reader = find(&rows, id);
            assert_eq!(reader.supported_on_os, os == Os::Windows, "{id} on {os:?}");
            assert_eq!(reader.only_os, (os != Os::Windows).then_some("Windows"));
        }
        for cross in [
            "claude",
            "codex",
            "antigravity",
            "cursor",
            "deepseek",
            "glm",
        ] {
            let row = find(&rows, cross);
            assert!(row.supported_on_os, "{cross} should be supported on {os:?}");
            assert_eq!(row.only_os, None);
        }
    }

    assert!(find(&on(Os::MacOs), "alma").supported_on_os);
    assert!(find(&on(Os::Windows), "alma").supported_on_os);
    let linux = on(Os::Linux);
    let alma_linux = find(&linux, "alma");
    assert!(!alma_linux.supported_on_os);
    assert_eq!(alma_linux.only_os, None);
}

#[test]
fn codex_sharing_defaults_on_only_where_supported_and_respects_saved_choices() {
    use agent_hud_agents::codex::brand::{AGENTS, SHARING};
    use serde_json::json;
    let read = |os, saved: Value| {
        let context = Here {
            os,
            on: &|switch| switch_value(switch, &saved, os),
            ..here(&[])
        };
        rows::rows(&context, &|_, _| true)
            .into_iter()
            .find(|r| r.id == "codex")
            .unwrap()
            .switches
            .into_iter()
            .find(|s| s.id == SHARING.id)
            .map(|s| (s.on, s.launch_label.is_some()))
    };
    for os in [Os::MacOs, Os::Windows] {
        let launcher = os == Os::Windows;
        assert_eq!(read(os, Value::Null), Some((true, launcher)));
        assert_eq!(read(os, json!({})), Some((true, launcher)));
        for on in [false, true] {
            assert_eq!(read(os, json!({(SHARING.id):on})), Some((on, launcher)));
        }
        assert!(!switch_value(&AGENTS, &Value::Null, os));
    }
    assert_eq!(read(Os::Linux, Value::Null), None);
    assert!(!switch_value(
        &SHARING,
        &json!({(SHARING.id):true}),
        Os::Linux
    ));
}
