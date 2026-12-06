use super::*;
use crate::split;

/// Every brand names an agent there is, and no engine id twice within it
/// unless the two are told apart by kind.
#[test]
fn every_brand_is_an_agent_with_engines_of_its_own() {
    for brand in ALL {
        assert!(crate::by_id(brand.id).is_some(), "{}", brand.id);
        assert!(std::ptr::eq(by_id(brand.id).unwrap(), *brand));
        for engine in brand.engines {
            let same = |other: &&Engine| other.id == engine.id && other.kind == engine.kind;
            assert_eq!(
                brand.engines.iter().filter(same).count(),
                1,
                "{}",
                engine.id
            );
            // Its id is one Settings saves under: the agent's, or a client's.
            assert_eq!(split::agent_of(engine.id), Some(brand.id), "{}", engine.id);
        }
        for reader in brand.quota {
            assert!(crate::account_provider(reader).is_some(), "{reader}");
        }
    }
}

/// A switch has one id, the brand's and a name, and one brand.
#[test]
fn every_switch_is_its_brands_alone() {
    let mut seen = Vec::new();
    for brand in ALL {
        for switch in brand.switches() {
            assert!(
                switch.id.starts_with(&format!("{}.", brand.id)),
                "{}",
                switch.id
            );
            assert!(!seen.contains(&switch.id), "{}", switch.id);
            seen.push(switch.id);
        }
    }
}

mod picking {
    use super::super::*;
    use crate::Discovery;

    static FIRST: Way = Way::new(Means::Acp, &[Can::Start, Can::Idle, Can::TurnEnd]).own_sessions();
    static SWITCH: Switch = Switch {
        id: "test.service",
        name: String::new,
        line: String::new,
        source: None,
    };
    static SERVICE: Way = Way::new(
        Means::LanguageServer,
        &[Can::Start, Can::Idle, Can::TurnEnd, Can::Stop],
    )
    .behind(&SWITCH);
    static RUN: Way = Way::new(Means::Run, &[Can::Start]);
    static APART: Brand = Brand {
        id: "test",
        name: "Test",
        engines: &[
            Engine {
                kind: Kind::Cli,
                id: "test-cli",
                name: "Test CLI",
                found: &Discovery::NONE,
                ways: &[&FIRST, &SERVICE, &RUN],
                fittings: &[],
            },
            Engine {
                kind: Kind::Desktop,
                id: "test",
                name: "Test Desktop",
                found: &Discovery::NONE,
                ways: &[&SERVICE],
                fittings: &[],
            },
        ],
        sessions: Sessions::Apart,
        agents: None,
        quota: &[],
    };

