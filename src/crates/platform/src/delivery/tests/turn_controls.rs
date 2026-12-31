use super::*;

/// A writer lock alone gives us no control over the turn.
#[test]
fn a_codex_turn_takes_neither_a_steer_nor_a_stop() {
    let fixture = Fixture::new();
    let locks = fixture.paths().codex_data.join("thread-writer-locks");
    fs::create_dir_all(&locks).unwrap(); // plain directory
    let lock = fs::File::create(locks.join(format!("{THREAD}.lock"))).unwrap();
    lock.lock().unwrap();
    let service = fixture.service(Provider::Codex);
    assert_eq!(
        service.turn_controls(Provider::Codex, SESSION),
        TurnControls::default()
    );
    lock.unlock().unwrap();
}

#[test]
fn pinned_codex_desktop_controls_only_the_persons_exact_live_turn() {
    use agent_hud_agents::brand::{pick_chosen, Ask, Can, Choice, Means, Reason, State};

    let desktop = |can, ours| {
        pick_chosen(
            &agent_hud_agents::codex::brand::BRAND,
            Ask {
                what: &[can],
                engine: None,
                ours,
            },
            Choice::Desktop,
            &|_, _| State::Ready,
        )
    };
    let live = Some("live");
    let mut control = request(Provider::Codex);
    control.form = PromptForm::Own;
    for (operation, can) in [
        (Operation::Steer, Can::Steer),
        (Operation::Interrupt, Can::Stop),
    ] {
        let pick = desktop(can, true);
        assert_eq!(pick.reason, Reason::ChosenCannot);
        control.operation = operation;
        control.expected_turn_id = Some("live".into());
        for by in [By::Here, By::Remote] {
            assert_eq!(way::resolve(&pick, &control, by, live), Ok(Means::Run));
            assert!(way::resolve(&pick, &control, by, None).is_err());
        }
        assert!(way::resolve(&pick, &control, By::Agent, live).is_err());
        let mut named = control.clone();
        named.model = Some("other".into());
        assert!(way::resolve(&pick, &named, By::Here, live).is_err());
        for turn in [Some("old".into()), None] {
            control.expected_turn_id = turn;
            assert!(way::resolve(&pick, &control, By::Here, live).is_err());
        }
    }

    let mut message = request(Provider::Codex);
    message.expected_turn_id = Some("live".into());
    assert_eq!(
        way::resolve(&desktop(Can::TurnEnd, false), &message, By::Here, live),
        Ok(Means::Queue)
    );
    assert!(way::resolve(&desktop(Can::TurnEnd, true), &message, By::Here, live).is_err());
}
