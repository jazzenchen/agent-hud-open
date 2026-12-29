//! How often each of Agent HUD's reading clocks reads on its own, chosen in
//! Settings (`quotaPace`), and whether each reading is moved by a random
//! spread.
//!
//! A clock is a provider's own schedule (its id: `claude`, `codex`), or a
//! way that keeps a pace apart from it (`WAY_CLOCKS`): the Claude desktop
//! app's sign-in, and Antigravity's `agy /usage`. A provider reads through
//! one way at a time, so its schedule follows the clock of the way that
//! read it last (`clock_of_reading`), and Settings shows that one clock
//! alone (owner, 2026-12-09). Each is read every `Every` step, from 15 s to
//! an hour, or only when the person presses Refresh (`Manual`). Each
//! defaults to the safest step for it (`default`).
//!
//! The spread moves a reading later, never sooner, by up to a share of the
//! step that falls as the step grows: a third up to 3 minutes, five minutes
//! at an hour (owner, 2026-12-09). While a turn of the provider's runs, and
//! a few seconds after one ends, it is read sooner, as before the setting:
//! at two thirds of the step, and never within a third of it of the last
//! reading (`Pace::running`, `Pace::spacing`). At the default 3 minutes
//! that is the 2-minute pace and 60-s spacing the schedule always had.
use serde_json::Value;
use std::collections::HashMap;
use std::time::Duration;

/// The setting key: an object from a clock's id to `{"every", "spread"}`,
/// either left out for its default.
pub const SETTING: &str = "quotaPace";

/// The ways that keep a pace of their own, by clock id: the provider they
/// belong to, and their way's id (`ways::Way::id`).
pub const WAY_CLOCKS: &[(&str, &str, &str)] = &[
    (CLAUDE_DESKTOP, "claude", "desktop"),
    (ANTIGRAVITY_USAGE, "antigravity", "usage"),
];
/// Asking with the Claude desktop app's sign-in (`claude::desktop_pace`).
pub const CLAUDE_DESKTOP: &str = "claude.desktop";
/// The Antigravity CLI quota command (`antigravity::usage`).
pub const ANTIGRAVITY_USAGE: &str = "antigravity.usage";

/// A step of the slider, left to right.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Every {
    S15,
    S30,
    M1,
    M3,
    M5,
    M15,
    M30,
    H1,
    Manual,
}

/// Each step: its saved name, its length and the most its spread adds, in
/// seconds (owner, 2026-12-09: the larger the step, the smaller its share).
const STEPS: &[(Every, &str, u64, u64)] = &[
    (Every::S15, "15s", 15, 5),
    (Every::S30, "30s", 30, 10),
    (Every::M1, "1m", 60, 20),
    (Every::M3, "3m", 180, 60),
    (Every::M5, "5m", 300, 90),
    (Every::M15, "15m", 900, 180),
    (Every::M30, "30m", 1_800, 240),
    (Every::H1, "1h", 3_600, 300),
    (Every::Manual, "manual", 0, 0),
];

impl Every {
    pub const ALL: [Every; 9] = [
        Every::S15,
        Every::S30,
        Every::M1,
        Every::M3,
        Every::M5,
        Every::M15,
        Every::M30,
        Every::H1,
        Every::Manual,
    ];
    fn step(self) -> &'static (Every, &'static str, u64, u64) {
        STEPS
            .iter()
            .find(|step| step.0 == self)
            .expect("every step is listed")
    }
    pub fn parse(value: &str) -> Option<Self> {
        STEPS.iter().find(|step| step.1 == value).map(|step| step.0)
    }
    pub fn as_str(self) -> &'static str {
        self.step().1
    }
}

/// How one clock reads: its step, and whether its readings are spread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pace {
    pub every: Every,
    pub spread: bool,
}

