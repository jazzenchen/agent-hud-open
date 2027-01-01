//! TRAE CN per-turn usage from the app's own renderer log metadata and its
//! official commercial endpoint, for the HUD's existing account-session
//! ledger path. Only structured diagnostics lines are read; no log text,
//! response body, credential or identity is returned or logged.
//!
//! A turn is identified by its 24-hex `userMessageId`. While it runs, the
//! earliest reliable identity is the `metadata applied` line; the finalized
//! `done finalized stream` line is the authority that closes it. A running
//! turn is polled at a low fixed interval, the closed turn is verified once
//! more against the service, and both use the same ledger event key so the
//! finalized reading replaces the provisional one instead of adding to it.
//! A failed read never invents zero and never erases what was already read.
//!
//! The service reports one total per userMessageId (a turn aggregate, possibly
//! with several usage groups). It does not name a real routed model for Auto
//! here, and the renderer's `modelStrategy: auto` / empty `modelName` is a
//! routing request, not the backend model; such records keep the service's
//! own `"Auto"` label with `modelDisclosed: false` and are marked
//! `aggregate: true` so they are never presented as one model call.
#[cfg(test)]
use super::session_logs::renderer_logs;
use super::session_logs::{native_hex, read_candidates};
use super::usage::{model_is_disclosed, read_session_usage, SessionUsage, TokenUsage};
use super::Api;
use crate::account::{hash, Host, QuotaReading};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};

mod cache;
use cache::{load_store, save_store, Loaded};

const MAX_FETCH_PER_PASS: usize = 4;
const RETRY_COOLDOWN_MS: i64 = 5 * 60_000;
/// A failed probe of a turn the log stopped mentioning: retried, never
/// abandoned, waiting longer after each failure.
const RETRY_BACKOFF_MS: [i64; 4] = [15_000, 60_000, 300_000, 900_000];
/// How often one still-running turn may ask the service for a reading.
const RUNNING_INTERVAL_MS: i64 = 15_000;
/// How long after a finalized-stream reading the service is asked once more:
/// the service can settle several seconds after completion. Its first
/// finalized reading can still omit work at the end of the turn.
const SETTLE_MS: i64 = 20_000;
/// A running turn whose last reliable identity line is older than this in the
/// visible logs is treated as historical/abandoned: it is not polled forever.
const STALE_RUNNING_MS: i64 = 15 * 60_000;

#[derive(Serialize, Deserialize, Clone)]
struct Stored {
    session: String,
    at: i64,
    input: u64,
    output: u64,
    read: u64,
    write: u64,
    /// Model label on the service receipt. Absent means unknown.
    #[serde(default)]
    model: Option<String>,
    /// False for the native `Auto` label (routing not disclosed) and for
    /// legacy records; true only for a named service receipt.
    #[serde(default)]
    model_disclosed: bool,
    /// Real `credits_float` the service reported for this turn, never derived.
    #[serde(default)]
    credits: Option<f64>,
    /// "running" for a provisional reading; "final" (or legacy empty) once the
    /// finalized stream was verified against the service.
    #[serde(default)]
    state: String,
    /// A finalized reading whose post-settle re-check saw the same values.
    #[serde(default)]
    confirmed: bool,
    /// When this finalized reading was last read from the service.
    #[serde(default)]
    last_final_at: i64,
}

impl Stored {
    fn is_final(&self) -> bool {
        self.state != "running"
    }

    /// Version 1 stored only readings already taken from a finalized turn and
    /// is never asked about again; a new finalized reading is confirmed by a
    /// re-check after the settle window.
    fn is_confirmed(&self) -> bool {
        self.confirmed || self.state.is_empty()
    }
}

#[derive(Serialize, Deserialize, Default)]
struct Store {
    version: u64,
    records: BTreeMap<String, Stored>,
    /// Only successful running reads count. A legacy "tries" entry could
    /// also represent a failed interruption probe, so it must not block one.
    #[serde(default)]
    read_at: BTreeMap<String, i64>,
    /// Last final verification attempt per turn (its own slower cooldown).
    #[serde(default)]
    final_tries: BTreeMap<String, i64>,
    /// A probe that failed, and how many times in a row: the turn is retried
    /// after a growing wait rather than dropped for good.
    #[serde(default)]
    retry_at: BTreeMap<String, i64>,
    #[serde(default)]
    retry_count: BTreeMap<String, u32>,
}

impl Store {
    /// The wait before probing this turn again after a failed attempt.
    fn backed_off(&self, user: &str, now_ms: i64) -> bool {
        self.retry_at.get(user).is_some_and(|at| now_ms < *at)
    }

    /// A failure: the turn keeps its place and is retried after a longer wait
    /// each time, up to the last step of the ladder.
    fn record_failure(&mut self, user: &str, now_ms: i64) {
        let count = self.retry_count.get(user).copied().unwrap_or(0);
        let step = (count as usize).min(RETRY_BACKOFF_MS.len() - 1);
        self.retry_count
            .insert(user.to_owned(), count.saturating_add(1));
        self.retry_at.insert(
            user.to_owned(),
            now_ms.saturating_add(RETRY_BACKOFF_MS[step]),
        );
    }

    /// A reading arrived: no wait is owed, whatever happened before.
    fn clear_backoff(&mut self, user: &str) {
        self.retry_at.remove(user);
        self.retry_count.remove(user);
    }
}

fn exact_usage(usage: &SessionUsage) -> Option<(u64, u64, u64, u64)> {
    // The app's response repeats the same totals at the top level and in its
    // usage group(s); prefer the top level once, never add both. Every one of
    // the four reported metrics must be present: a missing field is unknown,
    // not zero.
    let token: &TokenUsage = match &usage.extra_info {
        Some(extra) => extra,
        None if usage.groups.len() == 1 => &usage.groups[0],
        _ => return None,
    };
    Some((
        token.input_token?,
        token.output_token?,
        token.cache_read_token?,
        token.cache_write_token?,
    ))
}

fn records_json(store: &Store, active: &HashSet<String>, backlog: bool) -> Vec<Value> {
    let mut rows: Vec<(&Stored, &String)> = store
        .records
        .iter()
        .map(|(user, row)| (row, user))
        .collect();
    rows.sort_by(|a, b| a.0.at.cmp(&b.0.at).then_with(|| a.1.cmp(b.1)));
    rows.into_iter().enumerate()
        .map(|(index,(row, user))| {
            let mut value = json!({
                "source": "trae-cn",
                "id": format!("trae-cn:{}", row.session),
                // The service's own model label ("Auto" when routing is not
                // disclosed, or an explicitly named label); never invented.
                "model": row.model.clone().unwrap_or_else(|| "Unknown".to_owned()),
                "modelDisclosed": row.model_disclosed,
                "key": format!("trae-usage:{}", hash(&[user.as_str()])),
                "at": row.at,
                "input": row.input,
                "output": row.output,
                "read": row.read,
                "write": row.write,
                // One service total per turn is a turn aggregate, not proof
                // of one model call; context/cost must not treat it as one.
                "aggregate": true,
                "state": if row.is_final() { "final" } else if active.contains(user) { "running" } else { "unconfirmed" },
                // A first finalized reading still has its post-settle
                // re-check pending; the scheduler keeps such a turn live.
                "settling": row.is_final() && !row.is_confirmed() && active.contains(user),
            });
            if backlog && index==0 { value["backfillPending"]=json!(true); }
            if let Some(credits) = row.credits {
                value["credits"] = json!(credits);
            }
            value
        })
        .collect()
}

