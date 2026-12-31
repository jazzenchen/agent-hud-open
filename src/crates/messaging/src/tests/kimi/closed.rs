//! Who may use what Agent HUD can do over Kimi's ACP server
//! (`agents::access`), apart from how that works (`kimi`). With Agent HUD's
//! own rules nothing an agent has a part in wakes a session or starts one:
//! its message waits for the session's stop hook. Rules made up here show
//! that each is read for whoever asks; none of them is Agent HUD's, and what
//! they leave open to the person is offered to nobody.
use super::*;
use agent_hud_platform::delivery::{acp::standing::Prompted, Basis, Client, Closed};

/// What the world's one Kimi session says of its prompts.
const PROMPTED: Prompted = Prompted {
    at: Some(1),
    desktop_at: None,
};

/// With Agent HUD's own rules. The session is proven the command line's and
/// its ACP server works, so nothing but the rules keeps it closed.
fn built_in() -> Option<(World, Arc<Fake>)> {
    if !agent_hud_platform::hooks::launches_here("kimi") {
        return None;
    }
    let (world, fake) = world_by(Offers::default(), Access::BUILT_IN);
    let client = world.clients.proven_client(Provider::Kimi, KIMI, &PROMPTED);
    assert_eq!(client, Client::Cli);
    assert!(world.clients.wakes_over_acp(Provider::Kimi));
    Some((world, fake))
}

/// A made-up rule that closes waking Kimi Code to `by` alone.
const fn no_wake(by: &'static [By]) -> Closed {
    Closed {
        agent: "kimi",
        uses: &[Use::Wake],
        by,
        basis: Basis::Unclear,
        opened_by: &[],
        policy: "",
        about: None,
        checked: "",
    }
}

impl World {
    /// The file that keeps the message `id` for its stop hook.
    fn kept(&self, id: &str) -> PathBuf {
        let prompts = "client-receipts/hook-channel/prompts/kimi--session_1";
        self.fixture.root.join(prompts).join(format!("{id}.json"))
    }
    /// Has that file say that `by` asked, or nothing of it.
    fn asked(&self, id: &str, by: Option<Value>) {
        let file = std::fs::read(self.kept(id)).unwrap();
        let mut message: Value = serde_json::from_slice(&file).unwrap();
        let message = message.as_object_mut().unwrap();
        assert_eq!(message.remove("by"), Some(json!("agent")), "as it was sent");
        message.extend(by.map(|by| ("by".to_owned(), by)));
        std::fs::write(self.kept(id), json!(message).to_string()).unwrap();
    }
    /// Agent HUD quits and runs again, over the files it kept.
    fn runs_again(&mut self, fake: &Arc<Fake>, access: Access) {
        self.clients.stop();
        (self.clients, self.messaging) = World::run(
            &self.fixture,
            (false, &[], access, Some(fake)),
            &self.codex,
            (&self.followed, &self.flights),
        );
    }
    /// A wake of the message `id` itself, whatever is planned.
    fn wake(&self, id: &str) -> Receipt {
        let folder = self.fixture.home().join("project");
        let woken = self
            .clients
            .wake(Provider::Kimi, KIMI, id, &folder, &PROMPTED);
        woken.unwrap()
    }
}

/// No look plans a wake of the message `id` and a wake of it by name leaves
/// it as it is, in this run of Agent HUD and the next. Nothing reaches the
/// helper, and the stop hook hands the message over, once.
fn waits_for_its_stop_hook(mut world: World, fake: &Arc<Fake>, id: &str, words: &str) {
    let mut now = LOOK + 2 * MINUTE;
    let kept = std::fs::read(world.kept(id)).unwrap();
    // Why the person has it as well; a follow-up of Agent HUD's is not theirs.
    let said = world.message(id).reason.clone();
    for run in ["this run", "the next"] {
        for _ in 0..3 {
            now += 5_000;
            world.maintain(now);
            assert!(world.plan(now).is_empty(), "{run}");
        }
        let woken = world.wake(id);
        assert_eq!(
            (woken.state, woken.reason),
            (DeliveryState::Waiting, None),
            "{run}"
        );
        let message = world.message(id);
        assert_eq!((&*message.state, &message.reason), ("queued", &said));
        // It is no try, and no reason to go on looking.
        assert!(world.messaging.wakeable().next().is_none(), "{run}");
        assert_eq!(std::fs::read(world.kept(id)).unwrap(), kept, "{run}");
        world.runs_again(fake, Access::BUILT_IN);
    }
    assert!(world.stop_hook_takes().unwrap().contains(words));
    assert_eq!(world.stop_hook_takes(), None);
    world.maintain(now + 5_000);
    assert_eq!(world.message(id).state, "started");
    assert_eq!(world.wake(id).state, DeliveryState::Started);
    assert!(fake.log().is_empty(), "{:?}", fake.log());
    world.clients.stop();
}

