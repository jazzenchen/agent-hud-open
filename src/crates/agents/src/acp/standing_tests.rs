use super::*;
use Runner::*;

fn hook(runner: Option<Runner>, process: Option<&str>) -> Hook {
    Hook {
        id: None,
        runner,
        process: process.map(str::to_owned),
    }
}

fn began(runner: impl Into<Option<Runner>>) -> Event {
    Event::Began(hook(runner.into(), Some("p1")))
}

fn ended(runner: impl Into<Option<Runner>>) -> Event {
    Event::Ended(hook(runner.into(), Some("p1")))
}

/// The session after `events`, one a minute from 1 on.
fn after(events: impl IntoIterator<Item = Event>) -> Standing {
    let mut standing = Standing::default();
    for (minute, event) in (1..).zip(events) {
        standing.note(event, minute * 60_000);
    }
    standing
}

/// Whether `standing` is proven where the log's latest prompt came in
/// `minute` and the desktop app marked none.
fn proven(standing: &Standing, minute: i64) -> bool {
    standing.proven(&Prompted {
        at: Some(minute * 60_000),
        desktop_at: None,
    })
}

#[test]
fn a_turn_is_the_command_lines_by_either_hook_and_by_none_is_nobodys() {
    for (first, last, expected) in [
        // At both, at the first only, at the last only, at neither.
        (Some(Cli), Some(Cli), true),
        (Some(Cli), None, true),
        (None, Some(Cli), true),
        (None, None, false),
        // And where they disagree, whichever way.
        (Some(Cli), Some(Other), false),
        (Some(Other), Some(Cli), false),
        (Some(Cli), Some(AgentHud), false),
        (Some(AgentHud), Some(Cli), false),
        (Some(Other), None, false),
        (Some(Other), Some(Other), false),
    ] {
        let standing = after([began(first), ended(last)]);
        assert_eq!(proven(&standing, 1), expected, "{first:?} {last:?}");
    }
    // Its first hook is proof until the last comes, as after an interrupt.
    assert!(proven(&after([began(Cli)]), 1));
    assert!(!proven(&after([began(None)]), 1));
    assert!(proven(&after([ended(Cli)]), 1));
    assert!(!proven(&after([ended(None)]), 1));
}

#[test]
fn a_last_hook_without_proof_is_the_firsts_only_from_the_same_process() {
    for (first, last, expected) in [
        (Some("p1"), Some("p1"), true),
        (Some("p1"), Some("p2"), false),
        (Some("p1"), None, false),
        (None, Some("p1"), false),
        // Two that could not be read are not the same.
        (None, None, false),
    ] {
        let first = Event::Began(hook(Some(Cli), first));
        let last = Event::Ended(hook(None, last));
        assert_eq!(proven(&after([first, last]), 1), expected);
    }
    // The turn before is over: its first hook says nothing of the next.
    let standing = after([began(Cli), ended(Cli), ended(None)]);
    assert!(!proven(&standing, 1));
}

/// An interrupted turn has no last hook. The next turn's first is its own.
#[test]
fn a_turn_that_never_ended_says_nothing_of_the_next() {
    let next = || [began(Cli), ended(Cli)];
    for interrupted in [Some(Other), None, Some(AgentHud)] {
        let turns = [began(interrupted)].into_iter().chain(next());
        assert!(proven(&after(turns), 3), "{interrupted:?}");
        // One whose first hook did not run is taken for the other's end.
        let standing = after([began(interrupted), ended(Cli)]);
        assert_eq!(proven(&standing, 2), interrupted.is_none());
    }
    let other = after([began(Cli), began(Other), ended(Other)]);
    assert!(!proven(&other, 3));
}

#[test]
fn agent_huds_own_turn_leaves_whose_the_session_is() {
    let own = || [Event::Sent, began(AgentHud), ended(AgentHud)];
    let none = || [Event::Sent, began(AgentHud), ended(None)];
    for own in [own(), none()] {
        let cli = [began(Cli), ended(Cli)].into_iter().chain(own.clone());
        assert!(proven(&after(cli), 5));
        for other in [Some(Other), None] {
            let other = [began(Cli), ended(Cli), began(other), ended(other)];
            let standing = after(other.into_iter().chain(own.clone()));
            assert!(!proven(&standing, 7), "{standing:?}");
        }
        // Nor does it prove one nothing else is known of.
        assert!(!proven(&after(own), 3));
    }
}