/// Read TRAE CN's bounded renderer log metadata, fetch real usage for turns
/// that run or newly finalized, and return ledger session records. Existing
/// cached records (including version 1 history) are never erased by a failed
/// read; re-reading the same userMessageId never doubles or refetches a
/// finalized turn, and a running turn's provisional reading is replaced in
/// place once the finalized stream is verified.
pub(super) fn collect(host: &dyn Host, api: &Api, now_ms: i64) -> Vec<Value> {
    if !api.china || host.quota_reading(api.agent) == QuotaReading::Off {
        return Vec::new();
    }
    let mut store = match load_store(host) {
        Loaded::Missing => Store::default(),
        Loaded::Ready(store) => store,
        Loaded::Unreadable => return Vec::new(),
    };
    let known: HashSet<String> = host
        .known_sessions(api.agent)
        .into_iter()
        .filter_map(|id| {
            let native = id.strip_prefix("trae-cn:").unwrap_or(&id);
            native_hex(native).then(|| native.to_owned())
        })
        .collect();
    let mut active = HashSet::new();
    let mut backlog = false;
    if known.is_empty() {
        return records_json(&store, &active, false);
    }
    let (candidates, conflicts) = read_candidates(host, api, &known);
    let mut changed = false;
    for user in conflicts {
        if store.records.remove(&user).is_some() {
            changed = true;
        }
    }
    let mut fetched = 0usize;
    let mut offered = HashSet::new();
    for cand in candidates {
        if host.cancelled() {
            break;
        }
        let final_turn = cand.final_at.is_some();
        let existing = store.records.get(&cand.user).cloned();
        // Interrupted streams can be billed without ever sending "done".
        // Get one successful reading after activity ceases, with evidence of
        // work. Transient failures are retried with backoff. Keep
        // the receipt unconfirmed so a later real completion can correct it.
        let stale = !final_turn && now_ms.saturating_sub(cand.last_at) > STALE_RUNNING_MS;
        if stale
            && ((!cand.progressed && existing.is_none())
                || store
                    .read_at
                    .get(&cand.user)
                    .is_some_and(|at| at.saturating_sub(cand.last_at) > STALE_RUNNING_MS))
        {
            continue;
        }
        // Losing the done line to rotation must never reopen a closed turn.
        if !final_turn && existing.as_ref().is_some_and(Stored::is_final) {
            continue;
        }
        offered.insert(cand.user.clone());
        let mut verifying = false;
        let mut backfill = false;
        if let Some(stored) = &existing {
            if stored.session != cand.session {
                // One message id mapping to two sessions is rejected in full,
                // including a previously stored value that no longer agrees.
                store.records.remove(&cand.user);
                store.read_at.remove(&cand.user);
                changed = true;
                continue;
            }
            if final_turn && stored.state.is_empty() {
                // Version 1 reading already taken from a finalized turn: ask
                // once more, at the bounded backfill rate, for the service's
                // model name and real credits. The original `at` and tokens
                // are kept, so nothing already booked is removed or reduced.
                backfill = true;
            } else if final_turn && stored.is_final() {
                if stored.is_confirmed() {
                    // Already verified unchanged after the settle window.
                    continue;
                }
                // First finalized reading: re-check once the settle window
                // has passed, so a completion not yet settled is corrected.
                if now_ms.saturating_sub(stored.last_final_at) < SETTLE_MS {
                    active.insert(cand.user.clone());
                    continue;
                }
                verifying = true;
            }
        }
        if final_turn {
            // A failed final read has its own slower cooldown so the service
            // is not polled, while the last real reading stays. A completion
            // that supersedes a provisional reading is settled without waiting:
            // the cooldown only spaces out re-verification of a final record.
            let retry = if existing.is_none() && now_ms.saturating_sub(cand.last_at) > 3_600_000 {
                86_400_000
            } else {
                RETRY_COOLDOWN_MS
            };
            // A done line newer than the failed probe settles the turn now;
            // the cooldown only re-verifies a reading already stored.
            let settles_now = existing.as_ref().is_some_and(|row| !row.is_final())
                && store
                    .final_tries
                    .get(&cand.user)
                    .is_some_and(|tried| *tried < cand.last_at);
            if !settles_now
                && store
                    .final_tries
                    .get(&cand.user)
                    .is_some_and(|tried| now_ms.saturating_sub(*tried) < retry)
            {
                continue;
            }
        } else {
            if !stale {
                active.insert(cand.user.clone());
            }
            // A still-running turn is polled at most once per interval, and
            // never while it has not been seen since the log window began.
            if store
                .read_at
                .get(&cand.user)
                .is_some_and(|tried| now_ms.saturating_sub(*tried) < RUNNING_INTERVAL_MS)
            {
                continue;
            }
        }
        // A failed probe waits, then is retried: it is never written off. A
        // real completion is settled at once, whatever a failed probe recorded.
        if !final_turn && store.backed_off(&cand.user, now_ms) {
            continue;
        }
        if fetched >= MAX_FETCH_PER_PASS {
            backlog = true;
            continue;
        }
        fetched += 1;
        changed = true;
        let Ok(Some(usage)) = read_session_usage(host, &cand.user) else {
            // The attempt is recorded only after it fails, so a failure keeps
            // the turn retryable instead of looking like a fresh attempt that
            // has already been paid for.
            if final_turn {
                store.final_tries.insert(cand.user.clone(), now_ms);
            }
            store.record_failure(&cand.user, now_ms);
            continue;
        };
        let Some((input, output, read, write)) = exact_usage(&usage) else {
            if final_turn {
                store.final_tries.insert(cand.user.clone(), now_ms);
            }
            store.record_failure(&cand.user, now_ms);
            continue;
        };
        // A reading arrived, so the running cooldown starts here and no retry
        // backoff is owed.
        if !final_turn {
            store.read_at.insert(cand.user.clone(), now_ms);
        }
        store.clear_backoff(&cand.user);
        let model = usage.model.clone().filter(|model| !model.trim().is_empty());
        let model_disclosed = model.as_deref().is_some_and(model_is_disclosed);
        if backfill {
            if let Some(mut stored) = existing.clone() {
                if model.is_some() {
                    stored.model = model;
                    stored.model_disclosed = model_disclosed;
                }
                if usage.credits.is_some() {
                    stored.credits = usage.credits;
                }
                stored.state = "final".to_owned();
                stored.confirmed = true;
                stored.last_final_at = now_ms;
                store.records.insert(cand.user.clone(), stored);
            }
            store.final_tries.remove(&cand.user);
            continue;
        }
        // A post-settle re-check that sees the same values confirms the
        // reading; one that sees different values stores them as the new
        // finalized reading and checks again after the next settle window.
        let unchanged = existing.as_ref().is_some_and(|stored| {
            stored.is_final()
                && stored.input == input
                && stored.output == output
                && stored.read == read
                && stored.write == write
                && stored.model == model
                && stored.credits == usage.credits
        });
        if final_turn {
            store.final_tries.remove(&cand.user);
        }
        if !stale {
            active.insert(cand.user.clone());
        }
        store.records.insert(
            cand.user,
            Stored {
                session: cand.session,
                at: existing.as_ref().map_or(cand.at, |old| old.at),
                input,
                output,
                read,
                write,
                model,
                model_disclosed,
                credits: usage.credits,
                state: if final_turn { "final" } else { "running" }.to_owned(),
                confirmed: final_turn && verifying && unchanged,
                last_final_at: if final_turn { now_ms } else { 0 },
            },
        );
    }
    // Version 1 readings whose turn is no longer in any visible log window,
    // but whose session HUD still knows through its hook: the cached
    // userMessageId is trusted, so the service can still be asked for the
    // model name and real credits at the same bounded rate. The booked time
    // and tokens stay exactly as they were.
    let pending: Vec<String> = store
        .records
        .iter()
        .filter(|(user, row)| {
            row.state.is_empty() && known.contains(&row.session) && !offered.contains(*user)
        })
        .map(|(user, _)| user.clone())
        .collect();
    for user in pending {
        if host.cancelled() {
            break;
        }
        if store.backed_off(&user, now_ms) {
            continue;
        }
        if store
            .final_tries
            .get(&user)
            .is_some_and(|tried| now_ms.saturating_sub(*tried) < RETRY_COOLDOWN_MS)
        {
            continue;
        }
        if fetched >= MAX_FETCH_PER_PASS {
            backlog = true;
            break;
        }
        fetched += 1;
        changed = true;
        let Ok(Some(usage)) = read_session_usage(host, &user) else {
            store.final_tries.insert(user.to_owned(), now_ms);
            store.record_failure(&user, now_ms);
            continue;
        };
        if exact_usage(&usage).is_none() {
            store.final_tries.insert(user.to_owned(), now_ms);
            store.record_failure(&user, now_ms);
            continue;
        }
        if let Some(mut stored) = store.records.get(&user).cloned() {
            if let Some(model) = usage.model.clone().filter(|model| !model.trim().is_empty()) {
                stored.model_disclosed = model_is_disclosed(&model);
                stored.model = Some(model);
            }
            if usage.credits.is_some() {
                stored.credits = usage.credits;
            }
            stored.state = "final".to_owned();
            stored.confirmed = true;
            stored.last_final_at = now_ms;
            store.records.insert(user.clone(), stored);
        }
        store.final_tries.remove(&user);
        store.clear_backoff(&user);
    }
    if changed {
        save_store(host, &mut store);
    }
    records_json(&store, &active, backlog)
}

