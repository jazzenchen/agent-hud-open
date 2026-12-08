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
    // It takes no steer and stops no turn.
    let steer = for_message(
        claude,
        &here,
        message_ask(&[Can::Steer], Some("claude"), false),
        &|_, _| true,
    );
    assert_eq!(steer.reason, Reason::CannotDo);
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
    follow_switches(
        &serde_json::json!({"test.way": "yes", "other": true}),
        &none,
    );
    assert!(!switched_on(&SWITCH));
    assert!(agents_allowed("claude") && !agents_kept_closed());
    follow_switches(
        &serde_json::json!({"test.way": true, "claude.agents": false}),
        &none,
    );
    assert!(switched_on(&SWITCH) && !agents_allowed("claude"));
    follow_switches(&none, &serde_json::json!("off"));
    assert!(!switched_on(&SWITCH) && !agents_allowed("claude") && agents_kept_closed());
    follow_switches(&none, &none);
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

/// Codex: the desktop app alone takes a message through its own channel
/// and never a terminal's Codex; it cannot stop a turn, and says so. The
/// command line alone never asks the desktop app.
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
    assert_eq!(
        took(&for_message(codex, &smart, ask(&idle), &|_, _| true)).1,
        Some(Means::DesktopApp)
    );
    assert_eq!(
        took(&for_message(codex, &cli, ask(&idle), &|_, _| true)),
        (Some("codex"), Some(Means::Terminal), Reason::First)
    );
    // The desktop app, not running: refused, not handed to the terminal.
    // (A thread it does not have open goes into Codex's queue, which
    // wakes it in the app: that is the transport's, `delivery::codex`.)
    let gone = |_: &'static Engine, way: &'static Way| way.means != Means::DesktopApp;
    let refused = for_message(codex, &desktop, ask(&idle), &gone);
    assert_eq!(took(&refused), (None, None, Reason::NothingReady));
    assert!(refused
        .words()
        .starts_with("Only the desktop app is chosen"));
    // Smart, in the same state, falls back to a terminal.
    assert_eq!(
        took(&for_message(codex, &smart, ask(&idle), &gone)),
        (Some("codex"), Some(Means::Terminal), Reason::FellBack)
    );
    // A thread of the other engine: reached through the chosen engine's
    // own way (the app's channel, a terminal's Codex), never a shared one.
    let of = |engine| message_ask(&[Can::Idle], Some(engine), false);
    assert_eq!(
        took(&for_message(codex, &desktop, of("codex"), &|_, _| true)).1,
        Some(Means::DesktopApp)
    );
    assert_eq!(
        took(&for_message(codex, &cli, of("codex-desktop"), &|_, _| true)).1,
        Some(Means::Terminal)
    );
    let answer = for_answer(codex, &cli, Some("codex-desktop"), false);
    assert_eq!(
        answer.reason,
        Reason::NotChosen,
        "only the hooks both share answer"
    );
    let stop = for_message(codex, &desktop, ask(&[Can::Stop]), &|_, _| true);
    assert_eq!(took(&stop), (None, None, Reason::ChosenCannot));
    assert_eq!(
        took(&for_message(codex, &cli, ask(&[Can::Stop]), &|_, _| true)).1,
        Some(Means::Terminal)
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

/// Codex's desktop channel where the installed app no longer opens it
/// (ChatGPT.app 158): the card passes it over as not offered. Smart goes
/// the command line's way; the desktop app alone says the version lacks it.
#[test]
fn a_way_the_installed_app_does_not_offer_is_passed_over_as_such() {
    let record = [
        found("codex-desktop", Kind::Desktop),
        found("codex", Kind::Cli),
    ];
    let no_channel =
        |_: &'static brand::Engine, way: &'static brand::Way| way.means != Means::DesktopApp;
    let ability = |rows: &[rows::Row], can: Can, engine: Option<&str>| {
        let row = rows.iter().find(|row| row.id == "codex").unwrap();
        let one = row
            .abilities
            .iter()
            .find(|one| one.can == can && one.engine == engine);
        one.unwrap().receipt.clone()
    };
    let smart = rows::rows(&here(&record), &no_channel);
    let start = ability(&smart, Can::Start, None);
    assert_ne!(start.means, Some(Means::DesktopApp));
    assert!(start.passed.iter().any(|one| one.why == State::Unoffered));
    let desktop = rows::rows(
        &chosen_here(&record, &|brand| {
            if brand.id == "codex" {
                Choice::Desktop
            } else {
                Choice::Smart
            }
        }),
        &no_channel,
    );
    for can in [Can::Start, Can::Steer] {
        let receipt = ability(
            &desktop,
            can,
            if can == Can::Start {
                None
            } else {
                Some("codex-desktop")
            },
        );
        assert_eq!(
            (receipt.means, receipt.reason),
            (None, Reason::Unoffered),
            "{can:?}"
        );
        assert!(receipt.words.contains("installed version"));
    }
    // Where the app answers, it is the first way again.
    let answers = rows::rows(&here(&record), &|_, _| true);
    assert_eq!(
        ability(&answers, Can::Start, None).means,
        Some(Means::DesktopApp)
    );
}
