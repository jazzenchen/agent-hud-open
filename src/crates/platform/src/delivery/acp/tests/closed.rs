//! With Agent HUD's own rules nothing an agent asks for, or nobody is said
//! to, is woken or started over ACP. Rules made up here show for whom each
//! is read; what they leave open is offered to nobody.
use super::super::AcpDriver;
use super::wake::{clients, hook_takes, request, unproven_clients, PROMPTED, SESSION};
use crate::acp::fake::{Fake, Offers};
use crate::delivery::fixtures::{StartFixture, REQUEST};
use crate::delivery::*;
use agent_hud_core::requests::Requests;
use serde_json::{json, Value};
use std::{fs, path::PathBuf};

/// A made-up rule that closes waking `agent` to `by` alone.
const fn no_wake(agent: &'static str, by: &'static [By]) -> Closed {
    Closed {
        agent,
        uses: &[Use::Wake],
        by,
        basis: Basis::Unclear,
        opened_by: &[],
        policy: "",
        about: None,
        checked: "",
    }
}
static REMOTE: [Closed; 1] = [no_wake("kimi", &[By::Remote])];
static QODER: [Closed; 1] = [no_wake("qoder", &[By::Agent])];

const ANYONE: [By; 3] = [By::Here, By::Remote, By::Agent];

fn kept(fixture: &StartFixture, id: &str) -> PathBuf {
    let prompts = fixture
        .receipts()
        .join("hook-channel/prompts/kimi--session_1");
    prompts.join(format!("{id}.json"))
}

/// Leaves the message `id`, whose words are its id, for the session. Its
/// file says that `by` asked, or nothing of it.
fn leave(clients: &LocalClients, fixture: &StartFixture, id: &str, by: Option<Value>) {
    let left = clients.queue_for_wake(request(id, id)).unwrap();
    assert_eq!(left.state, DeliveryState::Waiting);
    let file = kept(fixture, id);
    let mut message: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    let fields = message.as_object_mut().unwrap();
    assert_eq!(fields.remove("by"), Some(json!("agent")), "who did not say");
    fields.extend(by.map(|by| ("by".to_owned(), by)));
    fs::write(file, message.to_string()).unwrap();
}

fn wake(clients: &LocalClients, fixture: &StartFixture, id: &str) -> Receipt {
    let folder = fixture.home().join("project");
    let woken = clients.wake(Provider::Kimi, SESSION, id, &folder, &PROMPTED);
    woken.unwrap()
}

/// The session is proven and its server works, so it is the rule alone that
/// leaves the message as it is, and who its own file says asked that decides.
#[test]
fn a_wake_hands_over_only_what_is_open_to_who_asked_for_it() {
    let built_in = Access::BUILT_IN;
    let remote = Access::of(&REMOTE);
    for (access, by, opens) in [
        (built_in, Some(json!("agent")), false),
        (built_in, None, false),
        (built_in, Some(json!("owner")), false),
        (built_in, Some(json!(["here"])), false),
        (built_in, Some(Value::Null), false),
        (remote, Some(json!("remote")), false),
        (remote, Some(json!("agent")), true),
        (remote, None, true),
        // Another client's rule is no rule for this one.
        (Access::of(&QODER), Some(json!("agent")), true),
        (Access::OPEN, Some(json!("agent")), true),
    ] {
        let fixture = StartFixture::new();
        let fake = Fake::new(Offers::default());
        let clients = clients(&fixture, &fake).with_access(access);
        let proven = clients.proven_client(Provider::Kimi, SESSION, &PROMPTED);
        assert_eq!(proven, Client::Cli);
        assert!(clients.wakes_over_acp(Provider::Kimi));
        leave(&clients, &fixture, "m-1", by.clone());
        let file = fs::read(kept(&fixture, "m-1")).unwrap();
        let woken = wake(&clients, &fixture, "m-1");
        assert_eq!(woken.state == DeliveryState::Started, opens, "{by:?}");
        assert_eq!(fake.count("open session_1"), usize::from(opens), "{by:?}");
        if !opens {
            assert_eq!(
                (woken.state, woken.reason),
                (DeliveryState::Waiting, None),
                "{by:?}"
            );
            assert_eq!(fs::read(kept(&fixture, "m-1")).unwrap(), file, "{by:?}");
            assert!(!kept(&fixture, "m-1").with_extension("claim").exists());
            assert!(fake.log().is_empty(), "{by:?}: {:?}", fake.log());
        }
        assert_eq!(hook_takes(&fixture).is_some(), !opens, "{by:?}");
        assert_eq!(hook_takes(&fixture), None, "{by:?}");
        clients.stop();
    }
}