/// What an agent sent, and a message whose file does not say who asked, or
/// says what is nobody.
#[test]
fn no_message_an_agent_may_have_asked_for_wakes_a_session() {
    let says = |by: Value| Some(Some(by));
    for by in [
        None,
        Some(None),
        says(json!("agent")),
        says(json!("owner")),
        says(json!("Here")),
        says(json!(["here"])),
        says(json!(1)),
        says(Value::Null),
    ] {
        let Some((mut world, fake)) = built_in() else {
            return;
        };
        let id = world.queue(KIMI, "Look at the tests");
        if let Some(by) = by {
            world.asked(&id, by);
        }
        waits_for_its_stop_hook(world, &fake, &id, "Look at the tests");
    }
}

/// One that goes as the person's own words ("Send as me") is the agent's.
#[test]
fn a_message_sent_as_the_person_wakes_no_session() {
    let Some((mut world, fake)) = built_in() else {
        return;
    };
    world.snapshot["settings"]["agentMessagesAsUser"] = json!(true);
    let id = world.queue(KIMI, "Look at the tests");
    assert_eq!(world.message(&id).form, PromptForm::Own);
    waits_for_its_stop_hook(world, &fake, &id, "Look at the tests");
}

/// Agent HUD sends it itself, a minute after a turn that gave no reply.
#[test]
fn a_follow_up_wakes_no_session() {
    let Some((mut world, fake)) = built_in() else {
        return;
    };
    let sent = LOOK - 5_000;
    let id = world.queue(KIMI, "Port the parser");
    let words = world.stop_hook_takes().unwrap();
    world.transcripts.prompt(KIMI, "t1", &words);
    world.transcripts.reply(KIMI, "t1", "Ported.");
    world.live(
        KIMI,
        json!({"turnId":"t1","turnStartedAt":at(sent + 1_000),"endedAt":at(sent + 3_000)}),
    );
    world.maintain(sent + 4_000);
    world.maintain(sent + 64_000);
    let follow_up = follow_up_of(&mut world, &id).pop().unwrap();
    assert_eq!(follow_up.state, "queued");
    waits_for_its_stop_hook(world, &fake, &follow_up.id, "ended without a reply");
}

/// Two messages wait in one session. Each is judged by who asked for it, in
/// planning and by name, and the one waking is closed to keeps the other
/// from nothing, whichever came first.
#[test]
fn each_of_two_messages_is_judged_by_who_asked_for_it() {
    static REMOTE: [Closed; 1] = [no_wake(&[By::Remote])];
    for closed in [0, 1] {
        if !agent_hud_platform::hooks::launches_here("kimi") {
            return;
        }
        let (mut world, fake) = world_by(Offers::default(), Access::of(&REMOTE));
        let words = ["First", "Second"];
        let ids = words.map(|words| world.queue(KIMI, words));
        let open = 1 - closed;
        world.asked(&ids[closed], Some(json!("remote")));
        for (id, by) in [(&ids[closed], By::Remote), (&ids[open], By::Agent)] {
            let asked = world.clients.asked_by(Provider::Kimi, KIMI, id);
            assert_eq!(asked, by);
        }
        // By name, beside one that may go: it is not that one's asker.
        assert_eq!(world.wake(&ids[closed]).state, DeliveryState::Waiting);
        assert!(fake.log().is_empty(), "{:?}", fake.log());

        let mut planned = world.plan(LOOK);
        let pending = planned.pop().unwrap();
        assert!(planned.is_empty() && pending.message.id == ids[open]);
        let delivered = pending.deliver(LOOK);
        world.messaging.finish(pending, delivered).unwrap();
        wait_for(&fake, "open session_1");
        assert_eq!(world.message(&ids[open]).state, "started");
        assert!(!prompted(&fake, words[closed]), "{:?}", fake.log());
        assert_eq!(world.message(&ids[closed]).state, "queued");
        let taken = world.stop_hook_takes().unwrap();
        assert!(taken.contains(words[closed]), "{taken}");
        assert_eq!(world.stop_hook_takes(), None);
        world.clients.stop();
    }
}

/// With Agent HUD's own rules an agent's message and one of the person's
/// behind it both wait, and the stop hook takes each in its turn.
#[test]
fn an_agents_message_holds_back_none_behind_it() {
    let Some((mut world, fake)) = built_in() else {
        return;
    };
    world.queue(KIMI, "From an agent");
    let request = SendRequest {
        provider: Provider::Kimi,
        session_id: KIMI.into(),
        request_id: "m-person".into(),
        text: "From the person".into(),
        form: PromptForm::Own,
        operation: Operation::Enqueue,
        expected_turn_id: None,
        model: None,
        images: Vec::new(),
        permission: None,
        reasoning_effort: None,
    };
    let asked = Asked {
        by: By::Here,
        agent: None,
    };
    let now = std::time::SystemTime::now();
    let left = world.clients.send_as(request, asked, now).unwrap();
    assert_eq!(left.state, DeliveryState::Waiting);
    assert!(world.plan(LOOK).is_empty());
    for words in ["From an agent", "From the person"] {
        let taken = world.stop_hook_takes().unwrap();
        assert!(taken.contains(words), "{taken}");
    }
    assert_eq!(world.stop_hook_takes(), None);
    assert!(fake.log().is_empty(), "{:?}", fake.log());
    world.clients.stop();
}