#[cfg(test)]
mod tests {
    use super::cache::{CACHE_BACKUP_FILE, CACHE_FILE, MAX_CACHE_BYTES};
    use super::*;
    use crate::account::fake::FakeHost;
    use crate::account::{Answer, HttpFailure};
    use chrono::DateTime;
    use serde_json::json;
    use std::path::PathBuf;

    const SESSION: &str = "0a1b2c3d4e5f60718293a4b5";
    const USER1: &str = "aaaaaaaaaaaaaaaaaaaaaaaa";
    const USER2: &str = "bbbbbbbbbbbbbbbbbbbbbbbb";
    const LINE_TIME: &str = "2030-01-02T03:04:05.006+08:00";
    const URL: &str = "https://trae-api-cn.mchost.guru/api/v1/commercial/get_session_usage";
    const AUTH: &str = "Cloud-IDE-JWT fixture-session-usage-jwt";

    fn completed(user: &str) -> String {
        format!(
            "{LINE_TIME} [info] [ai-chat/v2] [stream-diagnostics][done] done finalized stream {}",
            json!({"sessionId": SESSION, "userMessageId": user, "transformedStatus": "completed"})
        )
    }

    fn running(user: &str) -> String {
        format!(
            "{LINE_TIME} [info] [ai-chat/v2] [stream-diagnostics][metadata] metadata applied {}",
            json!({"sessionId": SESSION, "agentMessageId": USER2, "userMessageId": user})
        )
    }

    fn usage_body(input: u64, output: u64, credits: f64) -> Value {
        let same = json!({
            "input_token": input,
            "output_token": output,
            "cache_read_token": 0,
            "cache_write_token": 0
        });
        json!({
            "code": 0,
            "data": {"user_usage_group_by_session": {
                "session_id": USER1,
                "credits_float": credits,
                "extra_info": same.clone(),
                "usage_group_details": [{"extra_info": same}]
            }}
        })
    }

    /// The measured TRAE CN shape: one total at the top and its `default`
    /// group, the service's own `model_name: "Auto"`, real credits.
    fn auto_body(input: u64, output: u64, credits: f64) -> Value {
        let same = json!({
            "cache_read_token": 0,
            "cache_write_token": 0,
            "input_token": input,
            "output_token": output
        });
        json!({
            "code": 0,
            "data": {"user_usage_group_by_session": {
                "model_name": "Auto",
                "mode": "",
                "session_id": USER1,
                "amount_float": credits,
                "credits_float": credits,
                "extra_info": same.clone(),
                "usage_group_details": [{
                    "group_key": "default",
                    "credits_float": credits,
                    "extra_info": same
                }],
                "usage_time": 0
            }}
        })
    }

