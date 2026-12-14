//! The journal's file. One that reads but holds no journal is set aside
//! beside the new one rather than written over; one that cannot be read now
//! is left alone, and the messages stay in memory until it can.
use super::journal::Message;
use agent_hud_platform::delivery;
use serde::{Deserialize, Serialize};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// How many damaged files are kept, the newest.
const SET_ASIDE_KEPT: usize = 3;

#[derive(Serialize, Deserialize)]
struct Kept {
    messages: Vec<Message>,
}

pub(crate) struct JournalFile {
    path: PathBuf,
    /// What the file holds is not known yet, so nothing is written over it.
    unread: bool,
}

impl JournalFile {
    /// The file at `path`, and the messages it holds.
    pub fn open(path: PathBuf) -> (Self, Vec<Message>) {
        let mut file = Self { path, unread: true };
        let messages = file.read().unwrap_or_else(|error| {
            eprintln!(
                "{} cannot be read, so messages are kept in memory until it can: {error}",
                file.path.display()
            );
            Vec::new()
        });
        (file, messages)
    }

    /// Writes `messages`. A file that could not be read until now first gives
    /// them the older ones it holds.
    pub fn save(&mut self, messages: &mut Vec<Message>) {
        if self.unread {
            let Ok(mut older) = self.read() else {
                return;
            };
            older.retain(|old| messages.iter().all(|message| message.id != old.id));
            messages.splice(0..0, older);
        }
        let kept = Kept {
            messages: messages.clone(),
        };
        let _ = delivery::atomic_json(&self.path, &kept);
    }

    /// What the file holds: nothing when there is none, or when it was
    /// damaged and is now set aside.
    fn read(&mut self) -> std::io::Result<Vec<Message>> {
        let messages = match std::fs::read(&self.path) {
            Ok(bytes) => match serde_json::from_slice::<Kept>(&bytes) {
                Ok(kept) => kept.messages,
                Err(error) => {
                    let aside = set_aside(&self.path)?;
                    eprintln!(
                        "The message journal was damaged and is now {}: {error}",
                        aside.display()
                    );
                    Vec::new()
                }
            },
            Err(error) if error.kind() == ErrorKind::NotFound => Vec::new(),
            Err(error) => return Err(error),
        };
        self.unread = false;
        Ok(messages)
    }
}

/// Renames the file at `path` to `<name>.corrupt-<milliseconds>` and lets the
/// oldest of those go. Each is numbered after the last, even within one
/// millisecond or once the clock was set back, so the newest is never taken
/// for the oldest.
fn set_aside(path: &Path) -> std::io::Result<PathBuf> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let prefix = format!("{name}.corrupt-");
    let aside = |at: u128| path.with_file_name(format!("{prefix}{at}"));
    let mut kept = std::fs::read_dir(path.parent().unwrap_or(Path::new("")))?
        .flatten()
        .filter_map(|file| {
            let name = file.file_name();
            name.to_str()?.strip_prefix(&prefix)?.parse::<u128>().ok()
        })
        .collect::<Vec<_>>();
    kept.sort_unstable();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let at = kept.last().map_or(now, |last| now.max(last + 1));
    std::fs::rename(path, aside(at))?;
    kept.push(at);
    for old in &kept[..kept.len().saturating_sub(SET_ASIDE_KEPT)] {
        let _ = std::fs::remove_file(aside(*old));
    }
    Ok(aside(at))
}
