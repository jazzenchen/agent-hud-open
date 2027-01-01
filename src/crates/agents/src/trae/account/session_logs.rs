//! Where TRAE CN's account-session metering finds its turns: the bounded
//! `renderer.log` files under the client's own AppData, the structured
//! diagnostics lines that carry a turn's reliable identity, and the bounded
//! candidate set per pass. No log text, credential or identity is returned by
//! this module beyond the native 24-hex ids the service itself uses.
use super::Api;
use crate::account::{Answer, Host};
use crate::{Base, Os};
use chrono::DateTime;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    path::{Path, PathBuf},
};

const MAX_LOG_FILES: usize = 12;
const MAX_LOG_TAIL_BYTES: u64 = 8 * 1024 * 1024;
const MAX_TOTAL_LOG_BYTES: u64 = 32 * 1024 * 1024;
const MAX_CANDIDATES: usize = 512;
const LINE_PREFIX: &str = "[info] [ai-chat/v2] ";
const PROGRESS_MARKER: &str = "[stream-diagnostics][sse-summary] plan item first observed ";
const DONE_MARKER: &str = "[stream-diagnostics][done] done finalized stream ";
const METADATA_MARKER: &str = "[stream-diagnostics][metadata] metadata applied ";

pub(super) fn native_hex(value: &str) -> bool {
    value.len() == 24
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The structured diagnostics this module uses: the first reliable identity
/// of a running turn and the finalized-stream authority. `sse-summary` plan
/// items and selection snapshots are deliberately not calls or tokens.
struct Seen {
    session: String,
    user: String,
    at: i64,
    done: bool,
}

fn parse_line(line: &str) -> Option<Seen> {
    let line = line.trim_end_matches(['\r', '\n']);
    if !line.contains("[stream-diagnostics]") {
        return None;
    }
    let (time, rest) = line.split_once(' ')?;
    let at = DateTime::parse_from_rfc3339(time).ok()?.timestamp_millis();
    let rest = rest.strip_prefix(LINE_PREFIX)?;
    let (payload, done) = if let Some(payload) = rest.strip_prefix(DONE_MARKER) {
        (payload, true)
    } else {
        (rest.strip_prefix(METADATA_MARKER)?, false)
    };
    let value: Value = serde_json::from_str(payload.trim()).ok()?;
    let session = value.get("sessionId")?.as_str()?;
    let user = value.get("userMessageId")?.as_str()?;
    if !native_hex(session) || !native_hex(user) {
        return None;
    }
    Some(Seen {
        session: session.to_owned(),
        user: user.to_owned(),
        at,
        done,
    })
}

fn child_dirs(host: &dyn Host, path: &Path) -> Vec<PathBuf> {
    match host.list_dir(path) {
        Answer::Found(paths) => paths,
        _ => Vec::new(),
    }
}

pub(super) fn renderer_logs(host: &dyn Host, api: &Api) -> Vec<PathBuf> {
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
        // The active date directory can sort behind auxiliary directories
        // (`aha_log`, helper processes) that carry no window logs. Inspect
        // every date directory and let the renderer.log filter decide, never a
        // directory-name limit or a per-date window cap: the active date can
        // hold six windows, the older ones included.
        for date in child_dirs(host, &root) {
            let mut windows = child_dirs(host, &date);
            windows.retain(|path| {
                path.file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with("window"))
            });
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
    // Newest renderer.log first: the active window and its latest turns are
    // always read before older windows and directories; the global file cap
    // is applied only after the empty/non-window directories were filtered.
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let mut seen = HashSet::new();
    found
        .into_iter()
        .filter(|(_, path)| seen.insert(path_key(path)))
        .map(|(_, path)| path)
        .take(MAX_LOG_FILES)
        .collect()
}

pub(super) struct Candidate {
    pub(super) user: String,
    pub(super) session: String,
    /// Earliest time this turn was seen running or finalized.
    pub(super) at: i64,
    /// Latest reliable identity line for the turn (repeats while it runs).
    pub(super) last_at: i64,
    pub(super) progressed: bool,
    /// Set only when a finalized-stream line names this turn and session.
    pub(super) final_at: Option<i64>,
    conflict: bool,
}

impl Candidate {
    fn activity(&self) -> i64 {
        self.final_at
            .map_or(self.last_at, |done| done.max(self.last_at))
    }
}

/// Read every structured identity line in the bounded renderer logs. A
/// `userMessageId` that appears under two sessions is rejected in full.
pub(super) fn read_candidates(
    host: &dyn Host,
    api: &Api,
    known: &HashSet<String>,
) -> (Vec<Candidate>, BTreeSet<String>) {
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
        // Read the newest turns first when a busy log hits the per-pass cap.
        // Progress is only a liveness signal, never a call or a new candidate.
        let mut activity = BTreeMap::<String, i64>::new();
        for line in text.lines().rev() {
            if let Some((prefix, payload)) = line.split_once(PROGRESS_MARKER) {
                if let Some(time) = prefix.strip_suffix(LINE_PREFIX) {
                    if let (Ok(at), Ok(value)) = (
                        DateTime::parse_from_rfc3339(time.trim()),
                        serde_json::from_str::<Value>(payload),
                    ) {
                        if let Some(id) = value["replyToMessageId"]
                            .as_str()
                            .filter(|id| native_hex(id))
                        {
                            if activity.len() < MAX_CANDIDATES && !value["planItemId"].is_null() {
                                activity
                                    .entry(id.to_owned())
                                    .or_insert(at.timestamp_millis());
                            }
                        }
                    }
                }
                continue;
            }
            let Some(seen) = parse_line(line) else {
                continue;
            };
            if !known.contains(&seen.session) {
                continue;
            }
            if !candidates.contains_key(&seen.user) && candidates.len() >= MAX_CANDIDATES {
                continue;
            }
            let entry = candidates
                .entry(seen.user.clone())
                .or_insert_with(|| Candidate {
                    user: seen.user.clone(),
                    session: seen.session.clone(),
                    at: seen.at,
                    last_at: seen.at,
                    progressed: false,
                    final_at: None,
                    conflict: false,
                });
            if entry.session != seen.session {
                entry.conflict = true;
                continue;
            }
            entry.at = entry.at.min(seen.at);
            entry.last_at = entry.last_at.max(seen.at);
            if let Some(&ts) = activity.get(&seen.user) {
                entry.progressed = true;
                entry.last_at = entry.last_at.max(ts);
            }
            if seen.done {
                entry.final_at = Some(entry.final_at.map_or(seen.at, |old| old.min(seen.at)));
            }
        }
    }
    let mut conflicts = BTreeSet::new();
    let mut rows: Vec<Candidate> = candidates
        .into_values()
        .filter_map(|mut entry| {
            // Forgotten ids of a conflict are still reported so a cached
            // record for them can be withdrawn.
            let user = entry.user.clone();
            let conflict = entry.conflict;
            entry.conflict = false;
            if conflict {
                conflicts.insert(user);
                None
            } else {
                Some(entry)
            }
        })
        .collect();
    // Newest activity first: the just-finished or running task stays visible
    // promptly; older turns are backfilled over later bounded passes.
    rows.sort_by(|a, b| {
        b.activity()
            .cmp(&a.activity())
            .then_with(|| a.user.cmp(&b.user))
    });
    (rows, conflicts)
}
