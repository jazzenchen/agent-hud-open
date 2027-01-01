//! When each provider's next reading is due.
use super::{date_ms, Control, Entry};
use agent_hud_agents::account::Provider;
use std::time::{Duration, Instant};

/// Retries after failed readings wait 60 s, then twice as long each time,
/// up to this.
pub(super) const MOST_BACKOFF: Duration = Duration::from_secs(15 * 60);
/// A failure that passes by itself (`Unread::Transient`: no client service
/// yet, a dropped connection) waits no longer than this, whatever the count:
/// a client that starts after the app would otherwise keep its last reading,
/// shown as failed, for a quarter of an hour after its service came up.
pub(super) const MOST_TRANSIENT_BACKOFF: Duration = Duration::from_secs(5 * 60);

/// How long after a failed reading the next one waits, by how many failed in
/// a row and by what kind of failure the last one was.
fn backoff(failures: u32, most: Duration) -> Duration {
    Duration::from_secs(60)
        .saturating_mul(1u32 << failures.saturating_sub(1).min(10))
        .min(most)
}
/// Never: the wait of a provider read only on Refresh, with nothing forcing
/// it. Long, and far from overflowing an `Instant`.
const NEVER: Duration = Duration::from_secs(365 * 86_400);
/// How long a turn's end waits before its reading, at the least: ends that
/// follow within it put the reading off again, so turns that end together
/// are read once.
const SETTLE_MS: i64 = 5_000;

/// TRAE CN's metering is read through its account reading: while one of its
/// turns is live (the hook heard it running, or the last reading still
/// carries a running turn or one awaiting its post-settle check) its clock is
/// 15 s, at most ~23 s with the bounded spread, and never closer than 12 s.
/// A provider set to Refresh only keeps its manual clock, and a failed reading
/// keeps its backoff: neither is overridden here.
const TRAE_LIVE_INTERVAL: Duration = Duration::from_secs(15);
const TRAE_LIVE_SPACING: Duration = Duration::from_secs(12);
const TRAE_LIVE_SPREAD_SECS: u64 = 8;

/// Whether TRAE CN has a live turn to show: its session hook says one runs,
/// or the account reading itself still reports a running or settling turn.
fn trae_live(entry: &Entry, state: &Control) -> bool {
    state.running.contains("trae-cn")
        || entry.reading.session_records.iter().any(|row| {
            row["state"] == "running" || row["settling"] == true || row["backfillPending"] == true
        })
}

/// A missing restart copy must not trigger an unsolicited manual reading.
pub(super) fn next_read(facts: &Provider, state: &Control) -> Duration {
    if let Some(entry) = state.entries.get(facts.id) {
        return due_after(facts, entry, state);
    }
    if waits_for_refresh(facts, state) {
        NEVER
    } else {
        Duration::ZERO
    }
}

/// With no sample yet, use the same clock in the worker and in Settings.
pub(super) fn waits_for_refresh(facts: &Provider, state: &Control) -> bool {
    let empty = agent_hud_agents::account::Reading::empty(facts.id);
    state.asking != Some(facts.id)
        && !state.force.contains(facts.id)
        && pace_of(&state.paces, facts.id, &empty).interval().is_none()
}

