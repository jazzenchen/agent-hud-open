//! A second prompt into a turn that runs, as `agy acp` takes one: the first
//! prompt ends at once, and the turn goes on under the second.
use super::*;
use agent_client_protocol::v1::schema as s;

/// What a turn shows first here: a plan, after which the agent's words
/// begin anew.
fn plans() -> SessionUpdate {
    SessionUpdate::Plan(s::Plan::new(vec![]))
}

fn agy_like(hangs: bool) -> Arc<Fake> {
    Fake::new(Offers {
        resume: true,
        close: true,
        hangs,
        steers: true,
        shows: Some(plans),
        ..Offers::default()
    })
}

fn steering(session: &str, text: &str) -> impl FnOnce(u64) -> Order {
    let (session, text) = (session.to_owned(), text.to_owned());
    move |id| Order::Steer {
        id,
        command: kimi(),
        session,
        text,
    }
}

fn ends(app: &App) -> Vec<TurnEnd> {
    let end = |event| match event {
        Event::Ended { end, .. } => Some(end),
        _ => None,
    };
    app.events().into_iter().filter_map(end).collect()
}

/// The session stays open for the second prompt when the first ends, and
/// the turn's end, told once, says what the agent answered to it.
#[test]
fn a_steer_goes_on_in_the_turn_and_its_end_says_what_the_agent_answered() {
    let fake = agy_like(false);
    let app = drive(&fake, LONG);
    let first = fake.hold();
    let session = app.start("count");
    assert!(app.running(&session));
    let second = fake.hold();
    assert_eq!(app.order(steering(&session, "stop")), Ok(None));
    until("the second prompt", || saw(&fake, "prompt session_1 stop"));
    std::thread::sleep(Duration::from_millis(100));
    // The first prompt ended; its order left the session to the second.
    assert!(app.running(&session));
    assert!(ends(&app).is_empty(), "{:?}", app.events());
    assert_eq!(fake.count("close session_1"), 0);
    drop(second);
    until("the turn's end", || !app.running(&session));
    let ends = ends(&app);
    assert_eq!(ends.len(), 1, "{ends:?}");
    assert_eq!(ends[0].stop.as_deref(), Some("end_turn"));
    assert_eq!(ends[0].words.as_deref(), Some("answer to stop"));
    until("the close", || fake.count("close session_1") == 1);
    drop(first);
    app.stop().unwrap();
}

/// Nothing goes into a session where no turn of Agent HUD's runs, nor into
/// one whose turn ended while it is being closed.
#[test]
fn a_steer_with_no_turn_running_is_refused_and_sends_nothing() {
    let fake = agy_like(true);
    let app = drive(&fake, LONG);
    let refused = |reply| matches!(reply, Err(AcpError::Failed(_)));
    assert!(refused(app.order(steering("session_9", "late"))));
    let session = app.start("hi");
    until("the turn's end", || !ends(&app).is_empty());
    // The agent does not answer the close, so the session is still closing.
    until("the close", || fake.count("close session_1") == 1);
    assert!(refused(app.order(steering(&session, "late"))));
    assert_eq!(fake.count("prompt session_1 late"), 0);
    app.stop().unwrap();
}
