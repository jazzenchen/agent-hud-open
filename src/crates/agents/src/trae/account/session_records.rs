//! TRAE CN per-turn token usage from the app's own renderer log metadata and
//! its official commercial endpoint, for the HUD's existing account-session
//! ledger path. Only the finalized-stream completion lines are read; no log
//! text, response body, credential or identity is returned or logged.
use super::usage::{read_session_usage, SessionUsage, TokenUsage};
use super::Api;
use crate::account::{hash, Answer, Host, QuotaReading};
use crate::{Base, Os};
use chrono::DateTime;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    path::{Path, PathBuf},
};

const CACHE_FILE: &str = "trae-cn-session-usage.json";
const CACHE_VERSION: u8 = 1;
const MAX_CACHE_BYTES: u64 = 2 * 1024 * 1024;
const MAX_DATE_DIRS: usize = 7;
const MAX_WINDOWS: usize = 4;
const MAX_LOG_FILES: usize = 12;
const MAX_LOG_TAIL_BYTES: u64 = 8 * 1024 * 1024;
const MAX_TOTAL_LOG_BYTES: u64 = 16 * 1024 * 1024;
const MAX_CANDIDATES: usize = 512;
const MAX_FETCH_PER_PASS: usize = 4;
const RETRY_COOLDOWN_MS: i64 = 5 * 60_000;
const LINE_PREFIX: &str = "[info] [ai-chat/v2] ";
const DONE_MARKER: &str = "[stream-diagnostics][done] done finalized stream ";

#[derive(Serialize, Deserialize, Clone)]
struct Stored {
    session: String,
    at: i64,
    input: u64,
    output: u64,
    read: u64,
    write: u64,
}

#[derive(Serialize, Deserialize, Default)]
struct Store {
    #[serde(default)]
    version: u8,
    #[serde(default)]
    records: BTreeMap<String, Stored>,
    #[serde(default)]
    tries: BTreeMap<String, i64>,
}

enum Loaded {
    Missing,
    Ready(Store),
    Unreadable,
}

fn load_store(host: &dyn Host) -> Loaded {
    match host.read_own(CACHE_FILE, MAX_CACHE_BYTES) {
        Answer::Missing => Loaded::Missing,
        Answer::Found(bytes) => {
            if bytes.len() as u64 > MAX_CACHE_BYTES {
                return Loaded::Unreadable;
            }
            match serde_json::from_slice::<Store>(&bytes) {
                Ok(store) if store.version == CACHE_VERSION => Loaded::Ready(store),
                _ => Loaded::Unreadable,
            }
        }
        _ => Loaded::Unreadable,
    }
}

fn save_store(host: &dyn Host, store: &Store) {
    let store = Store {
        version: CACHE_VERSION,
        records: store.records.clone(),
        tries: store.tries.clone(),
    };
    if let Ok(bytes) = serde_json::to_vec(&store) {
        let _ = host.write_own(CACHE_FILE, &bytes);
    }
}

fn native_hex(value: &str) -> bool {
    value.len() == 24
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn parse_line(line: &str) -> Option<(String, String, i64)> {
    let line = line.trim_end_matches(['\r', '\n']);
    let (time, rest) = line.split_once(' ')?;
    let at = DateTime::parse_from_rfc3339(time).ok()?.timestamp_millis();
    let rest = rest.strip_prefix(LINE_PREFIX)?;
    let payload = rest.strip_prefix(DONE_MARKER)?.trim();
    let value: Value = serde_json::from_str(payload).ok()?;
    let session = value.get("sessionId")?.as_str()?;
    let user = value.get("userMessageId")?.as_str()?;
    if !native_hex(session) || !native_hex(user) {
        return None;
    }
    Some((user.to_owned(), session.to_owned(), at))
}

fn child_dirs(host: &dyn Host, path: &Path) -> Vec<PathBuf> {
    match host.list_dir(path) {
        Answer::Found(paths) => paths,
        _ => Vec::new(),
    }
}

fn renderer_logs(host: &dyn Host, api: &Api) -> Vec<PathBuf> {
    let path_key = |path: &Path| {
        let text = host
            .canonical(path)
            .unwrap_or_else(|| path.to_path_buf())
            .to_string_lossy()
            .into_owned();
        if host.os() == Os::Windows {
            text.to_lowercase()
        } else {
            text
        }
    };
    let mut roots = HashSet::new();
    let mut found = Vec::<(i64, PathBuf)>::new();
    for dir in api.dirs.iter().copied() {
        let root = host.folder(Base::AppData).join(dir).join("logs");
        if !roots.insert(path_key(&root)) {
            continue;
        }
        let mut dates = child_dirs(host, &root);
        dates.sort_by(|a, b| b.file_name().cmp(&a.file_name()));
        dates.truncate(MAX_DATE_DIRS);
        for date in dates {
            let mut windows = child_dirs(host, &date);
            windows.retain(|path| {
                path.file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with("window"))
            });
            windows.sort_by(|a, b| b.file_name().cmp(&a.file_name()));
            windows.truncate(MAX_WINDOWS);
            for window in windows {
                let log = window.join("renderer.log");
                if let Answer::Found(info) = host.file_info(&log) {
                    if info.len > 0 {
                        found.push((info.modified_ms.unwrap_or(0), log));
                    }
                }
            }
        }
    }
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let mut seen = HashSet::new();
    found
        .into_iter()
        .filter(|(_, path)| seen.insert(path_key(path)))
        .map(|(_, path)| path)
        .take(MAX_LOG_FILES)
        .collect()
}