#[test]
fn a_session_agent_hud_started_is_proven_until_another_client_uses_it() {
    let own = [began(AgentHud), Event::Started, ended(AgentHud)];
    assert!(proven(&after(own.clone()), 1));
    // Where ACP turns run no hooks, its own prompts are known by its sends.
    assert!(proven(&after([Event::Started, Event::Sent]), 2));
    for (other, expected) in [(Some(Cli), true), (Some(Other), false), (None, false)] {
        let used = own.clone().into_iter().chain([began(other), ended(other)]);
        let mut standing = after(used);
        assert_eq!(proven(&standing, 4), expected, "{other:?}");
        // Another of Agent HUD's own does not bring the proof back.
        standing.note(Event::Sent, 6 * 60_000);
        assert_eq!(proven(&standing, 6), expected, "{other:?}");
    }
}

#[test]
fn a_prompt_nothing_saw_leaves_no_proof() {
    let standing = after([began(Cli), ended(Cli)]);
    assert!(proven(&standing, 1) && proven(&standing, 2));
    let at = |at| Prompted {
        at: Some(at),
        desktop_at: None,
    };
    // None may follow a turn's end; the one a turn began with may be
    // logged a moment after its hook ran.
    assert!(!standing.proven(&at(2 * 60_000 + 1)));
    let begun = after([began(Cli)]);
    assert!(begun.proven(&at(60_000 + LOGGED_WITHIN)));
    assert!(!begun.proven(&at(60_000 + LOGGED_WITHIN + 1)));
    let sent = after([began(Cli), ended(Cli), Event::Sent]);
    assert!(sent.proven(&at(3 * 60_000 + LOGGED_WITHIN)));
    assert!(!sent.proven(&at(3 * 60_000 + LOGGED_WITHIN + 1)));
    // A log not read for its prompts says nothing.
    assert!(!standing.proven(&Prompted::default()));
    assert!(!proven(&Standing::default(), 1));
}

/// Agent HUD's own prompt carries no mark, so the latest prompt alone would
/// hide one the desktop app marked before it.
#[test]
fn a_prompt_the_desktop_app_marked_since_is_not_hidden_by_a_later_one() {
    let cli = after([began(Cli), ended(Cli), Event::Sent]);
    let started = after([Event::Started, Event::Sent]);
    for (standing, since, last) in [(cli, 2, 3), (started, 1, 2)] {
        let marked = |at: i64, desktop: i64| {
            standing.proven(&Prompted {
                at: Some(at),
                desktop_at: Some(desktop),
            })
        };
        let (since, last) = (since * 60_000, last * 60_000);
        assert!(marked(last, since - 1), "before the proof");
        assert!(!marked(last, since));
        assert!(!marked(last, since + 1));
        // The latest is marked, whenever the proof came.
        assert!(!marked(since - 1, since - 1));
    }
}

#[test]
fn a_hook_noted_late_takes_proof_away_and_gives_none() {
    for (runner, expected) in [
        (Some(Cli), true),
        (Some(AgentHud), true),
        (Some(Other), false),
        (None, false),
    ] {
        let mut standing = after([began(Cli), ended(Cli)]);
        standing.note(began(runner), 60_000 + 1);
        assert_eq!(proven(&standing, 1), expected, "{runner:?}");
    }
    let mut standing = after([began(Other), ended(Other)]);
    standing.note(ended(Cli), 60_000);
    assert!(!proven(&standing, 1));
}

#[test]
fn it_reads_back_as_it_was_kept() {
    let standing = after([Event::Started, began(Cli)]);
    let kept = serde_json::to_string(&standing).unwrap();
    assert_eq!(serde_json::from_str::<Standing>(&kept).unwrap(), standing);
    // What is missing is not known.
    let empty = serde_json::from_str::<Standing>("{}").unwrap();
    assert_eq!(empty, Standing::default());
}

#[test]
fn the_origin_rule_says_who_ran_a_hook() {
    let origin = |category, app| Origin {
        category,
        app,
        ..Origin::unsupported()
    };
    let cli = origin(Some(Category::Cli), None);
    assert_eq!(Runner::of(&cli), Some(Cli));
    let own = origin(Some(Category::Desktop), Some(AGENT_HUD));
    assert_eq!(Runner::of(&own), Some(AgentHud));
    for category in [Category::Desktop, Category::Sdk, Category::Ide] {
        let other = origin(Some(category), Some("kimi"));
        assert_eq!(Runner::of(&other), Some(Other), "{category:?}");
    }
    assert_eq!(Runner::of(&Origin::unsupported()), None);
}

