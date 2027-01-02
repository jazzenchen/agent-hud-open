use super::now_ms;
use agent_hud_agents::acp::standing::{Event, Standing};
use agent_hud_agents::HookEvent;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

mod watch;

pub(super) use watch::Inbox;

const RECORD_LIMIT: u64 = 64 * 1024;
const ACCOUNT_LOCK: &str = ".accounts.lock";
const STANDING_LOCK: &str = ".standing.lock";
/// The kind of record that keeps whose a session is.
const STANDING: &str = "standing";
static SEQUENCE: AtomicU64 = AtomicU64::new(0);

pub(super) fn prepare(directory: &Path) -> Result<(), String> {
    crate::os::channel_directory(directory)
}
pub(super) fn key(event: &HookEvent) -> String {
    // Concurrent children share the session id. Each start/stop pair owns one slot.
    if event.kind == "thread" {
        if let Some(id) = event.data["agentId"].as_str() {
            return key_for(event, &format!("thread/{id}"));
        }
    }
    key_for(event, &event.kind)
}

fn key_for(event: &HookEvent, kind: &str) -> String {
    let mut hash = Sha256::new();
    for field in [&*event.source, &*event.session_id, kind] {
        hash.update((field.len() as u64).to_le_bytes());
        hash.update(field.as_bytes());
    }
    format!("{:x}", hash.finalize())
}
pub(super) fn last(data: &Path, event: &HookEvent, kind: &str) -> Option<HookEvent> {
    let file = data
        .join("hooks/inbox")
        .join(format!("{}.json", key_for(event, kind)));
    read(&file).map(|(old, _)| old)
}