    #[test]
    fn receipt_counters_keep_zero_and_named_usage_but_never_book_a_partial_group() {
        let (mut host, _) = fixture(&running(USER1));
        let now = line_ms() + 1_000;
        let set = |host: &mut FakeHost, body| {
            host.web_for.insert((URL.into(), AUTH.into()), Ok(body));
        };
        set(&mut host, auto_body(100, 10, 1.0));
        let first = collect(&host, &super::super::CHINA, now);
        assert_eq!(first[0]["model"], "Auto");
        assert_eq!(first[0]["read"], 0);
        assert_eq!(first[0]["write"], 0);
        let mut body = auto_body(120, 20, 2.0);
        let bill = &mut body["data"]["user_usage_group_by_session"];
        bill["model_name"] = json!("DeepSeek-V4.1-Flash");
        bill["usage_group_details"][0]["model_display_name"] = bill["model_name"].clone();
        bill["extra_info"]["cache_read_token"] = json!(60);
        bill["extra_info"]["cache_write_token"] = json!(20);
        bill["usage_group_details"][0]["extra_info"] = bill["extra_info"].clone();
        set(&mut host, body.clone());
        let next = collect(&host, &super::super::CHINA, now + RUNNING_INTERVAL_MS);
        assert_eq!(next.len(), 1);
        assert_eq!(next[0]["key"], first[0]["key"]);
        assert_eq!(next[0]["model"], "DeepSeek-V4.1-Flash");
        assert_eq!(next[0]["modelDisclosed"], true);
        assert_eq!(next[0]["read"], 60);
        assert_eq!(next[0]["write"], 20);
        assert_eq!(next[0]["credits"], 2.0);

        for missing in ["cache_read_token", "cache_write_token"] {
            let mut partial = body.clone();
            let bill = &mut partial["data"]["user_usage_group_by_session"];
            bill["extra_info"].as_object_mut().unwrap().remove(missing);
            bill["usage_group_details"] = json!([]);
            set(&mut host, partial);
            let usage = read_session_usage(&host, USER1).unwrap().unwrap();
            assert_eq!(exact_usage(&usage), None);
        }
        let bill = &mut body["data"]["user_usage_group_by_session"];
        bill["extra_info"] = Value::Null;
        bill["usage_group_details"]
            .as_array_mut()
            .unwrap()
            .push(json!({"extra_info":{}}));
        bill["usage_group_details"][0]["extra_info"]["cache_read_token"] = json!(0);
        set(&mut host, body);
        let usage = read_session_usage(&host, USER1).unwrap().unwrap();
        assert_eq!(exact_usage(&usage), None);
        let kept = collect(&host, &super::super::CHINA, now + 2 * RUNNING_INTERVAL_MS);
        assert_eq!(kept[0]["read"], 60);
    }

    fn fixture(log: &str) -> (FakeHost, PathBuf) {
        let home = std::env::temp_dir().join("agent-hud-trae-session-records");
        let mut host = FakeHost::new(home.to_str().unwrap());
        host.known_sessions
            .insert("trae-cn".into(), vec![SESSION.into()]);
        let storage = home.join("AppData/Trae CN/User/globalStorage/storage.json");
        host.files.insert(
            storage,
            Answer::Found(
                json!({"iCubeAuthInfo://icube.cloudide": {
                    "token": "fixture-session-usage-jwt"
                }})
                .to_string()
                .into_bytes(),
            ),
        );
        let log_path = home.join("AppData/Trae CN/logs/20261231/window1/renderer.log");
        host.files
            .insert(log_path.clone(), Answer::Found(log.as_bytes().to_vec()));
        host.web_for
            .insert((URL.into(), AUTH.into()), Ok(usage_body(1_200, 34, 1.25)));
        (host, log_path)
    }

    fn line_ms() -> i64 {
        DateTime::parse_from_rfc3339(LINE_TIME)
            .unwrap()
            .timestamp_millis()
    }

