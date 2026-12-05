use super::*;
use agent_hud_agents::brand::{self, Kind, Means, Reason};

fn found(id: &str, kind: Kind) -> Install {
    Install::here(id, kind)
}

fn here<'a>(record: &'a [Install]) -> Here<'a> {
    Here {
        os: Os::MacOs,
        record,
        on: &|_| false,
        known: &|_| false,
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
    let rows = rows::rows(&here(&record));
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
    let rows = rows::rows(&here(&record));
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