struct Candidate {
    session: String,
    at: i64,
    conflict: bool,
}

fn read_candidates(
    host: &dyn Host,
    api: &Api,
    known: &HashSet<String>,
) -> (Vec<(String, String, i64)>, BTreeSet<String>) {
    let mut candidates = BTreeMap::<String, Candidate>::new();
    let mut bytes_read = 0u64;
    for log in renderer_logs(host, api) {
        if host.cancelled() || bytes_read >= MAX_TOTAL_LOG_BYTES {
            break;
        }
        let Answer::Found(bytes) = host.read_tail(&log, MAX_LOG_TAIL_BYTES) else {
            continue;
        };
        bytes_read = bytes_read.saturating_add(bytes.len() as u64);
        let text = String::from_utf8_lossy(&bytes);
        for line in text.lines() {
            if candidates.len() >= MAX_CANDIDATES {
                break;
            }
            let Some((user, session, at)) = parse_line(line) else {
                continue;
            };
            if !known.contains(&session) {
                continue;
            }
            match candidates.get_mut(&user) {
                Some(entry) if entry.conflict => {}
                Some(entry) if entry.session == session => {
                    if at < entry.at {
                        entry.at = at;
                    }
                }
                Some(entry) => entry.conflict = true,
                None => {
                    candidates.insert(
                        user,
                        Candidate {
                            session,
                            at,
                            conflict: false,
                        },
                    );
                }
            }
        }
    }
    let mut conflicts = BTreeSet::new();
    let mut rows: Vec<(String, String, i64)> = candidates
        .into_iter()
        .filter_map(|(user, entry)| {
            if entry.conflict {
                conflicts.insert(user);
                None
            } else {
                Some((user, entry.session, entry.at))
            }
        })
        .collect();
    // Newest completed turns first: the just-finished task must be visible
    // promptly, while older turns are backfilled over later bounded passes.
    rows.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
    (rows, conflicts)
}