    #[test]
    fn reads_only_structured_lines_dedupes_and_never_double_counts_or_forgets() {
        let log = format!(
            "{}\n{}\n{} [info] [ai-chat/v2] unrelated line\n{} [info] [ai-chat/v2] [stream-diagnostics][done] done finalized stream {}\n",
            completed(USER1),
            completed(USER1),
            LINE_TIME,
            LINE_TIME,
            json!({"sessionId": SESSION, "userMessageId": "AAAAAAAAAAAAAAAAAAAAAAAA"})
        );
        let (mut host, log_path) = fixture(&log);
        let now = line_ms() + 2_000;
        let records = collect(&host, &super::super::CHINA, now);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0]["source"], "trae-cn");
        assert_eq!(records[0]["id"], format!("trae-cn:{SESSION}"));
        assert_eq!(records[0]["input"], 1_200);
        assert_eq!(records[0]["output"], 34);
        assert_eq!(records[0]["read"], 0);
        assert_eq!(records[0]["write"], 0);
        assert_eq!(records[0]["credits"], 1.25);
        assert_eq!(records[0]["state"], "final");
        assert_eq!(records[0]["aggregate"], true);
        // Auto is never claimed as a real backend model.
        assert_eq!(records[0]["model"], "Unknown");
        assert!(!records[0]["key"].as_str().unwrap().contains(USER1));
        assert_eq!(host.asked.borrow().len(), 1);
        assert_eq!(host.sent.borrow()[0].1, Some(json!({"session_id": USER1})));

        // Re-reading the same log does not add a second record. One
        // post-settle re-check confirms the finalized reading; after that it
        // is never fetched again.
        let again = collect(&host, &super::super::CHINA, now + 60_000);
        assert_eq!(again.len(), 1);
        assert_eq!(again[0]["input"], 1_200);
        assert_eq!(host.asked.borrow().len(), 2);
        let confirmed = collect(&host, &super::super::CHINA, now + 70_000);
        assert_eq!(confirmed.len(), 1);
        assert_eq!(host.asked.borrow().len(), 2);

        // A later failed lookup neither invents zero nor erases the first record.
        let with_second = format!("{log}{}\n", completed(USER2));
        host.files
            .insert(log_path, Answer::Found(with_second.into_bytes()));
        host.web_for
            .insert((URL.into(), AUTH.into()), Err(HttpFailure::Status(404)));
        let kept = collect(&host, &super::super::CHINA, now + 120_000);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0]["input"], 1_200);
        assert_eq!(host.asked.borrow().len(), 3);
        // Final-verification cooldown suppresses repeated lookup of the failure.
        let cooled = collect(&host, &super::super::CHINA, now + 180_000);
        assert_eq!(cooled.len(), 1);
        assert_eq!(host.asked.borrow().len(), 3);
    }

    #[test]
    fn a_running_turn_is_polled_slowly_and_the_final_reading_replaces_it_in_place() {
        let (mut host, log_path) = fixture(&format!("{}\n", running(USER1)));
        let now = line_ms() + 2_000;
        let first = collect(&host, &super::super::CHINA, now);
        assert_eq!(first.len(), 1);
        assert_eq!(first[0]["state"], "running");
        assert_eq!(first[0]["input"], 1_200);
        assert_eq!(first[0]["credits"], 1.25);
        let key = first[0]["key"].clone();
        assert_eq!(host.asked.borrow().len(), 1);

        // Same running turn inside the interval: no extra request.
        let busy = collect(&host, &super::super::CHINA, now + 5_000);
        assert_eq!(busy.len(), 1);
        assert_eq!(busy[0]["state"], "running");
        assert_eq!(host.asked.borrow().len(), 1);

        // After the interval one more low-frequency reading is allowed.
        let refreshed = collect(&host, &super::super::CHINA, now + 20_000);
        assert_eq!(refreshed.len(), 1);
        assert_eq!(host.asked.borrow().len(), 2);

        // The finalized stream is verified against the service and replaces
        // the provisional reading under the same event key.
        let done_log = format!("{}\n{}\n", running(USER1), completed(USER1));
        host.files
            .insert(log_path, Answer::Found(done_log.into_bytes()));
        host.web_for
            .insert((URL.into(), AUTH.into()), Ok(usage_body(2_500, 140, 3.75)));
        let final_records = collect(&host, &super::super::CHINA, now + 21_000);
        assert_eq!(final_records.len(), 1);
        assert_eq!(final_records[0]["state"], "final");
        assert_eq!(final_records[0]["input"], 2_500);
        assert_eq!(final_records[0]["output"], 140);
        assert_eq!(final_records[0]["credits"], 3.75);
        assert_eq!(final_records[0]["key"], key);
        assert_eq!(host.asked.borrow().len(), 3);

        // Once final, it is never fetched again.
        let settled = collect(&host, &super::super::CHINA, now + 30_000);
        assert_eq!(settled.len(), 1);
        assert_eq!(settled[0]["state"], "final");
        assert_eq!(host.asked.borrow().len(), 3);
    }

    #[test]
    fn a_failed_final_verification_keeps_the_provisional_reading() {
        let (mut host, log_path) = fixture(&format!("{}\n", running(USER1)));
        let now = line_ms() + 2_000;
        let first = collect(&host, &super::super::CHINA, now);
        assert_eq!(first[0]["state"], "running");

        let done_log = format!("{}\n{}\n", running(USER1), completed(USER1));
        host.files
            .insert(log_path, Answer::Found(done_log.into_bytes()));
        host.web_for
            .insert((URL.into(), AUTH.into()), Err(HttpFailure::Status(503)));
        let kept = collect(&host, &super::super::CHINA, now + 1_000);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0]["state"], "unconfirmed");
        assert_eq!(kept[0]["input"], 1_200);
        // The failed final attempt backs off; it does not hammer the service.
        let cooled = collect(&host, &super::super::CHINA, now + 60_000);
        assert_eq!(cooled.len(), 1);
        assert_eq!(cooled[0]["state"], "unconfirmed");
        assert_eq!(host.asked.borrow().len(), 2);
    }

    #[test]
    fn auto_keeps_its_native_label_real_credits_and_grows_from_running_to_final() {
        let (mut host, log_path) = fixture(&format!("{}\n", running(USER1)));
        host.web_for.insert(
            (URL.into(), AUTH.into()),
            Ok(auto_body(2_100_000, 12_500, 12.07)),
        );
        let now = line_ms() + 2_000;
        let first = collect(&host, &super::super::CHINA, now);
        assert_eq!(first.len(), 1);
        assert_eq!(first[0]["model"], "Auto");
        assert_eq!(first[0]["modelDisclosed"], false);
        assert_eq!(first[0]["state"], "running");
        assert_eq!(first[0]["input"], 2_100_000);
        assert_eq!(first[0]["output"], 12_500);
        assert_eq!(first[0]["credits"], 12.07);
        assert_eq!(first[0]["aggregate"], true);
        let key = first[0]["key"].clone();

        let done_log = format!("{}\n{}\n", running(USER1), completed(USER1));
        host.files
            .insert(log_path, Answer::Found(done_log.into_bytes()));
        host.web_for.insert(
            (URL.into(), AUTH.into()),
            Ok(auto_body(2_500_000, 15_000, 15.1)),
        );
        // A finalized stream is verified once more even right after a
        // running reading; it replaces the same key with the larger total.
        let final_records = collect(&host, &super::super::CHINA, now + 25_000);
        assert_eq!(final_records.len(), 1);
        assert_eq!(final_records[0]["state"], "final");
        assert_eq!(final_records[0]["model"], "Auto");
        assert_eq!(final_records[0]["modelDisclosed"], false);
        assert_eq!(final_records[0]["input"], 2_500_000);
        assert_eq!(final_records[0]["output"], 15_000);
        assert_eq!(final_records[0]["credits"], 15.1);
        assert_eq!(final_records[0]["key"], key);
        assert_eq!(host.asked.borrow().len(), 2);
    }

    #[test]
    fn a_completion_not_yet_settled_is_corrected_once_after_the_settle_window() {
        let (mut host, log_path) = fixture(&format!("{}\n", running(USER1)));
        host.web_for.insert(
            (URL.into(), AUTH.into()),
            Ok(auto_body(2_100_000, 12_500, 12.07)),
        );
        let now = line_ms() + 2_000;
        let first = collect(&host, &super::super::CHINA, now);
        assert_eq!(first[0]["state"], "running");
        let key = first[0]["key"].clone();

        // The finalized stream arrives, but the service still returns the
        // running value at that moment.
        let done_log = format!("{}\n{}\n", running(USER1), completed(USER1));
        host.files
            .insert(log_path, Answer::Found(done_log.into_bytes()));
        let early = collect(&host, &super::super::CHINA, now + 21_000);
        assert_eq!(early.len(), 1);
        assert_eq!(early[0]["state"], "final");
        assert_eq!(early[0]["input"], 2_100_000);
        assert_eq!(early[0]["credits"], 12.07);
        assert_eq!(early[0]["key"], key);
        assert_eq!(host.asked.borrow().len(), 2);

        // Inside the settle window it is not polled again.
        let waiting = collect(&host, &super::super::CHINA, now + 30_000);
        assert_eq!(waiting[0]["input"], 2_100_000);
        assert_eq!(host.asked.borrow().len(), 2);

        // After the settle window the authoritative larger total replaces the
        // same key; a second stable re-check confirms it and then stops.
        host.web_for.insert(
            (URL.into(), AUTH.into()),
            Ok(auto_body(2_500_000, 15_000, 15.1)),
        );
        let corrected = collect(&host, &super::super::CHINA, now + 42_000);
        assert_eq!(corrected.len(), 1);
        assert_eq!(corrected[0]["state"], "final");
        assert_eq!(corrected[0]["model"], "Auto");
        assert_eq!(corrected[0]["input"], 2_500_000);
        assert_eq!(corrected[0]["output"], 15_000);
        assert_eq!(corrected[0]["credits"], 15.1);
        assert_eq!(corrected[0]["key"], key);
        assert_eq!(host.asked.borrow().len(), 3);

        let confirming = collect(&host, &super::super::CHINA, now + 63_000);
        assert_eq!(confirming[0]["input"], 2_500_000);
        assert_eq!(host.asked.borrow().len(), 4);
        let settled = collect(&host, &super::super::CHINA, now + 120_000);
        assert_eq!(settled[0]["input"], 2_500_000);
        assert_eq!(settled[0]["credits"], 15.1);
        assert_eq!(host.asked.borrow().len(), 4);
    }

    #[test]
    fn version_one_history_is_preserved_and_newer_turns_are_backfilled() {
        let (host, _) = fixture(&format!("{}\n", completed(USER1)));
        let legacy = json!({
            "version": 1,
            "records": {
                USER2: {"session": SESSION, "at": 123, "input": 7, "output": 3, "read": 1, "write": 2}
            },
            "tries": {}
        });
        host.own
            .borrow_mut()
            .insert(CACHE_FILE.into(), serde_json::to_vec(&legacy).unwrap());
        let now = line_ms() + 2_000;
        let records = collect(&host, &super::super::CHINA, now);
        assert_eq!(records.len(), 2);
        let legacy_row = records
            .iter()
            .find(|row| row["input"] == 7)
            .expect("the old reading stays");
        assert_eq!(legacy_row["output"], 3);
        assert_eq!(legacy_row["model"], "Unknown");
        assert_eq!(legacy_row["state"], "final");
        let fresh = records.iter().find(|row| row["input"] == 1_200).unwrap();
        assert_eq!(fresh["state"], "final");
        // Saved back as version 2 with the old record still present.
        let saved: Value = serde_json::from_slice(&host.own.borrow()[CACHE_FILE]).unwrap();
        assert_eq!(saved["version"], 2);
        assert!(saved["records"][USER2].is_object());
        assert!(saved["records"][USER1].is_object());
    }

    #[test]
    fn an_already_booked_version_one_turn_gets_model_and_credits_without_moving_at_or_tokens() {
        let (mut host, _) = fixture(&format!("{}\n", completed(USER1)));
        let legacy = json!({
            "version": 1,
            "records": {
                USER1: {"session": SESSION, "at": 123, "input": 2_000, "output": 100, "read": 0, "write": 0}
            },
            "tries": {}
        });
        host.own
            .borrow_mut()
            .insert(CACHE_FILE.into(), serde_json::to_vec(&legacy).unwrap());
        host.web_for
            .insert((URL.into(), AUTH.into()), Ok(auto_body(9_999, 9_999, 7.5)));
        let now = line_ms() + 2_000;
        let records = collect(&host, &super::super::CHINA, now);
        assert_eq!(records.len(), 1);
        // Model and real credits come from the native service reading.
        assert_eq!(records[0]["model"], "Auto");
        assert_eq!(records[0]["modelDisclosed"], false);
        assert_eq!(records[0]["credits"], 7.5);
        // The booked time and already booked token totals are untouched.
        assert_eq!(records[0]["at"], 123);
        assert_eq!(records[0]["input"], 2_000);
        assert_eq!(records[0]["output"], 100);
        assert_eq!(records[0]["read"], 0);
        assert_eq!(records[0]["write"], 0);
        assert_eq!(records[0]["state"], "final");
        assert_eq!(records[0]["settling"], false);
        assert_eq!(host.asked.borrow().len(), 1);
        // The same userMessageId keeps its ledger key across the backfill.
        assert_eq!(records[0]["key"], format!("trae-usage:{}", hash(&[USER1])));
        // Backfilled once, then never fetched again.
        let later = collect(&host, &super::super::CHINA, now + 60_000);
        assert_eq!(later[0]["credits"], 7.5);
        assert_eq!(host.asked.borrow().len(), 1);
    }

    #[test]
    fn only_known_progress_extends_a_running_turn_and_an_orphan_stops_fast_refresh() {
        let activity = |user| {
            format!("2030-01-02T03:24:05.006+08:00 [info] [ai-chat/v2] [stream-diagnostics][sse-summary] plan item first observed {}", json!({"replyToMessageId": user,"planItemId":"42"}))
        };
        let (host, _) = fixture(&format!(
            "{}\n{}\n{}",
            running(USER1),
            activity(USER1),
            activity(USER2)
        ));
        let now = line_ms() + 21 * 60_000;
        let live = collect(&host, &super::super::CHINA, now);
        assert_eq!(live.len(), 1);
        assert_eq!(live[0]["state"], "running");
        let gone = collect(&host, &super::super::CHINA, now + STALE_RUNNING_MS);
        assert_eq!(gone[0]["state"], "unconfirmed");
        assert_eq!(gone[0]["input"], live[0]["input"]);
        let _ = collect(&host, &super::super::CHINA, now + 2 * STALE_RUNNING_MS);
        assert_eq!(host.asked.borrow().len(), 2);
    }

    #[test]
    fn a_billed_interruption_can_be_recovered_once_without_a_done_event() {
        let line = format!("{}\n{LINE_TIME} [info] [ai-chat/v2] [stream-diagnostics][sse-summary] plan item first observed {}",running(USER1),json!({"replyToMessageId":USER1,"planItemId":"pi_123"}));
        let (mut host, path) = fixture(&line);
        host.web_for.insert(
            (URL.into(), AUTH.into()),
            Ok(auto_body(4_500_000, 25_000, 25.75)),
        );
        let now = line_ms() + 2 * STALE_RUNNING_MS;
        let recovered = collect(&host, &super::super::CHINA, now);
        assert_eq!(recovered[0]["credits"], 25.75);
        assert_eq!(recovered[0]["state"], "unconfirmed");
        let _ = collect(&host, &super::super::CHINA, now + STALE_RUNNING_MS);
        assert_eq!(host.asked.borrow().len(), 1);
        host.files
            .insert(path, Answer::Found(completed(USER1).into_bytes()));
        let closed = collect(&host, &super::super::CHINA, now + STALE_RUNNING_MS + 1000);
        assert_eq!(closed.len(), 1);
        assert_eq!(closed[0]["key"], recovered[0]["key"]);
        assert_eq!(closed[0]["state"], "final");
        assert_eq!(host.asked.borrow().len(), 2);
    }

    #[test]
    fn a_failed_interruption_probe_is_retried_instead_of_written_off() {
        let line = format!(
            "{}\n{LINE_TIME} [info] [ai-chat/v2] [stream-diagnostics][sse-summary] plan item first observed {}",
            running(USER1),
            json!({"replyToMessageId": USER1, "planItemId": "pi_9"})
        );
        let (mut host, _) = fixture(&line);
        host.web_for
            .insert((URL.into(), AUTH.into()), Err(HttpFailure::Status(404)));
        let now = line_ms() + STALE_RUNNING_MS + 1_000;
        // An older release recorded a failed attempt as a permanent skip.
        host.own.borrow_mut().insert(
            CACHE_FILE.into(),
            serde_json::to_vec(&json!({
                "version":2,"records":{},"tries":{USER1:now-1}
            }))
            .unwrap(),
        );
        let missed = collect(&host, &super::super::CHINA, now);
        assert!(missed.is_empty());
        assert_eq!(host.asked.borrow().len(), 1);
        // Inside the backoff nothing is asked, and the turn is not forgotten.
        let _ = collect(&host, &super::super::CHINA, now + 1_000);
        assert_eq!(host.asked.borrow().len(), 1);
        // The service answers on the retry: settled, not skipped for good.
        host.web_for
            .insert((URL.into(), AUTH.into()), Ok(auto_body(2_000, 20, 1.5)));
        let recovered = collect(&host, &super::super::CHINA, now + RETRY_BACKOFF_MS[0] + 1);
        assert_eq!(recovered.len(), 1);
        assert_eq!(recovered[0]["credits"], 1.5);
        assert_eq!(host.asked.borrow().len(), 2);
    }

    #[test]
    fn a_cache_past_the_save_target_is_still_read_in_full() {
        let (host, _) = fixture("");
        let mut records = json!({});
        for n in 0..60_000u32 {
            records[format!("{n:024x}")] = json!({
                "session": SESSION,
                "at": n,
                "input": 12,
                "output": 1,
                "read": 0,
                "write": 0
            });
        }
        let bytes = serde_json::to_vec(&json!({"version": 2, "records": records})).unwrap();
        assert!(bytes.len() as u64 > MAX_CACHE_BYTES);
        host.own.borrow_mut().insert(CACHE_FILE.into(), bytes);
        // The size a save aims at is not a reading limit: a cache that grew
        // past it keeps every record and keeps being collected.
        let rows = collect(&host, &super::super::CHINA, line_ms());
        assert_eq!(rows.len(), 60_000);
        assert!(rows.iter().all(|row| row["input"] == 12));
        drop(rows);
        let saved = host.own.borrow()[CACHE_FILE].clone();
        assert!((saved.len() as u64) < MAX_CACHE_BYTES);
        assert_eq!(host.own.borrow()[CACHE_BACKUP_FILE], saved);
        let Loaded::Ready(restored) = load_store(&host) else {
            panic!("failed to read large store")
        };
        assert_eq!(restored.records.len(), 60_000);
        assert_eq!(restored.records[&format!("{:024x}", 59_999)].input, 12);
    }

    #[test]
    fn trae_real_save_recovers_truncated_and_missing_primary_but_never_a_future_version() {
        let (host, _) = fixture(&completed(USER1));
        let now = line_ms() + 1_000;
        let rows = collect(&host, &super::super::CHINA, now);
        assert_eq!(rows.len(), 1);
        let saved = host.own.borrow()[CACHE_FILE].clone();
        assert_eq!(host.own.borrow()[CACHE_BACKUP_FILE], saved);
        host.own
            .borrow_mut()
            .insert(CACHE_FILE.into(), saved[..12].to_vec());
        assert_eq!(collect(&host, &super::super::CHINA, now), rows);
        assert_eq!(host.own.borrow()[CACHE_FILE], saved);
        host.own.borrow_mut().remove(CACHE_FILE);
        assert_eq!(collect(&host, &super::super::CHINA, now), rows);
        assert_eq!(host.own.borrow()[CACHE_FILE], saved);
        let future = br#"{"version":999,"records":[]}"#.to_vec();
        host.own
            .borrow_mut()
            .insert(CACHE_FILE.into(), future.clone());
        assert!(collect(&host, &super::super::CHINA, now).is_empty());
        assert_eq!(host.own.borrow()[CACHE_FILE], future);
        assert_eq!(host.own.borrow()[CACHE_BACKUP_FILE], saved);
        assert_eq!(host.asked.borrow().len(), 1);
    }

    #[test]
    fn trae_two_broken_copies_are_not_replaced_by_an_empty_store() {
        let (host, _) = fixture(&completed(USER1));
        for name in [CACHE_FILE, CACHE_BACKUP_FILE] {
            host.own.borrow_mut().insert(name.into(), b"{".to_vec());
        }
        assert!(collect(&host, &super::super::CHINA, line_ms()).is_empty());
        assert!(host.asked.borrow().is_empty());
        assert!(host.own.borrow().values().all(|bytes| bytes == b"{"));
    }

    #[test]
    fn trae_done_supersedes_the_failed_interruption_backoff() {
        let (mut host, path) = fixture(&running(USER1));
        let now = line_ms() + 1_000;
        let running = collect(&host, &super::super::CHINA, now);
        assert_eq!(running[0]["state"], "running");
        host.web_for
            .insert((URL.into(), AUTH.into()), Err(HttpFailure::Status(503)));
        let stale = now + STALE_RUNNING_MS;
        let failed = collect(&host, &super::super::CHINA, stale);
        assert_eq!(failed[0]["state"], "unconfirmed");
        assert_eq!(failed[0]["input"], 1_200);
        assert_eq!(host.asked.borrow().len(), 2);
        host.files
            .insert(path, Answer::Found(completed(USER1).into_bytes()));
        host.web_for
            .insert((URL.into(), AUTH.into()), Ok(auto_body(3_000, 20, 1.75)));
        let result = collect(&host, &super::super::CHINA, stale + 1_000);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0]["key"], running[0]["key"]);
        assert_eq!(result[0]["state"], "final");
        assert_eq!(result[0]["credits"], 1.75);
        assert_eq!(host.asked.borrow().len(), 3);
    }

    #[test]
    fn a_truncated_cache_is_restored_from_the_last_copy_that_parsed() {
        let (host, _) = fixture("");
        let mut records = serde_json::Map::new();
        records.insert(
            USER1.to_owned(),
            json!({"session": SESSION, "at": 1, "input": 1_200, "output": 34, "read": 0, "write": 0}),
        );
        let good = serde_json::to_vec(&json!({"version": 2, "records": records})).unwrap();
        host.own.borrow_mut().insert(CACHE_BACKUP_FILE.into(), good);
        // A half-written file: nothing parses, so the last good copy is used.
        host.own.borrow_mut().insert(
            CACHE_FILE.into(),
            b"{\"version\":2,\"records\":{\"a".to_vec(),
        );
        let rows = collect(&host, &super::super::CHINA, line_ms());
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["input"], 1_200);
    }

    #[test]
    fn bounded_backfill_stops_fast_refresh_when_only_failed_requests_remain() {
        let (host, _) = fixture("");
        let mut records = json!({});
        for n in 1..=5 {
            records[format!("{n:024x}")] =
                json!({"session":SESSION, "at":n, "input":12, "output":1,"read":0,"write":0});
        }
        host.own.borrow_mut().insert(
            CACHE_FILE.into(),
            serde_json::to_vec(&json!({"version":1,"records":records})).unwrap(),
        );
        let now = line_ms();
        let first = collect(&host, &super::super::CHINA, now);
        assert_eq!(host.asked.borrow().len(), 4);
        assert_eq!(first[0]["backfillPending"], true);
        // A failed probe is not retried at once: it waits out its backoff, so
        // a log that only holds failures does not become a fast poll. Only the
        // turn not yet tried is asked for.
        let second = collect(&host, &super::super::CHINA, now + 1_000);
        assert_eq!(host.asked.borrow().len(), 5);
        assert!(second.iter().all(|row| row["backfillPending"] != true));
        // Once the cooldown has passed it is retried, bounded per pass: a
        // failed verification is retried, never written off for good.
        let waiting = collect(&host, &super::super::CHINA, now + RUNNING_INTERVAL_MS);
        assert_eq!(host.asked.borrow().len(), 5);
        assert!(waiting.iter().all(|row| row["backfillPending"] != true));
        let retried = collect(&host, &super::super::CHINA, now + RETRY_COOLDOWN_MS + 1_000);
        // One bounded batch per pass, so a log of failures never becomes a
        // fast poll even while the turns keep being retried.
        assert_eq!(host.asked.borrow().len(), 9);
        assert_eq!(retried.len(), 5);
    }

    #[test]
    fn historical_orphan_metadata_is_never_polled_forever() {
        let (host, _) = fixture(&format!("{}\n", running(USER1)));
        let stale_now = line_ms() + STALE_RUNNING_MS + 1_000;
        let records = collect(&host, &super::super::CHINA, stale_now);
        assert!(records.is_empty());
        assert!(host.asked.borrow().is_empty());

        // A fresh running turn (its metadata repeated recently) is still read.
        let (mut host, log_path) = fixture(&format!("{}\n", running(USER1)));
        let repeated = format!(
            "{}\n{} [info] [ai-chat/v2] [stream-diagnostics][metadata] metadata applied {}\n",
            running(USER1),
            "2030-01-02T03:19:05.006+08:00",
            json!({"sessionId": SESSION, "agentMessageId": USER2, "userMessageId": USER1})
        );
        host.files
            .insert(log_path, Answer::Found(repeated.into_bytes()));
        let fresh_now = line_ms() + 20 * 60_000;
        let records = collect(&host, &super::super::CHINA, fresh_now);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0]["state"], "running");
        assert_eq!(host.asked.borrow().len(), 1);
    }

    #[test]
    fn unknown_sessions_are_ignored_and_conflicting_message_ids_are_all_rejected() {
        let s2 = "bbbbbbbbbbbbbbbbbbbbbbbb";
        let s3 = "eeeeeeeeeeeeeeeeeeeeeeee";
        let user3 = "cccccccccccccccccccccccc";
        let line = |session: &str, user: &str| {
            format!(
                "{LINE_TIME} [info] [ai-chat/v2] [stream-diagnostics][done] done finalized stream {}",
                json!({"sessionId": session, "userMessageId": user})
            )
        };
        let log = format!(
            "{}\n{}\n{}\n{}\n",
            line(SESSION, USER1),
            line(s2, USER1),
            line(s2, USER2),
            line(s3, user3)
        );
        let (host, _) = fixture(&log);
        let known = HashSet::from([SESSION.to_owned(), s2.to_owned()]);
        let (rows, conflicts) = read_candidates(&host, &super::super::CHINA, &known);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].user, USER2);
        assert_eq!(rows[0].session, s2);
        assert!(rows[0].final_at.is_some());
        assert_eq!(conflicts.len(), 1);
        assert!(conflicts.contains(USER1));
        assert!(rows.iter().all(|row| row.user != user3));
    }

    #[test]
    fn the_active_date_behind_helper_directories_and_all_six_windows_are_read() {
        use crate::account::FileInfo;
        let home = std::env::temp_dir().join("agent-hud-trae-log-layout");
        let mut host = FakeHost::new(home.to_str().unwrap());
        host.known_sessions
            .insert("trae-cn".into(), vec![SESSION.into()]);
        let root = home.join("AppData/Trae CN/logs");
        // Seven directories that sort after the real date and carry no
        // window logs: the old name-ordered top-7 cut dropped the active date.
        for helper in [
            "zz_aha_log",
            "zz_helper1",
            "zz_helper2",
            "zz_helper3",
            "zz_helper4",
            "zz_helper5",
            "zz_helper6",
        ] {
            host.files.insert(
                root.join(helper).join("worker.log"),
                Answer::Found(b"unrelated".to_vec()),
            );
        }
        let users: Vec<String> = (1..=6u32).map(|n| format!("{n:024x}")).collect();
        for (index, user) in users.iter().enumerate() {
            let window = index + 1;
            let log = root
                .join("20261231")
                .join(format!("window{window}"))
                .join("renderer.log");
            let line = format!(
                "{LINE_TIME} [info] [ai-chat/v2] [stream-diagnostics][done] done finalized stream {}",
                json!({"sessionId": SESSION, "userMessageId": user})
            );
            host.files
                .insert(log.clone(), Answer::Found(format!("{line}\n").into_bytes()));
            // window5 is the active one: newest, and larger than the 8 MiB
            // tail that is read (the newest lines sit at its end).
            let modified = 10_000 - if window == 5 { 0 } else { window as i64 * 100 };
            let len = if window == 5 { 9 * 1024 * 1024 } else { 200 };
            host.info.insert(
                log,
                FileInfo {
                    len,
                    modified_ms: Some(modified),
                    symlink: false,
                },
            );
        }
        let logs = renderer_logs(&host, &super::super::CHINA);
        assert_eq!(logs.len(), 6, "{logs:?}");
        assert!(
            logs[0].ends_with("window5/renderer.log"),
            "newest first: {:?}",
            logs[0]
        );
        assert!(logs
            .iter()
            .any(|path| path.ends_with("window1/renderer.log")));
        assert!(logs
            .iter()
            .any(|path| path.ends_with("window2/renderer.log")));
        let known = HashSet::from([SESSION.to_owned()]);
        let (rows, conflicts) = read_candidates(&host, &super::super::CHINA, &known);
        assert!(conflicts.is_empty());
        assert_eq!(rows.len(), 6);
        let got: HashSet<String> = rows.iter().map(|row| row.user.clone()).collect();
        for user in &users {
            assert!(got.contains(user), "missing {user}");
        }
    }

    #[test]
    fn a_version_one_reading_outside_the_log_window_backfills_by_its_trusted_user_id() {
        let (mut host, _) = fixture("");
        let legacy = json!({
            "version": 1,
            "records": {
                USER1: {"session": SESSION, "at": 456, "input": 3_500_000, "output": 40_000, "read": 0, "write": 0}
            },
            "tries": {}
        });
        host.own
            .borrow_mut()
            .insert(CACHE_FILE.into(), serde_json::to_vec(&legacy).unwrap());
        host.web_for.insert(
            (URL.into(), AUTH.into()),
            Ok(auto_body(3_500_000, 40_000, 32.25)),
        );
        let now = line_ms() + 2_000;
        let records = collect(&host, &super::super::CHINA, now);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0]["input"], 3_500_000);
        assert_eq!(records[0]["output"], 40_000);
        assert_eq!(records[0]["at"], 456);
        assert_eq!(records[0]["model"], "Auto");
        assert_eq!(records[0]["credits"], 32.25);
        assert_eq!(records[0]["state"], "final");
        assert_eq!(records[0]["settling"], false);
        assert_eq!(host.asked.borrow().len(), 1);
        // Once backfilled it is not asked about again.
        let _ = collect(&host, &super::super::CHINA, now + 60_000);
        assert_eq!(host.asked.borrow().len(), 1);
    }
}
