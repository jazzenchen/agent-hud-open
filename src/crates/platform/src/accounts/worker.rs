//! The worker: one reading at a time, of an account or a status page, each
//! under the collection gate, saving the restart copy as readings land.
use super::{
    restart_copy, settle::settle, status, AccountContext, CollectionGate, PageReading, Providers,
    Shared,
};
use agent_hud_agents as agents;
use agents::account::{Host, Occasion, Provider};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::{atomic::Ordering, Arc, PoisonError},
    time::{Duration, Instant},
};

/// UsageRefresh.accountStepBudget: after this long of back-to-back readings the
/// worker waits as long again, so a local pass is not held behind the queue.
const STEP_BUDGET: Duration = Duration::from_secs(1);

/// What the worker does next: read a provider's account, or a status page.
enum Job {
    Account(
        &'static str,
        &'static Provider,
        HashMap<String, Vec<PathBuf>>,
        /// Whether the person asked for it.
        bool,
        Option<u64>,
    ),
    Page(&'static agents::account::StatusPage),
    HookReview(HashMap<String, Vec<PathBuf>>, HashSet<PathBuf>),
}

pub(super) fn run(
    context: AccountContext,
    shared: Arc<Shared>,
    gate: CollectionGate,
    readers: Providers,
) {
    let mut burst: Option<Instant> = None;
    let mut resume_at: Option<Instant> = None;
    let mut saved: Option<Instant> = None;
    loop {
        let selected = {
            let mut state = shared.state.lock().unwrap_or_else(PoisonError::into_inner);
            loop {
                if state.stopped {
                    return;
                }
                // Force remains pending until each enabled account satisfies the
                // same 60s request spacing as the original collector.
                let mut pause = Duration::from_secs(300);
                let mut due = None;
                for &facts in readers {
                    let provider = facts.id;
                    if !state.enabled.contains(provider) {
                        continue;
                    }
                    let wait = super::schedule::next_read(facts, &state);
                    if wait.is_zero() {
                        due = Some((provider, facts));
                        break;
                    }
                    pause = pause.min(wait);
                }
                // An ordinary account read may already have answered hooks/list.
                // Only run a separate hook check if it did not.
                if due.is_none() && state.enabled.contains(agents::codex::AGENT.id) {
                    if let Some(answered) = context
                        .hook_reviews
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .take_request()
                    {
                        break Job::HookReview(state.account_homes.clone(), answered);
                    }
                }
                let now = Instant::now();
                // A status page waits behind every account reading that is due.
                let mut page = None;
                if due.is_none() {
                    for &facts in readers {
                        let Some(status) =
                            facts.status.filter(|_| state.enabled.contains(facts.id))
                        else {
                            continue;
                        };
                        let wait = state.pages.get(status.url).map_or(Duration::ZERO, |read| {
                            status::INTERVAL.saturating_sub(read.attempted.elapsed())
                        });
                        if wait.is_zero() {
                            page = Some(status);
                            break;
                        }
                        pause = pause.min(wait);
                    }
                }
                if let Some(at) = resume_at.filter(|at| *at > now) {
                    pause = at - now;
                } else if due.is_some() || page.is_some() {
                    if burst.is_none_or(|started| started.elapsed() < STEP_BUDGET) {
                        resume_at = None;
                        let Some(selected) = due else {
                            break Job::Page(page.expect("a page is due"));
                        };
                        // Consume the request this job serves. A callback arriving
                        // during I/O remains pending for the next permitted pass.
                        state.force.remove(selected.0);
                        let asked = state.asked.remove(selected.0);
                        state.asking = asked.then_some(selected.0);
                        break Job::Account(
                            selected.0,
                            selected.1,
                            state.account_homes.clone(),
                            asked,
                            state.web_versions.get(selected.0).copied(),
                        );
                    }
                    burst = None;
                    resume_at = Some(now + STEP_BUDGET);
                    pause = STEP_BUDGET;
                } else {
                    burst = None;
                }
                state = shared
                    .wake
                    .wait_timeout(state, pause)
                    .unwrap_or_else(PoisonError::into_inner)
                    .0;
            }
        };
        burst.get_or_insert_with(Instant::now);
        let selected = match selected {
            Job::Account(provider, facts, homes, asked, version) => {
                (provider, facts, homes, asked, version)
            }
            Job::HookReview(homes, already_read) => {
                let answered = {
                    let _turn = gate.lock();
                    if context.cancelled()
                        || crate::hooks::paused(&context.data_dir, agents::codex::AGENT.id)
                    {
                        continue;
                    }
                    let mut reading_context = context.clone();
                    reading_context.account_homes = homes;
                    agents::codex::account::check_hooks(&reading_context, &already_read).is_some()
                };
                if answered {
                    let wake = shared
                        .state
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .waker
                        .clone();
                    if let Some(wake) = wake {
                        wake();
                    }
                }
                continue;
            }
            Job::Page(page) => {
                let attempted = Instant::now();
                let summary = {
                    let _turn = gate.lock();
                    if context.cancelled.load(Ordering::Acquire) {
                        return;
                    }
                    status::read(&context.http, page.url)
                };
                let waker = {
                    let mut state = shared.state.lock().unwrap_or_else(PoisonError::into_inner);
                    // A page that could not be read keeps what it said last.
                    let old = state.pages.remove(page.url);
                    let changed = summary.is_some()
                        && old.as_ref().and_then(|old| old.summary.as_ref()) != summary.as_ref();
                    let (checked_at, summary) = match summary {
                        Some(summary) => (Some(chrono::Utc::now().to_rfc3339()), Some(summary)),
                        None => old
                            .map(|old| (old.checked_at, old.summary))
                            .unwrap_or_default(),
                    };
                    state.pages.insert(
                        page.url,
                        PageReading {
                            attempted,
                            checked_at,
                            summary,
                        },
                    );
                    changed.then(|| state.waker.clone()).flatten()
                };
                if let Some(waker) = waker {
                    waker();
                }
                continue;
            }
        };
        // The route the reading is made on, where the person chooses one.
        let route = || agents::access::Access::BUILT_IN.route(selected.0);
        let on = route();
        let level;
        let attempted = Instant::now();
        let attempted_ms = chrono::Utc::now().timestamp_millis();
        // The gate, not the shared state or the Runtime, is held across the I/O.
        // Consent changes take this same gate. Keep it through publication
        // and the whole restart write, including copies made by other readers.
        let turn = gate.lock();
        let source;
        let result = {
            if context.cancelled.load(Ordering::Acquire) {
                return;
            }
            if selected.1.live_web_only {
                let mut state = shared.state.lock().unwrap_or_else(PoisonError::into_inner);
                if state.web_versions.get(selected.0).copied() != selected.4 {
                    state.asking = None;
                    continue;
                }
            }
            let mut reading_context = context.clone();
            reading_context.account_homes = selected.2.clone();
            source = reading_context.quota_source(selected.0);
            level = reading_context.quota_reading(selected.0);
            if level == agents::account::QuotaReading::Off
                && !agents::account::ways::local_only(selected.1, source.as_deref())
            {
                // The reader is not run; a lower level than full is the
                // reader's own to keep to.
                let mut off = agents::account::Reading::empty(selected.1.id);
                off.notice = Some(agents::account::quota_reading::off_notice());
                Ok(off)
            } else {
                reading_context.occasion = if selected.3 {
                    Occasion::Asked
                } else {
                    Occasion::Schedule
                };
                // In the provider's own order, or by the one way chosen.
                agents::account::ways::read_from(selected.1, &reading_context, source.as_deref())
            }
        };
        #[cfg(test)]
        if let Some(pause) = shared.before_publish.get() {
            pause();
        }
        let (waker, copy) = {
            let mut state = shared.state.lock().unwrap_or_else(PoisonError::into_inner);
            if state.stopped {
                return;
            }
            state.asking = None;
            // A sign-out or disable may have happened during the request.
            if state.web_versions.get(selected.0).copied() != selected.4 {
                continue;
            }
            // A queued job may have lost consent or its home before taking the gate.
            if !state.enabled.contains(selected.0)
                || state.account_homes.get(selected.0) != selected.2.get(selected.0)
            {
                continue;
            }
            // Changing the route, source or reading level schedules a new reading.
            // Discard the old result so it cannot repopulate the cleared entry.
            if on != route()
                || source != context.quota_source(selected.0)
                || level != context.quota_reading(selected.0)
            {
                continue;
            }
            // The next reading's spread, within the pace of the way it read.
            let empty = agents::account::Reading::empty(selected.1.id);
            let read = result
                .as_ref()
                .ok()
                // A failure carrying only diagnostics has no clock of its own.
                .filter(|r| {
                    r.failure.is_none()
                        || !agents::account::names_none(r)
                        || !r.billing.is_empty()
                        || source.is_some()
                })
                .or(state.entries.get(selected.1.id).map(|entry| &entry.reading))
                .unwrap_or(&empty);
            let pace = super::schedule::pace_of(&state.paces, selected.1.id, read);
            let spread = agents::account::pace::draw(pace).as_secs();
            settle(
                &mut state.entries,
                selected.1,
                source.as_deref(),
                result,
                (attempted, attempted_ms),
                spread,
            );
            // A reading the person asked for is kept at once, so a restart
            // right after it does not fall back to what was there before.
            let asked = selected.3;
            let copy = (asked
                || saved.is_none_or(|at| at.elapsed() >= restart_copy::SAVE_INTERVAL))
            .then(|| restart_copy::copy(&state.entries, &state.account_homes));
            (state.waker.clone(), copy)
        };
        #[cfg(test)]
        if let Some(pause) = shared.before_save.get() {
            pause();
        }
        if let Some(copy) = copy {
            saved = Some(Instant::now());
            restart_copy::save(&context.data_dir, &copy);
        }
        drop(turn);
        if let Some(waker) = waker {
            waker();
        }
    }
}