/// Idle, a session waits for its next turn to end, and the list says so, in
/// the same words whatever is proven and works: neither would open it. With
/// nothing closed the same session is woken.
#[test]
fn the_list_promises_an_agent_no_wake() {
    if !agent_hud_platform::hooks::launches_here("kimi") {
        return;
    }
    let listed = |missing, runner, access| {
        let offers = Offers {
            missing,
            ..Offers::default()
        };
        let (mut world, _fake) = world_by(offers, access);
        world.ran(KIMI, runner);
        world.listed(KIMI)
    };
    let cli = Some(Runner::Cli);
    let waits = words::hook_idle(Language::En, "Kimi Code");
    for (missing, runner) in [(false, cli), (false, None), (true, cli), (true, None)] {
        let said = listed(missing, runner, Access::BUILT_IN);
        assert_eq!(said, (Value::Null, waits.clone()), "{missing} {runner:?}");
    }
    for needed in ["next turn to end", "expires if no turn ends within an hour"] {
        assert!(waits.contains(needed), "{waits}");
    }
    for word in ["ACP", "proven", "helper", "terms", "at once"] {
        assert!(!waits.contains(word), "{waits}");
    }
    assert_eq!(listed(false, cli, Access::OPEN).0, true);

    // What has nothing to do with the rule stays as it is.
    let (mut world, _fake) = world_by(Offers::default(), Access::BUILT_IN);
    world.state(KIMI, "running");
    assert_eq!(world.listed(KIMI).0, true, "its turn runs");
    let (mut world, _fake) = world_by(Offers::default(), Access::BUILT_IN);
    let rows = world.snapshot["sessions"].as_array_mut().unwrap();
    rows.last_mut().unwrap()["hooks"] = json!({});
    let (reachable, reason) = world.listed(KIMI);
    assert_eq!(reachable, false, "its hooks were never heard of");
    assert!(reason.contains("has not heard from"), "{reason}");
}

/// Whether a session can be reached is told for whoever asks, who is given:
/// a rule that closes waking to one changes nothing for the other.
#[test]
fn whether_a_session_is_woken_is_told_for_whoever_asks() {
    static AGENT: [Closed; 1] = [no_wake(&[By::Agent])];
    static HERE: [Closed; 1] = [no_wake(&[By::Here])];
    if !agent_hud_platform::hooks::launches_here("kimi") {
        return;
    }
    let askers = [By::Agent, By::Here];
    for (rules, closed) in [(&AGENT, By::Agent), (&HERE, By::Here)] {
        let (mut world, _fake) = world_by(Offers::default(), Access::of(rules));
        // As any call reads them first: agents' messages are on.
        world.messaging.preferences = Preferences::read(&world.snapshot["settings"]);
        let rows = world.snapshot["sessions"].as_array().unwrap();
        let row = rows.iter().find(|row| row["id"] == KIMI).unwrap();
        let loaded = world.messaging.loaded();
        for by in askers {
            let rows = (row, &world.snapshot);
            let said = world
                .messaging
                .reachable(("kimi", KIMI), by, &loaded, rows, Language::En);
            let expected = if by == closed {
                Value::Null
            } else {
                json!(true)
            };
            assert_eq!(said.0, expected, "closed to {closed:?}, asked by {by:?}");
        }
    }
}

/// An agent is neither offered a start of Kimi Code's nor gets one. It is
/// the rule that refuses it: with nothing closed the same call starts one.
#[test]
fn an_agent_is_offered_no_start_and_gets_none() {
    let start = json!({"client":"kimi","text":"Port the parser"});
    let caller = Some(("claude", CLAUDE));
    let (mut world, fake) = world_by(Offers::default(), Access::BUILT_IN);
    let list = world.call(caller, "list_sessions", json!({}));
    assert_eq!(list["startFolders"]["kimi"], Value::Null);
    let refused = world.call(caller, "start_session", start.clone());
    assert_eq!(refused["delivered"], false, "{refused}");
    // Off until the person turns on Kimi Code's KAP route.
    let rule = words::closed(Language::En, delivery::Why::Off, Use::Starts, "kimi");
    assert_eq!(refused["reason"], rule);
    assert!(world
        .messaging
        .journal
        .messages()
        .all(|m| m.state == "refused"));
    assert!(fake.log().is_empty(), "{:?}", fake.log());
    world.clients.stop();

    let (mut world, fake) = world_by(Offers::default(), Access::OPEN);
    let list = world.call(caller, "list_sessions", json!({}));
    assert!(list["startFolders"]["kimi"].is_object(), "{list}");
    let started = world.call(caller, "start_session", start);
    assert_eq!(started["delivered"], true, "{started}");
    wait_for(&fake, "new session_1");
    world.clients.stop();
}