/// When a provider's next reading is due, at its pace (`Pace`): every
/// step, two thirds of it while a turn of its sources runs (120 s and 180 s
/// at the default 3 minutes), and 5–15 s after the last of its sources'
/// turns that ended since the last reading. Every interval waits the
/// reading's spread past it (`pace::Pace::spread_most`, drawn again after
/// every reading), so providers keep out of step with each other and with
/// the vendor's clock; no reading follows another within a third of the
/// step (60 s at the default) unless the person asked for it. A provider
/// read only on Refresh has no timer, no retries and no reading after a
/// turn: it reads when the person asks, or a setting or a sign-in forces it.
pub(super) fn due_after(facts: &Provider, entry: &Entry, state: &Control) -> Duration {
    let provider = facts.id;
    let pace = pace_of(&state.paces, provider, &entry.reading);
    let live = provider == "trae-cn" && trae_live(entry, state);
    let forced = state.force.contains(provider);
    let manual = pace.interval().is_none();
    if entry.restored && !(manual && !forced) {
        return Duration::ZERO;
    }
    let elapsed = entry.attempted.elapsed();
    // What the service asked holds even for a refresh the user asked for.
    let asked = entry.retry_at.map_or(Duration::ZERO, |at| {
        at.saturating_duration_since(Instant::now())
    });
    // A refresh the person asked for is not held back by the last reading.
    let spacing = if state.asked.contains(provider) {
        Duration::ZERO
    } else {
        let floor = if live {
            pace.spacing().min(TRAE_LIVE_SPACING)
        } else {
            pace.spacing()
        };
        floor.saturating_sub(elapsed)
    };
    if manual && !forced {
        return NEVER;
    }
    let now = chrono::Utc::now().timestamp_millis();
    let resets = entry
        .reading
        .quotas
        .iter()
        .filter_map(|row| row["resetAt"].as_str().and_then(date_ms))
        .collect::<Vec<_>>();
    let sources = facts.sources();
    let running = sources.iter().any(|source| state.running.contains(*source));
    // The last of its sources' turns that ended since the last reading is read
    // 5 s plus a sixth of the spread after it ended (5–15 s at the default):
    // the vendor has the last call on its books by then, a turn that ends
    // meanwhile puts the reading off again, and the providers one turn's end
    // makes due are not read back to back. Turns that keep ending still wait
    // no longer than the interval below.
    let after_finish = sources
        .iter()
        .filter_map(|source| state.finished.get(*source))
        .filter(|at| **at > entry.attempted_ms)
        .max()
        .map(|at| {
            let settled = at + SETTLE_MS + entry.spread as i64 * 1000 / 6;
            Duration::from_millis((settled - now).max(0) as u64)
        });
    // After failed readings the next try backs off, whatever the interval;
    // a refresh the user asked for tries at once, and a turn ending as above
    // (signing in again and working is how many failures end).
    if entry.failures > 0 {
        let most = if matches!(
            entry.failure,
            Some(agent_hud_agents::account::Unread::Transient { .. })
        ) {
            MOST_TRANSIENT_BACKOFF
        } else {
            MOST_BACKOFF
        };
        let mut retry = if forced {
            Duration::ZERO
        } else {
            backoff(entry.failures, most).saturating_sub(elapsed)
        };
        if let Some(after) = after_finish {
            retry = retry.min(after);
        }
        return retry.max(spacing).max(asked);
    }
    if forced {
        return spacing.max(asked);
    }
    let every = if live {
        Some(TRAE_LIVE_INTERVAL)
    } else if running {
        pace.running()
    } else {
        pace.interval()
    }
    .unwrap_or(NEVER);
    let spread = if live {
        entry.spread.min(TRAE_LIVE_SPREAD_SECS)
    } else {
        entry.spread
    };
    let mut pause = (every + Duration::from_secs(spread)).saturating_sub(elapsed);
    if let Some(after) = after_finish {
        pause = pause.min(after);
    }
    for reset in resets
        .into_iter()
        .filter(|reset| *reset > entry.attempted_ms)
    {
        pause = pause.min(Duration::from_millis(
            (reset + entry.spread as i64 * 1000 - now).max(0) as u64,
        ));
    }
    // Account requests are never closer than the spacing.
    pause.max(spacing).max(asked)
}

/// The pace `provider` reads at: that of the clock of the way it was last
/// read through (`pace::clock_of_reading`), as the settings name it.
pub(super) fn pace_of(
    paces: &std::collections::HashMap<String, agent_hud_agents::account::Pace>,
    provider: &'static str,
    reading: &agent_hud_agents::account::Reading,
) -> agent_hud_agents::account::Pace {
    let clock = agent_hud_agents::account::pace::clock_of_reading(provider, reading);
    paces
        .get(clock)
        .copied()
        .unwrap_or_else(|| agent_hud_agents::account::pace::default(clock))
}
