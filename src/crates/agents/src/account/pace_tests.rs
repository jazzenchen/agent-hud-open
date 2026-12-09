use super::*;
use serde_json::json;

#[test]
fn defaults_are_the_safest_step_for_each_clock() {
    assert_eq!(default("codex").every, Every::M3);
    assert_eq!(default(CLAUDE_DESKTOP).every, Every::M5);
    assert_eq!(default(ANTIGRAVITY_USAGE).every, Every::Manual);
    assert!(default("codex").spread);
}

#[test]
fn the_default_step_keeps_the_schedule_it_always_had() {
    let pace = default("claude");
    assert_eq!(pace.interval(), Some(Duration::from_secs(180)));
    assert_eq!(pace.running(), Some(Duration::from_secs(120)));
    assert_eq!(pace.spacing(), Duration::from_secs(60));
    assert_eq!(pace.spread_most(), Duration::from_secs(60));
}

#[test]
fn the_spread_shrinks_as_the_step_grows_and_turns_off() {
    let share = |every| {
        let pace = Pace {
            every,
            spread: true,
        };
        pace.spread_most().as_secs_f64() / pace.interval().unwrap().as_secs_f64()
    };
    assert!(share(Every::M3) > share(Every::M15));
    assert!(share(Every::M15) > share(Every::H1));
    let hour = Pace {
        every: Every::H1,
        spread: true,
    };
    assert_eq!(hour.spread_most(), Duration::from_secs(300));
    let off = Pace {
        spread: false,
        ..hour
    };
    assert_eq!(off.spread_most(), Duration::ZERO);
    assert_eq!(draw(off), Duration::ZERO);
    assert!(draw(hour) <= Duration::from_secs(300));
}

#[test]
fn manual_reads_on_no_timer() {
    let pace = Pace {
        every: Every::Manual,
        spread: true,
    };
    assert_eq!(pace.interval(), None);
    assert_eq!(pace.running(), None);
    assert_eq!(pace.spread_most(), Duration::ZERO);
}

#[test]
fn a_setting_names_steps_and_leaves_the_rest_default() {
    let setting = json!({"codex": {"every": "15s"}, "antigravity.usage": {"spread": false}});
    assert_eq!(pace(&setting, "codex").every, Every::S15);
    assert!(pace(&setting, "codex").spread);
    let usage = pace(&setting, ANTIGRAVITY_USAGE);
    assert_eq!(usage.every, Every::Manual);
    assert!(!usage.spread);
    assert_eq!(pace(&setting, "kimi"), default("kimi"));
    assert!(valid(&setting));
    assert!(!valid(&json!({"codex": {"every": "2m"}})));
    assert!(!valid(&json!({"codex": {"often": "1m"}})));
    assert!(!valid(&json!({"codex": "1m"})));
}

#[test]
fn a_reading_is_paced_by_the_clock_of_the_way_that_made_it() {
    assert_eq!(clock_of("antigravity", Some("usage")), ANTIGRAVITY_USAGE);
    assert_eq!(
        clock_of("antigravity", Some("languageServer")),
        "antigravity"
    );
    assert_eq!(clock_of("codex", None), "codex");
    let mut reading = crate::account::Reading::empty("antigravity");
    assert_eq!(clock_of_reading("antigravity", &reading), "antigravity");
    reading.account = Some(json!({"readFrom": {"id": "usage"}}));
    assert_eq!(clock_of_reading("antigravity", &reading), ANTIGRAVITY_USAGE);
}