fn exact_usage(usage: &SessionUsage) -> Option<(u64, u64, u64, u64)> {
    // The app's response repeats the same totals at the top level and in a
    // single usage group; prefer the top-level once, never add both.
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

fn records_json(store: &Store) -> Vec<Value> {
    let mut rows: Vec<(&Stored, &String)> = store
        .records
        .iter()
        .map(|(user, row)| (row, user))
        .collect();
    rows.sort_by(|a, b| a.0.at.cmp(&b.0.at).then_with(|| a.1.cmp(b.1)));
    rows.into_iter()
        .map(|(row, user)| {
            json!({
                "source": "trae-cn",
                "id": format!("trae-cn:{}", row.session),
                "model": "Unknown",
                "key": format!("trae-usage:{}", hash(&[user.as_str()])),
                "at": row.at,
                "input": row.input,
                "output": row.output,
                "read": row.read,
                "write": row.write,
            })
        })
        .collect()
}

/// Read TRAE CN's bounded renderer log metadata, fetch only newly completed
/// userMessageIds' real usage, and return ledger session records. Existing
/// cached records are never erased by a failure; re-reading the same
/// userMessageId never doubles or refetches it.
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
    if known.is_empty() {
        return records_json(&store);
    }
    let (candidates, conflicts) = read_candidates(host, api, &known);
    let mut changed = false;
    for user in conflicts {
        if store.records.remove(&user).is_some() {
            changed = true;
        }
    }
    let mut fetched = 0usize;
    for (user, session, at) in candidates {
        if let Some(stored) = store.records.get(&user) {
            if stored.session == session {
                continue;
            }
            // One message id mapping to two sessions is rejected in full,
            // including a previously stored value that no longer agrees.
            store.records.remove(&user);
            store.tries.insert(user.clone(), now_ms);
            changed = true;
            continue;
        }
        if store
            .tries
            .get(&user)
            .is_some_and(|tried| now_ms.saturating_sub(*tried) < RETRY_COOLDOWN_MS)
        {
            continue;
        }
        if fetched >= MAX_FETCH_PER_PASS || host.cancelled() {
            break;
        }
        fetched += 1;
        store.tries.insert(user.clone(), now_ms);
        changed = true;
        let Ok(Some(usage)) = read_session_usage(host, &user) else {
            continue;
        };
        let Some((input, output, read, write)) = exact_usage(&usage) else {
            continue;
        };
        store.records.insert(
            user,
            Stored {
                session,
                at,
                input,
                output,
                read,
                write,
            },
        );
    }
    if changed {
        save_store(host, &store);
    }
    records_json(&store)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account::fake::FakeHost;
    use crate::account::{Answer, HttpFailure};
    use serde_json::json;

    const SESSION: &str = "0a1b2c3d4e5f60718293a4b5";
    const USER1: &str = "aaaaaaaaaaaaaaaaaaaaaaaa";
    const USER2: &str = "bbbbbbbbbbbbbbbbbbbbbbbb";
    const LINE_TIME: &str = "2030-01-02T03:04:05.006+08:00";

    fn completed(user: &str) -> String {
        format!(
            "{LINE_TIME} [info] [ai-chat/v2] [stream-diagnostics][done] done finalized stream {}",
            json!({"sessionId": SESSION, "userMessageId": user, "transformedStatus": "completed"})
        )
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
        let url = "https://trae-api-cn.mchost.guru/api/v1/commercial/get_session_usage";
        let same = json!({
            "input_token": 1_200,
            "output_token": 34,
            "cache_read_token": 0,
            "cache_write_token": 0
        });
        host.web_for.insert(
            (url.into(), "Cloud-IDE-JWT fixture-session-usage-jwt".into()),
            Ok(json!({
                "code": 0,
                "data": {"user_usage_group_by_session": {
                    "session_id": USER1,
                    "extra_info": same.clone(),
                    "usage_group_details": [{"extra_info": same}]
                }}
            })),
        );
        (host, log_path)
    }

    #[test]
    fn reads_only_completion_lines_dedupes_and_never_double_counts_or_forgets() {
        let log = format!(
            "{}\n{}\n{} [info] [ai-chat/v2] unrelated line\n{} [info] [ai-chat/v2] [stream-diagnostics][done] done finalized stream {}\n",
            completed(USER1),
            completed(USER1),
            LINE_TIME,
            LINE_TIME,
            json!({"sessionId": SESSION, "userMessageId": "AAAAAAAAAAAAAAAAAAAAAAAA"})
        );
        let (mut host, log_path) = fixture(&log);
        let now = DateTime::parse_from_rfc3339(LINE_TIME)
            .unwrap()
            .timestamp_millis()
            + 2_000;
        let records = collect(&host, &super::super::CHINA, now);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0]["source"], "trae-cn");
        assert_eq!(records[0]["id"], format!("trae-cn:{SESSION}"));
        assert_eq!(records[0]["input"], 1_200);
        assert_eq!(records[0]["output"], 34);
        assert_eq!(records[0]["read"], 0);
        assert_eq!(records[0]["write"], 0);
        assert!(!records[0]["key"].as_str().unwrap().contains(USER1));
        assert_eq!(host.asked.borrow().len(), 1);
        assert_eq!(host.sent.borrow()[0].1, Some(json!({"session_id": USER1})));

        // Re-reading the same log/API does not fetch or add a second record.
        let again = collect(&host, &super::super::CHINA, now + 60_000);
        assert_eq!(again.len(), 1);
        assert_eq!(host.asked.borrow().len(), 1);

        // A later failed lookup neither invents zero nor erases the first record.
        let with_second = format!("{log}{}\n", completed(USER2));
        host.files
            .insert(log_path, Answer::Found(with_second.into_bytes()));
        let url = "https://trae-api-cn.mchost.guru/api/v1/commercial/get_session_usage";
        host.web_for.insert(
            (url.into(), "Cloud-IDE-JWT fixture-session-usage-jwt".into()),
            Err(HttpFailure::Status(404)),
        );
        let kept = collect(&host, &super::super::CHINA, now + 120_000);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0]["input"], 1_200);
        assert_eq!(host.asked.borrow().len(), 2);
        // Cooldown suppresses repeated lookup of the failed user message.
        let cooled = collect(&host, &super::super::CHINA, now + 180_000);
        assert_eq!(cooled.len(), 1);
        assert_eq!(host.asked.borrow().len(), 2);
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
        assert_eq!(rows[0].0, USER2);
        assert_eq!(rows[0].1, s2);
        assert_eq!(conflicts.len(), 1);
        assert!(conflicts.contains(USER1));
        assert!(rows.iter().all(|row| row.0 != user3));
    }
}
