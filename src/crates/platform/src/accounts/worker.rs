//! The account scheduler: dispatches due provider readings concurrently up to
//! `MAX_CONCURRENT_READS` (at most one in-flight read per provider), sharing
//! `CollectionGate` among account readers while never overlapping a local
//! collection pass.
use super::{
    restart_copy, settle::settle, status, AccountContext, CollectionGate, PageReading, Providers,
    Shared,
};
use agent_hud_agents as agents;
use agents::account::{Host, Occasion, Provider};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{atomic::Ordering, Arc, PoisonError},
    time::{Duration, Instant},
};

/// Maximum number of distinct provider subscription reads running in parallel.
const MAX_CONCURRENT_READS: usize = 4;

enum Job {
    Account(
        &'static str,
        &'static Provider,
        HashMap<String, Vec<PathBuf>>,
        /// Whether the person asked for it.
        bool,
        /// Whether this reading replaces a missing or restored entry.
        bool,
    ),
    Page(&'static agents::account::StatusPage),
}

pub(super) fn run(
    context: AccountContext,
    shared: Arc<Shared>,
    gate: CollectionGate,
    readers: Providers,
) {
    loop {
        let jobs = {
            let mut state = shared.state.lock().unwrap_or_else(PoisonError::into_inner);
            loop {
                if state.stopped {
                    return;
                }
                let mut pause = Duration::from_secs(300);
                let mut batch = Vec::new();
                let mut slots = MAX_CONCURRENT_READS.saturating_sub(state.in_flight.len());
                if slots > 0 {
                    // Prioritize user-requested and initial/restored readings first.
                    let mut due_candidates = Vec::new();
                    for &facts in readers {
                        let provider = facts.id;
                        if !state.enabled.contains(provider) || state.in_flight.contains(provider) {
                            continue;
                        }
                        let wait = super::schedule::next_read(facts, &state);
                        if wait.is_zero() {
                            let asked = state.asked.contains(provider);
                            let initial = state
                                .entries
                                .get(provider)
                                .is_none_or(|entry| entry.restored);
                            due_candidates.push((!asked, !initial, provider, facts));
                        } else {
                            pause = pause.min(wait);
                        }
                    }
                    due_candidates
                        .sort_by_key(|(not_asked, not_initial, _, _)| (*not_asked, *not_initial));
                    for (_, _, provider, facts) in due_candidates {
                        if slots == 0 {
                            break;
                        }
                        let initial = state
                            .entries
                            .get(provider)
                            .is_none_or(|entry| entry.restored);
                        state.force.remove(provider);
                        let asked = state.asked.remove(provider);
                        state.in_flight.insert(provider);
                        if asked {
                            state.asking.insert(provider);
                        }
                        batch.push(Job::Account(
                            provider,
                            facts,
                            state.account_homes.clone(),
                            asked,
                            initial,
                        ));
                        slots -= 1;
                    }
                }
                // Status pages wait behind any due or running account readings.
                if batch.is_empty() && state.in_flight.is_empty() {
                    for &facts in readers {
                        let Some(status_page) = facts.status.filter(|page| {
                            state.enabled.contains(facts.id)
                                && !state.pages_in_flight.contains(page.url)
                        }) else {
                            continue;
                        };
                        let wait = state
                            .pages
                            .get(status_page.url)
                            .map_or(Duration::ZERO, |read| {
                                status::INTERVAL.saturating_sub(read.attempted.elapsed())
                            });
                        if wait.is_zero() {
                            state.pages_in_flight.insert(status_page.url);
                            batch.push(Job::Page(status_page));
                            break;
                        }
                        pause = pause.min(wait);
                    }
                }
                if !batch.is_empty() {
                    break batch;
                }
                state = shared
                    .wake
                    .wait_timeout(state, pause)
                    .unwrap_or_else(PoisonError::into_inner)
                    .0;
            }
        };
        for job in jobs {
            let job_context = context.clone();
            let job_shared = Arc::clone(&shared);
            let job_gate = Arc::clone(&gate);
            match job {
                Job::Account(provider, facts, homes, asked, initial) => {
                    let homes = Arc::new(homes);
                    let job_homes = Arc::clone(&homes);
                    let spawn = std::thread::Builder::new()
                        .name(format!("agenthud-acct-{provider}"))
                        .spawn(move || {
                            run_account(
                                job_context,
                                job_shared,
                                job_gate,
                                provider,
                                facts,
                                job_homes,
                                asked,
                                initial,
                            )
                        });
                    if spawn.is_err() {
                        run_account(
                            context.clone(),
                            Arc::clone(&shared),
                            Arc::clone(&gate),
                            provider,
                            facts,
                            homes,
                            asked,
                            initial,
                        );
                    }
                }
                Job::Page(page) => {
                    let spawn = std::thread::Builder::new()
                        .name("agenthud-status-page".into())
                        .spawn(move || run_page(job_context, job_shared, job_gate, page));
                    if spawn.is_err() {
                        run_page(
                            context.clone(),
                            Arc::clone(&shared),
                            Arc::clone(&gate),
                            page,
                        );
                    }
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn run_account(
    context: AccountContext,
    shared: Arc<Shared>,
    gate: CollectionGate,
    provider: &'static str,
    facts: &'static Provider,
    homes: Arc<HashMap<String, Vec<PathBuf>>>,
    asked: bool,
    initial: bool,
) {
    let route = || agents::access::Access::BUILT_IN.route(provider);
    let on = route();
    let attempted = Instant::now();
    let attempted_ms = chrono::Utc::now().timestamp_millis();
    let source;
    let result = {
        let _turn = gate.read_account();
        if context.cancelled.load(Ordering::Acquire) {
            finish_in_flight(&shared, provider);
            return;
        }
        let mut reading_context = context.clone();
        reading_context.account_homes = (*homes).clone();
        source = reading_context.quota_source(provider);
        let level = reading_context.quota_reading(provider);
        if level == agents::account::QuotaReading::Off {
            let mut off = agents::account::Reading::empty(facts.id);
            off.notice = Some(agents::account::quota_reading::off_notice());
            Ok(off)
        } else {
            reading_context.occasion = if asked {
                Occasion::Asked
            } else {
                Occasion::Schedule
            };
            agents::account::ways::read_from(facts, &reading_context, source.as_deref())
        }
    };
    let (waker, copy) = {
        let mut state = shared.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.in_flight.remove(provider);
        state.asking.remove(provider);
        shared.wake.notify_all();
        if state.stopped {
            return;
        }
        if state.account_homes.get(provider) != homes.get(provider) {
            return;
        }
        if on != route() || source != context.quota_source(provider) {
            return;
        }
        let empty = agents::account::Reading::empty(facts.id);
        let read = result
            .as_ref()
            .ok()
            .filter(|r| {
                r.failure.is_none()
                    || !agents::account::names_none(r)
                    || !r.billing.is_empty()
                    || source.is_some()
            })
            .or(state.entries.get(facts.id).map(|entry| &entry.reading))
            .unwrap_or(&empty);
        let pace = super::schedule::pace_of(&state.paces, facts.id, read);
        let spread = agents::account::pace::draw(pace).as_secs();
        settle(
            &mut state.entries,
            facts,
            source.as_deref(),
            result,
            (attempted, attempted_ms),
            spread,
        );
        // Save promptly on user refresh, when an initial/restored sweep wraps
        // up, or once SAVE_INTERVAL has elapsed since the previous snapshot.
        let initial_sweep_done = initial
            && state.in_flight.is_empty()
            && state.enabled.iter().all(|id| {
                state
                    .entries
                    .get(id.as_str())
                    .is_none_or(|entry| !entry.restored)
            });
        let should_save = asked
            || initial_sweep_done
            || state
                .last_saved
                .is_none_or(|at| at.elapsed() >= restart_copy::SAVE_INTERVAL);
        let copy = should_save.then(|| {
            state.last_saved = Some(Instant::now());
            restart_copy::copy(&state.entries, &state.account_homes)
        });
        (state.waker.clone(), copy)
    };
    if let Some(copy) = copy {
        restart_copy::save(&context.data_dir, &copy);
    }
    if let Some(waker) = waker {
        waker();
    }
}

fn finish_in_flight(shared: &Shared, provider: &'static str) {
    let mut state = shared.state.lock().unwrap_or_else(PoisonError::into_inner);
    state.in_flight.remove(provider);
    state.asking.remove(provider);
    shared.wake.notify_all();
}

fn run_page(
    context: AccountContext,
    shared: Arc<Shared>,
    gate: CollectionGate,
    page: &'static agents::account::StatusPage,
) {
    let attempted = Instant::now();
    let summary = {
        let _turn = gate.read_account();
        if context.cancelled.load(Ordering::Acquire) {
            let mut state = shared.state.lock().unwrap_or_else(PoisonError::into_inner);
            state.pages_in_flight.remove(page.url);
            shared.wake.notify_all();
            return;
        }
        status::read(&context.http, page.url)
    };
    let waker = {
        let mut state = shared.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.pages_in_flight.remove(page.url);
        shared.wake.notify_all();
        if state.stopped {
            return;
        }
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
}