    fn ask(what: &'static [Can], engine: Option<&'static str>, ours: bool) -> Ask<'static> {
        Ask { what, engine, ours }
    }
    fn all_but(off: Means) -> impl Fn(&'static Engine, &'static Way) -> State {
        move |_, way| match way.switch {
            Some(_) => State::Off,
            None if way.means == off => State::Absent,
            None => State::Ready,
        }
    }

    #[test]
    fn a_new_session_takes_the_first_way_that_is_ready_and_says_what_it_passed() {
        let first = pick(&APART, ask(&[Can::Start], None, false), &|_, way| {
            if way.switch.is_some() {
                State::Off
            } else {
                State::Ready
            }
        });
        assert_eq!(
            (first.means(), first.reason),
            (Some(Means::Acp), Reason::First)
        );
        let next = pick(
            &APART,
            ask(&[Can::Start], None, false),
            &all_but(Means::Acp),
        );
        assert_eq!(
            (next.means(), next.reason),
            (Some(Means::Run), Reason::FellBack)
        );
        assert!(next.reason.degraded());
        let passed: Vec<_> = next.passed.iter().map(|one| (one.means, one.why)).collect();
        assert_eq!(
            passed,
            [
                (Means::Acp, State::Absent),
                (Means::LanguageServer, State::Off)
            ]
        );
    }

    #[test]
    fn a_way_for_its_own_sessions_takes_no_other() {
        let now = |_: &'static Engine, way: &'static Way| {
            if way.switch.is_some() {
                State::Off
            } else {
                State::Ready
            }
        };
        let ours = pick(&APART, ask(&[Can::Idle], Some("test-cli"), true), &now);
        assert_eq!(ours.means(), Some(Means::Acp));
        let theirs = pick(&APART, ask(&[Can::Idle], Some("test-cli"), false), &now);
        assert_eq!((theirs.means(), theirs.reason), (None, Reason::Off));
        // With the switch on, the service takes what the server cannot.
        let on = pick(
            &APART,
            ask(&[Can::Idle], Some("test-cli"), false),
            &|_, _| State::Ready,
        );
        assert_eq!(
            (on.means(), on.reason),
            (Some(Means::LanguageServer), Reason::FellBack)
        );
    }

    #[test]
    fn engines_that_keep_their_sessions_apart_never_stand_in() {
        // The desktop app's session, its only way absent: the command line
        // has the same way and is not asked.
        let none = pick(
            &APART,
            ask(&[Can::Stop], Some("test"), false),
            &|engine, _| {
                if engine.id == "test" {
                    State::Absent
                } else {
                    State::Ready
                }
            },
        );
        assert_eq!((none.means(), none.reason), (None, Reason::NothingReady));
        // Nobody knows whose it is, and both do it: the first that is ready.
        let either = pick(&APART, ask(&[Can::Stop], None, false), &|_, _| State::Ready);
        assert_eq!(either.means(), Some(Means::LanguageServer));
        assert_eq!(
            pick(&APART, ask(&[Can::Steer], None, false), &|_, _| {
                State::Ready
            })
            .reason,
            Reason::CannotDo
        );
    }
}

mod between_agents {
    use super::super::agents::*;
    use serde_json::json;

    /// Every agent takes them on a new installation; Claude's own switch
    /// turns Claude off and no other.
    #[test]
    fn every_agent_takes_them_until_its_own_switch_is_turned_off() {
        let new = json!({});
        assert!(allowed("claude", &new) && allowed("cursor", &new));
        let off = json!({"agentSwitches": {"claude.agents": false}});
        assert!(!allowed("claude", &off) && allowed("cursor", &off));
        assert!(any_allowed(&off));
    }

    /// Whoever had the earlier switch off gets nothing opened by an update;
    /// a brand's own switch opens that brand.
    #[test]
    fn the_earlier_switch_is_kept_as_it_stood() {
        let was_on = json!({"agentMessagesEarlier": earlier_of(&json!({"agentMessages": true}))});
        assert!(allowed("claude", &was_on) && allowed("cursor", &was_on));
        let was_off = json!({"agentMessagesEarlier": earlier_of(&json!({}))});
        assert!(!allowed("claude", &was_off) && !allowed("cursor", &was_off));
        assert!(kept_closed(&was_off) && !kept_closed(&was_on) && !any_allowed(&was_off));
        let one = json!({"agentMessagesEarlier": "off", "agentSwitches": {"claude.agents": true}});
        assert!(allowed("claude", &one) && !allowed("cursor", &one));
    }
}

/// Every sentence a choice of engine gives is in the catalogs: a send, a
/// start and list_sessions tell it in the person's language.
#[test]
fn every_reason_naming_a_choice_is_translated() {
    use crate::brand::{Kind, Reason};
    use crate::l10n::{tr_in, Language};
    let reasons = [
        Reason::ChosenCannot,
        Reason::NotChosen,
        Reason::Off,
        Reason::NothingReady,
        Reason::NotOurs,
    ];
    for kind in [Kind::Desktop, Kind::Ide, Kind::Cli] {
        for reason in reasons {
            let words = reason.words_for(Some(kind));
            assert!(words.starts_with("Only the"), "{words}");
            for language in [Language::ZhHans, Language::Ja] {
                assert_ne!(tr_in(language, words), words, "{language:?}: {words}");
            }
        }
    }
    for reason in [Reason::ChosenCannot, Reason::NotChosen] {
        assert_ne!(tr_in(Language::ZhHant, reason.words()), reason.words());
    }
}