/// When the stop below ran, and the prompt its message begins was logged.
const STOPPED: i64 = 60_000;
const NOTIFIED: i64 = STOPPED + 300;

/// A turn's last hook, with an id of its own.
fn stopped(id: &str, runner: impl Into<Option<Runner>>) -> Event {
    Event::Ended(Hook {
        id: Some(id.into()),
        ..hook(runner.into(), Some("p1"))
    })
}

fn handed_over(id: &str) -> Event {
    Event::HandedOver(id.into())
}

fn at(at: i64) -> Prompted {
    Prompted {
        at: Some(at),
        desktop_at: None,
    }
}

/// The command line's turn whose stop hook, `s1`, hands a message over.
fn cli_stop() -> Standing {
    let mut standing = Standing::default();
    standing.note(began(Cli), STOPPED - 1_000);
    standing.note(stopped("s1", None), STOPPED);
    standing
}

/// Notes the hand-over of `s1` at its stop, which must change nothing.
fn changes_nothing(mut standing: Standing, what: &str) {
    let before = standing.clone();
    standing.note(handed_over("s1"), STOPPED);
    assert_eq!(standing, before, "{what}");
}

/// Kimi runs no hook for the turn a message begins, whose prompt is logged
/// after the stop that handed it over.
#[test]
fn a_hand_over_explains_its_messages_prompt_and_nothing_else() {
    let mut standing = cli_stop();
    assert!(!standing.proven(&at(NOTIFIED)), "nothing explains it yet");
    let before = standing.clone();
    standing.note(handed_over("s1"), STOPPED);
    let expected = Standing {
        seen: STOPPED + LOGGED_WITHIN,
        ..before
    };
    assert_eq!(standing, expected, "only `seen` moved");
    assert!(standing.proven(&at(NOTIFIED)));
    assert!(standing.proven(&at(STOPPED + LOGGED_WITHIN)));
    assert!(!standing.proven(&at(STOPPED + LOGGED_WITHIN + 1)));
    // The desktop app's mark on that prompt, or on one after it.
    for marked in [NOTIFIED, NOTIFIED + 1] {
        for latest in [marked, marked + 1] {
            let prompted = Prompted {
                at: Some(latest),
                desktop_at: Some(marked),
            };
            assert!(!standing.proven(&prompted), "{marked} {latest}");
        }
    }
    // Once more for the same stop.
    changes_nothing(standing.clone(), "two for one stop");
    // The next turn is the command line's as ever, and so is its message's.
    standing.note(began(Cli), 2 * STOPPED);
    standing.note(stopped("s2", Cli), 3 * STOPPED);
    assert!(standing.proven(&at(3 * STOPPED)));
    assert!(!standing.proven(&at(3 * STOPPED + 300)));
    changes_nothing(standing.clone(), "the stop before the last");
    standing.note(handed_over("s2"), 3 * STOPPED);
    assert!(standing.proven(&at(3 * STOPPED + 300)));
    standing.note(began(Other), 4 * STOPPED);
    assert!(!standing.proven(&at(4 * STOPPED)));
}

#[test]
fn a_hand_over_proves_no_session_that_was_not() {
    for turns in [
        vec![stopped("s1", Other)],
        vec![stopped("s1", None)],
        vec![ended(Cli), began(Other), stopped("s1", Other)],
        vec![ended(Cli), began(Cli), stopped("s1", Other)],
        vec![Event::Started, stopped("s1", Other)],
        vec![ended(Other), stopped("s1", AgentHud)],
        vec![stopped("s1", AgentHud)],
    ] {
        let mut standing = Standing::default();
        let last = turns.len() as i64 - 1;
        for (before, turn) in turns.iter().enumerate() {
            standing.note(turn.clone(), STOPPED - last + before as i64);
        }
        standing.note(handed_over("s1"), STOPPED);
        assert_eq!(standing.seen, STOPPED + LOGGED_WITHIN, "{turns:?}");
        for prompt in [1, STOPPED, NOTIFIED] {
            assert!(!standing.proven(&at(prompt)), "{turns:?}");
        }
    }
    changes_nothing(Standing::default(), "nothing noted");
}

