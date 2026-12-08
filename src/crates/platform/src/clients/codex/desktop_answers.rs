//! Whether the Codex desktop app answers on its owner channel (a socket in
//! `~/.codex/ipc`, a pipe on Windows): what its own way of taking a
//! message, a start, a steer or an answer needs. Codex in ChatGPT.app 158
//! no longer opens it. A connection is made and closed at once; nothing is
//! written. The answer is kept a minute, as a window asks it often.
use super::desktop_io::{endpoint, LocalSocket};
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant},
};

const KEPT: Duration = Duration::from_secs(60);
static LAST: Mutex<Option<(PathBuf, Instant, bool)>> = Mutex::new(None);

/// Whether the desktop app of the Codex whose data folder is `data`
/// answers on its owner channel now, as last seen within a minute.
pub fn desktop_answers(data: &Path) -> bool {
    let mut last = LAST.lock().unwrap_or_else(|poison| poison.into_inner());
    if let Some((seen, at, answers)) = last.as_ref() {
        if seen == data && at.elapsed() < KEPT {
            return *answers;
        }
    }
    let answers = LocalSocket::connect(&endpoint(data), Duration::from_millis(300)).is_ok();
    *last = Some((data.to_owned(), Instant::now(), answers));
    answers
}