impl Pace {
    /// The step's length; none when it reads only on Refresh.
    pub fn interval(self) -> Option<Duration> {
        (self.every != Every::Manual).then(|| Duration::from_secs(self.every.step().2))
    }
    /// The most a reading is moved later; none with the spread off.
    pub fn spread_most(self) -> Duration {
        Duration::from_secs(if self.spread { self.every.step().3 } else { 0 })
    }
    /// The step while a turn of the provider's runs: two thirds of it.
    pub fn running(self) -> Option<Duration> {
        self.interval().map(|every| every * 2 / 3)
    }
    /// How close to the last reading another may come unless the person
    /// asked: a third of the step, 60 s at the default. A clock read only on
    /// Refresh keeps the 60 s for the readings a setting or a sign-in makes.
    pub fn spacing(self) -> Duration {
        self.interval()
            .map_or(Duration::from_secs(60), |every| every / 3)
    }
    pub fn json(self) -> Value {
        serde_json::json!({"every": self.every.as_str(), "spread": self.spread})
    }
}

/// The safest step for `clock`: `agy /usage` only on Refresh (Google's
/// answer on antigravity-cli #2053, and older versions can disturb a
/// running turn); the Claude desktop app's sign-in, another app's, every 5
/// minutes (owner, 2026-11-22); every other clock every 3 minutes, the pace
/// it has always had.
pub fn default(clock: &str) -> Pace {
    let every = match clock {
        ANTIGRAVITY_USAGE | "gemini" => Every::Manual,
        CLAUDE_DESKTOP => Every::M5,
        _ => Every::M3,
    };
    Pace {
        every,
        spread: true,
    }
}

/// `clock`'s pace as `setting` names it; its default for what it leaves out.
pub fn pace(setting: &Value, clock: &str) -> Pace {
    let mut pace = default(clock);
    let saved = &setting[clock];
    if let Some(every) = saved["every"].as_str().and_then(Every::parse) {
        pace.every = every;
    }
    if let Some(spread) = saved["spread"].as_bool() {
        pace.spread = spread;
    }
    pace
}

/// The paces a setting names, by clock id, as `pace` reads them.
pub fn paces(setting: &Value) -> HashMap<String, Pace> {
    setting
        .as_object()
        .into_iter()
        .flatten()
        .map(|(clock, _)| (clock.clone(), pace(setting, clock)))
        .collect()
}

/// The clock that read a row: its way's, where that way keeps its own, else
/// its provider's.
pub fn clock_of<'a>(provider: &'a str, way: Option<&str>) -> &'a str {
    WAY_CLOCKS
        .iter()
        .find(|(_, of, id)| *of == provider && Some(*id) == way)
        .map_or(provider, |(clock, _, _)| clock)
}

/// The clock of the way that made `reading`, as its rows say
/// (`ways::mark`); the provider's own before anything was read.
pub fn clock_of_reading<'a>(provider: &'a str, reading: &super::Reading) -> &'a str {
    let way = reading
        .account
        .iter()
        .chain(&reading.quotas)
        .chain(&reading.billing)
        .find_map(|row| row["readFrom"]["id"].as_str());
    clock_of(provider, way)
}

/// Whether `value` is a valid `quotaPace` setting.
pub fn valid(value: &Value) -> bool {
    value.as_object().is_some_and(|clocks| {
        clocks.len() <= 64
            && clocks.iter().all(|(clock, pace)| {
                !clock.is_empty()
                    && clock.len() <= 64
                    && clock
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
                    && pace.as_object().is_some_and(|pace| {
                        pace.iter().all(|(key, value)| match key.as_str() {
                            "every" => value.as_str().and_then(Every::parse).is_some(),
                            "spread" => value.is_boolean(),
                            _ => false,
                        })
                    })
            })
    })
}

/// A draw within `pace`'s spread, by the clock's own fraction of a second.
pub fn draw(pace: Pace) -> Duration {
    let most = pace.spread_most().as_millis() as u64;
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos() as u64;
    Duration::from_millis(if most == 0 { 0 } else { nanos % (most + 1) })
}

#[cfg(test)]
#[path = "pace_tests.rs"]
mod tests;