/// Another client went on in a session proven the command line's. Its
/// prompt has no mark and its hooks could not be noted, so nothing saw it;
/// then its stop hook handed a message over, which could be noted.
#[test]
fn the_hand_over_of_a_stop_nothing_noted_hides_no_prompt() {
    let unseen = STOPPED - 5_000;
    let proven_before = || {
        let mut standing = Standing::default();
        standing.note(began(Cli), 1_000);
        standing.note(stopped("s0", Cli), 2_000);
        assert!(standing.proven(&at(1_000)));
        assert!(!standing.proven(&at(unseen)));
        standing
    };
    changes_nothing(proven_before(), "its stop was never noted");
    let mut standing = proven_before();
    standing.note(handed_over("s1"), STOPPED);
    for prompt in [unseen, NOTIFIED] {
        assert!(!standing.proven(&at(prompt)), "{prompt}");
    }
    // Nor do its messages' prompts hide it where the command line's stop
    // handed one over before.
    let mut standing = proven_before();
    standing.note(handed_over("s0"), 2_000);
    standing.note(handed_over("s1"), STOPPED);
    assert_eq!(standing.seen, 2_000 + LOGGED_WITHIN);
    assert!(!standing.proven(&at(unseen)));
}

/// Only the very stop that handed it over counts, while it is the latest
/// hook noted: not one at its time, nor of its id at another time.
#[test]
fn a_hand_over_counts_only_for_its_own_stop_while_that_is_the_latest_hook() {
    let after = |events: Vec<(Event, i64)>| {
        let mut standing = cli_stop();
        for (event, at) in events {
            standing.note(event, at);
        }
        standing
    };
    for runner in [Some(Cli), Some(Other), Some(AgentHud), None] {
        for later in [0, 1] {
            let begun = after(vec![(began(runner), STOPPED + later)]);
            // Its own time would explain as much, but it is no stop.
            assert_eq!(begun.ended, None, "{runner:?}");
            changes_nothing(begun, "a begin since");
            let another = after(vec![(stopped("s2", runner), STOPPED + later)]);
            changes_nothing(another, "another stop since");
            let unnamed = after(vec![(ended(runner), STOPPED + later)]);
            changes_nothing(unnamed, "a stop without an id since");
        }
    }
    // Without its stop, a begin at its time is not it.
    let mut begun = Standing::default();
    begun.note(began(Cli), STOPPED);
    changes_nothing(begun, "a begin at its time");
    let mut other = Standing::default();
    other.note(stopped("s2", Cli), STOPPED);
    changes_nothing(other, "another stop at its time");
    let mut at_another = Standing::default();
    at_another.note(stopped("s1", Cli), STOPPED - 1);
    changes_nothing(at_another, "its id at another time");
    let mut unnamed = Standing::default();
    unnamed.note(ended(Some(Cli)), STOPPED);
    changes_nothing(unnamed, "a stop without an id at its time");
    // Its own was noted late, so it was not the latest when it was.
    let mut late = Standing::default();
    late.note(stopped("s2", Cli), STOPPED + 1);
    late.note(stopped("s1", Cli), STOPPED);
    changes_nothing(late, "its stop was late");

    // What is no hook, or is an older one noted late, leaves it the latest.
    // What Agent HUD sent later has explained more already.
    changes_nothing(after(vec![(Event::Sent, STOPPED + 1)]), "a send since");
    changes_nothing(after(vec![(Event::Started, STOPPED)]), "a start since");
    for (runner, expected) in [(Cli, true), (AgentHud, true), (Other, false)] {
        let mut late = after(vec![(began(runner), STOPPED - 500)]);
        late.note(handed_over("s1"), STOPPED);
        assert_eq!(late.proven(&at(NOTIFIED)), expected, "{runner:?}");
    }
    // A begin at its time that came first is its own turn's.
    let mut own = Standing::default();
    own.note(began(Cli), STOPPED);
    own.note(stopped("s1", None), STOPPED);
    own.note(handed_over("s1"), STOPPED);
    assert!(own.proven(&at(NOTIFIED)));
}

/// It is kept between one process and the next, as all of it is.
#[test]
fn a_stop_kept_is_still_told_by_its_id() {
    let kept = serde_json::to_string(&cli_stop()).unwrap();
    let mut standing = serde_json::from_str::<Standing>(&kept).unwrap();
    assert_eq!(standing, cli_stop());
    standing.note(handed_over("s1"), STOPPED);
    assert!(standing.proven(&at(NOTIFIED)));
}