/// Who asked is read of the message that is claimed, not of another that
/// waits beside it, and as its file says by then.
#[test]
fn a_wake_reads_who_asked_for_the_message_it_claims() {
    for (closed, open) in [("m-1", "m-2"), ("m-2", "m-1")] {
        let fixture = StartFixture::new();
        let fake = Fake::new(Offers::default());
        let clients = clients(&fixture, &fake).with_access(Access::of(&REMOTE));
        for id in ["m-1", "m-2"] {
            let by = if id == closed { "remote" } else { "agent" };
            leave(&clients, &fixture, id, Some(json!(by)));
        }
        let asked = |id| clients.asked_by(Provider::Kimi, SESSION, id);
        assert_eq!((asked(closed), asked(open)), (By::Remote, By::Agent));
        assert_eq!(asked("m-none"), By::Agent);
        assert_eq!(
            wake(&clients, &fixture, closed).state,
            DeliveryState::Waiting
        );
        assert!(fake.log().is_empty(), "{:?}", fake.log());
        assert_eq!(wake(&clients, &fixture, open).state, DeliveryState::Started);
        assert_eq!(fake.count(&format!("prompt session_1 {closed}")), 0);
        assert_eq!(
            hook_takes(&fixture).map(|(id, _)| id).as_deref(),
            Some(closed)
        );
        assert_eq!(hook_takes(&fixture), None);
        clients.stop();
    }

    // Planned while its file named an agent, which that is open to.
    let fixture = StartFixture::new();
    let fake = Fake::new(Offers::default());
    let clients = clients(&fixture, &fake).with_access(Access::of(&REMOTE));
    leave(&clients, &fixture, "m-1", Some(json!("agent")));
    let by = clients.asked_by(Provider::Kimi, SESSION, "m-1");
    assert!(clients.may_wake(Provider::Kimi, SESSION, &PROMPTED, by));
    let file = fs::read_to_string(kept(&fixture, "m-1")).unwrap();
    let file = file.replace(r#""by":"agent""#, r#""by":"remote""#);
    fs::write(kept(&fixture, "m-1"), file).unwrap();
    assert_eq!(
        wake(&clients, &fixture, "m-1").state,
        DeliveryState::Waiting
    );
    assert!(fake.log().is_empty(), "{:?}", fake.log());
    clients.stop();
}

/// Each is asked for whom it is given. What is open to somebody is no proof
/// of whose the session is, nor are rules that close nothing.
#[test]
fn a_rule_closes_to_whom_it_names_and_proves_nothing() {
    let fixture = StartFixture::new();
    let fake = Fake::new(Offers::default());
    let proven = clients(&fixture, &fake);
    for (access, closed) in [
        (Access::BUILT_IN, &[By::Agent][..]),
        (Access::of(&REMOTE), &[By::Remote]),
        (Access::of(&QODER), &[]),
        (Access::OPEN, &[]),
    ] {
        let clients = LocalClients::new(
            LocalClientPaths {
                claude_channel: fixture.root.join("claude-channel"),
                codex_data: fixture.home().join(".codex"),
                receipts: fixture.receipts(),
            },
            Vec::new(),
        );
        let clients = clients.unwrap().with_acp(proven.acp()).with_access(access);
        for by in ANYONE {
            let is = closed.contains(&by);
            assert_eq!(clients.wake_closed(Provider::Kimi, by), is, "{by:?}");
            let may = clients.may_wake(Provider::Kimi, SESSION, &PROMPTED, by);
            assert_eq!(may, !is, "{by:?}");
            for unknown in ["kimi:session_none:main", ""] {
                assert!(!clients.may_wake(Provider::Kimi, unknown, &PROMPTED, by));
            }
        }
    }
    proven.stop();
    let fixture = StartFixture::new();
    let unproven = unproven_clients(&fixture, &fake);
    for by in ANYONE {
        assert!(!unproven.may_wake(Provider::Kimi, SESSION, &PROMPTED, by));
    }
    unproven.stop();
}

/// No way in starts a session for an agent, or for whoever does not say who
/// they are, even in a folder offered while nothing was closed. It is the
/// rule that refuses: the same request starts one with nothing closed. Once
/// it has, asking again gives that receipt, whoever asks and whatever is
/// closed since, and makes no other.
#[test]
fn a_start_closed_to_an_agent_reaches_nothing_and_an_earlier_one_stands() {
    let fixture = StartFixture::new();
    let fake = Fake::new(Offers::default());
    let kimi = AcpDriver::with_helper(
        Requests::default(),
        fake.launcher(),
        fixture.config(),
        fixture.root.join("bin/kimi"),
    );
    let starts = |access| {
        let starts = fixture.starts().with_acp(Some(kimi.clone()));
        starts.with_access(access)
    };
    let project = fixture.home().join("project");
    let sessions = [
        json!({"id":SESSION,"source":"kimi","cwd":project,"updatedAt":"2026-10-21T10:00:00Z","parentId":null}),
    ];
    let has_kimi = |offers: &[StartOffer]| offers.iter().any(|o| o.provider == Provider::Kimi);
    let (open, mut closed) = (starts(Access::OPEN), starts(Access::BUILT_IN));
    let offers = open.offers_by(&sessions, By::Agent);
    assert!(has_kimi(&offers));
    assert!(!has_kimi(&closed.offers_by(&sessions, By::Agent)));
    assert!(!has_kimi(&closed.offers_for(&sessions)));
    assert!(!has_kimi(&closed.update_offers(&sessions)));

    let request = StartRequest {
        images: Vec::new(),
        provider: Provider::Kimi,
        request_id: REQUEST.into(),
        text: "Port the parser".into(),
        folder: "~/project".into(),
        title: None,
        model: None,
        reasoning_effort: None,
        app: None,
        permission: None,
    };
    for refused in [
        closed.start_as(request.clone(), &offers, By::Agent),
        closed.start_with(request.clone(), &offers),
        closed.start(request.clone()),
    ] {
        let Err(Failure::Unsupported(reason)) = refused else {
            panic!("{refused:?}");
        };
        // Off until the person turns on Kimi Code's KAP route.
        assert_eq!(reason, "This is off for kimi until the person at this computer turns on a route to it in Agent HUD (Settings → Agents), which says first what the route risks");
    }
    assert!(fake.log().is_empty(), "{:?}", fake.log());

    let started = open.start_as(request.clone(), &offers, By::Agent).unwrap();
    assert_eq!(started.state, "started");
    for by in ANYONE {
        let again = closed.start_as(request.clone(), &[], by).unwrap();
        assert_eq!(again.session_id, started.session_id, "{by:?}");
    }
    assert_eq!(
        closed.start(request).unwrap().session_id,
        started.session_id
    );
    assert_eq!(fake.count("new session_1"), 1, "{:?}", fake.log());
    assert_eq!(fake.count("new session_2"), 0, "{:?}", fake.log());
    kimi.stop();
}
