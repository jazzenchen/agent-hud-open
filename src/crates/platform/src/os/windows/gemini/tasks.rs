//! Background Windows UIA probe for Gemini Desktop task approval cards
//! and sidebar session snapshot ingestion.
//! Runs on a worker thread so the collector never blocks the collection gate.
use super::chat::View;
use super::uia;
use serde_json::json;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::{SystemTime, UNIX_EPOCH};

static LAST_FINGERPRINT: OnceLock<Mutex<String>> = OnceLock::new();

#[derive(Default)]
pub struct GeminiTasks {
    pending: Option<JoinHandle<Option<bool>>>,
}

impl GeminiTasks {
    pub fn look(&mut self, enabled: bool) -> Option<bool> {
        if !enabled || !crate::os::app_running(agent_hud_agents::gemini::BUNDLE) {
            self.pending = None;
            return Some(false);
        }
        if self.pending.as_ref().is_some_and(|job| !job.is_finished()) {
            return None;
        }
        let result = self
            .pending
            .take()
            .and_then(|job| job.join().ok().flatten());
        self.pending = std::thread::Builder::new()
            .name("gemini-task-win".into())
            .spawn(probe)
            .ok();
        result
    }
}

pub(crate) fn uia_cache_dir() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("USERPROFILE")
                .map(|p| PathBuf::from(p).join("AppData").join("Local"))
        })?;
    Some(base.join("AgentHUD").join("gemini"))
}

pub(crate) fn ensure_uia_cache_dir() {
    if let Some(dir) = uia_cache_dir() {
        let _ = std::fs::create_dir_all(dir);
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn write_session_snapshot(view: &View) {
    let Some(dir) = uia_cache_dir() else {
        return;
    };
    let mut entries: Vec<(String, String)> = Vec::new();
    let mut seen = HashSet::new();
    if let Some(cid) = view.conversation_id.as_ref() {
        if seen.insert(cid.clone()) {
            let title = if !view.title.is_empty() {
                view.title.clone()
            } else {
                view.sidebar_links
                    .iter()
                    .find(|(id, _, _)| id == cid)
                    .map(|(_, t, _)| t.clone())
                    .unwrap_or_default()
            };
            entries.push((cid.clone(), title));
        }
    }
    for (cid, label, _) in &view.sidebar_links {
        if seen.insert(cid.clone()) {
            entries.push((cid.clone(), label.trim().to_string()));
        }
    }
    if entries.is_empty() {
        return;
    }

    let fingerprint = format!(
        "{:?}|{}|{:?}",
        view.conversation_id, view.running, entries
    );
    let lock = LAST_FINGERPRINT.get_or_init(|| Mutex::new(String::new()));
    if let Ok(mut prev) = lock.lock() {
        if *prev == fingerprint {
            return;
        }
        *prev = fingerprint;
    }

    let now = now_ms();
    let sessions: Vec<_> = entries
        .into_iter()
        .enumerate()
        .map(|(idx, (id, title))| {
            let at = now.saturating_sub((idx as i64) * 1000);
            json!({ "id": id, "title": title, "at": at })
        })
        .collect();
    let payload = json!({
        "updated_at_ms": now,
        "active_id": view.conversation_id,
        "running": view.running,
        "sessions": sessions,
    });
    let Ok(bytes) = serde_json::to_vec(&payload) else {
        return;
    };
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let target = dir.join(agent_hud_agents::gemini::WINDOWS_UIA_CACHE_FILE);
    let tmp = dir.join(format!("{}.tmp", agent_hud_agents::gemini::WINDOWS_UIA_CACHE_FILE));
    if std::fs::write(&tmp, bytes).is_ok() {
        let _ = std::fs::rename(&tmp, &target);
    }
}

fn probe() -> Option<bool> {
    let hwnd = super::main_window().ok()?;
    let _com = uia::ComGuard::init().ok()?;
    let auto = uia::automation().ok()?;
    let view = View::read(&auto, hwnd).ok()?;
    write_session_snapshot(&view);
    Some(view.approval)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore]
    fn windows_gemini_live_snapshot_roundtrip() {
        assert!(probe().is_some(), "Gemini Desktop probe should succeed");
        let file = uia_cache_dir()
            .expect("LOCALAPPDATA")
            .join(agent_hud_agents::gemini::WINDOWS_UIA_CACHE_FILE);
        assert!(file.is_file(), "snapshot file should exist at {file:?}");
        let page = agent_hud_agents::gemini::read_uia_snapshot(&file, &serde_json::Value::Null)
            .expect("read_uia_snapshot");
        eprintln!(
            "LIVE_SNAPSHOT: records={} first={:?}",
            page.records.len(),
            page.records
                .iter()
                .take(3)
                .map(|r| (&r.id, &r.title))
                .collect::<Vec<_>>()
        );
        assert!(!page.records.is_empty());
    }
}
