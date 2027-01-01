//! session/resume accepts an id and a folder. Prove that pair from the
//! native CLI store, never from a caller's path or an app's window title.
use crate::transcript::kept_names::percent_decode;
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
};

pub fn folder(home: &Path, id: &str) -> Option<PathBuf> {
    if !crate::claude::transcript::uuid(id) {
        return None;
    }
    let sessions = home.join("sessions");
    if sessions.is_symlink() {
        return None;
    }
    let mut found = None;
    for dir in fs::read_dir(sessions).ok()? {
        let entry = dir.ok()?;
        if !entry.file_type().ok()?.is_dir() {
            continue;
        }
        let path = entry.path().join(id);
        if !path.exists() {
            continue;
        }
        if found.is_some() || path.is_symlink() {
            return None;
        }
        let summary = path.join("summary.json");
        let meta = summary.symlink_metadata().ok()?;
        if !meta.is_file() || meta.len() > 4 * 1024 * 1024 {
            return None;
        }
        let row: Value = serde_json::from_slice(&fs::read(summary).ok()?).ok()?;
        let info = &row["info"];
        let cwd = PathBuf::from(info["cwd"].as_str()?);
        let encoded = entry.file_name();
        if info["id"] != id
            || !info["parent_session_id"].is_null()
            || !row["parent_session_id"].is_null()
            || !cwd.is_absolute()
            || !cwd.is_dir()
            || cwd != Path::new(&percent_decode(encoded.to_str()?)?)
            || !path
                .join("updates.jsonl")
                .symlink_metadata()
                .ok()?
                .is_file()
        {
            return None;
        }
        found = Some(cwd);
    }
    found
}