pub(super) fn read(path: &Path) -> Option<(HookEvent, Vec<u8>)> {
    let metadata = fs::symlink_metadata(path).ok()?;
    if !metadata.is_file() || metadata.len() > RECORD_LIMIT {
        return None;
    }
    if !crate::os::owned_by_user(path, &metadata) {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    let event: HookEvent = serde_json::from_slice(&bytes).ok()?;
    Some((event, bytes))
}
pub(super) fn valid(event: &HookEvent, now: i64) -> bool {
    if event.session_id.is_empty() || event.at_ms > now.saturating_add(60_000) {
        return false;
    }
    let retention = match event.kind.as_str() {
        "attention" | "thread" => 86_400_000,
        "compaction" => 300_000,
        "completion" | "account" | "session-observation" | STANDING => 30 * 86_400_000,
        "origin" | "delivery" => i64::MAX,
        _ => return false,
    };
    now.saturating_sub(event.at_ms) < retention
}

/// Serialize callbacks across processes: an account's, so the timestamp
/// comparison and atomic replacement cannot let an older report overwrite a
/// newer one, and a session's standing, which each changes.
fn lock(directory: &Path, name: &str) -> Result<fs::File, String> {
    let path = directory.join(name);
    let file = crate::os::private_file(&path, false).map_err(|_| "Inbox lock unavailable")?;
    let metadata = fs::symlink_metadata(&path).map_err(|_| "Inbox lock unavailable")?;
    if !metadata.is_file() || !crate::os::owned_by_user(&path, &metadata) {
        return Err("Inbox lock must belong to the current user".into());
    }
    file.lock().map_err(|_| "Inbox lock unavailable")?;
    Ok(file)
}

/// Records that Agent HUD itself sent a session a prompt, or started it, from
/// `surface` (`mobile:iphone`, `mcp:codex`, `desktop:agenthud`): the session's
/// tags take it for the prompt that arrives (`naming::surfaces`).
pub fn record_delivery(
    data: &Path,
    source: &str,
    session: &str,
    surface: &agent_hud_agents::naming::surfaces::Surface,
    at_ms: i64,
) -> Result<(), String> {
    record_event(
        data,
        &HookEvent {
            source: source.into(),
            session_id: session.into(),
            at_ms,
            kind: "delivery".into(),
            data: serde_json::json!({"surface":surface.tag()}),
        },
    )
}

/// The first surface a session's origin or delivery record had, which the
/// record replacing it keeps: only the latest record is kept, and a session's
/// first prompt was typed where its first record says (`naming::surfaces`).
fn first_surface(event: &HookEvent, old: &HookEvent) -> Option<serde_json::Value> {
    if !matches!(event.kind.as_str(), "origin" | "delivery") || !event.data.is_object() {
        return None;
    }
    if old.data["first"].is_object() {
        return Some(old.data["first"].clone());
    }
    let surface = old.data["surface"].as_str()?;
    Some(serde_json::json!({"surface":surface,"at":old.at_ms}))
}

/// The title an observation keeps from the record it replaces: a session's
/// first prompt titles it (`naming::session_title`), and each tool call that
/// renews its turn, or a later prompt, replaces the record.
fn kept_title(event: &HookEvent, old: &HookEvent) -> Option<serde_json::Value> {
    (event.kind == "session-observation" && event.data.is_object() && old.data["title"].is_string())
        .then(|| old.data["title"].clone())
}

/// Only reduced public reporting facts are persisted. Approval payloads never
/// enter this inbox. A hook can report while the GUI and Runtime are absent.
pub fn record_event(data: &Path, event: &HookEvent) -> Result<(), String> {
    if !valid(event, now_ms()) {
        return Err("Unsupported or expired hook event".into());
    }
    let directory = data.join("hooks/inbox");
    prepare(&data.join("hooks"))?;
    prepare(&directory)?;
    let _account_lock = (event.kind == "account")
        .then(|| lock(&directory, ACCOUNT_LOCK))
        .transpose()?;
    let path = directory.join(format!("{}.json", key(event)));
    let old = read(&path).map(|(old, _)| old);
    if old.as_ref().is_some_and(|old| old.at_ms > event.at_ms) {
        return Ok(());
    }
    let carried;
    let first = old.as_ref().and_then(|old| first_surface(event, old));
    let title = old.as_ref().and_then(|old| kept_title(event, old));
    let event = if first.is_some() || title.is_some() {
        let mut next = event.clone();
        if let Some(first) = first {
            next.data["first"] = first;
        }
        if let Some(title) = title {
            next.data["title"] = title;
        }
        carried = next;
        &carried
    } else {
        event
    };
    save(&directory, &path, event)
}

/// Replaces the record at `path` whole.
fn save(directory: &Path, path: &Path, event: &HookEvent) -> Result<(), String> {
    let bytes = serde_json::to_vec(event).unwrap();
    if bytes.len() as u64 > RECORD_LIMIT {
        return Err("Hook event is too large".into());
    }
    let temporary = directory.join(format!(
        ".{}.{}.tmp",
        std::process::id(),
        SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ));
    let result: Result<(), String> = (|| {
        let mut file = crate::os::private_file(&temporary, true)
            .map_err(|_| "Hook event could not be saved")?;
        file.write_all(&bytes)
            .map_err(|_| "Hook event could not be saved")?;
        fs::rename(&temporary, path).map_err(|_| "Hook event could not be saved".to_owned())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
}

/// Notes what happened in a session at `at_ms`, for whose it is
/// (`agents::acp::standing`). Should it fail, the prompt that came with it
/// is one nothing saw, and nothing is proven.
pub fn note_turn(
    data: &Path,
    (source, session): (&str, &str),
    event: Event,
    at_ms: i64,
) -> Result<(), String> {
    let directory = data.join("hooks/inbox");
    prepare(&data.join("hooks"))?;
    prepare(&directory)?;
    let _lock = lock(&directory, STANDING_LOCK)?;
    let mut record = standing_record(source, session);
    let path = directory.join(format!("{}.json", key(&record)));
    let (mut standing, noted_at) = kept_standing(&path);
    standing.note(event, at_ms);
    record.at_ms = at_ms.max(noted_at);
    record.data = serde_json::to_value(standing).unwrap();
    save(&directory, &path, &record)
}

/// Whose a session is known to be, as its hooks and Agent HUD's own sends
/// say now; nothing for one unheard of in 30 days.
pub fn standing(data: &Path, (source, session): (&str, &str)) -> Standing {
    let name = format!("{}.json", key(&standing_record(source, session)));
    kept_standing(&data.join("hooks/inbox").join(name)).0
}

fn standing_record(source: &str, session: &str) -> HookEvent {
    HookEvent {
        source: source.into(),
        session_id: session.into(),
        at_ms: 0,
        kind: STANDING.into(),
        data: serde_json::Value::Null,
    }
}

/// The standing in the record at `path`, and when it was last noted.
fn kept_standing(path: &Path) -> (Standing, i64) {
    read(path)
        .filter(|(record, _)| valid(record, now_ms()))
        .and_then(|(record, _)| Some((serde_json::from_value(record.data).ok()?, record.at_ms)))
        .unwrap_or_default()
}

pub(super) fn is_record(path: &Path) -> bool {
    path.extension().and_then(|s| s.to_str()) == Some("json")
}

#[cfg(test)]
mod tests;
