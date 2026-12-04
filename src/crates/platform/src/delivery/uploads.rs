//! Pictures and files a person attaches to a message sent from another
//! device (the Web Remote page). They arrive in pieces before the message;
//! this computer keeps each in a folder of its own, outside every project,
//! and the message goes in naming it by its path there (`with_paths`), which
//! every client can read. An upload is kept for a week, then removed.
use std::{
    fs,
    io::Write,
    path::PathBuf,
    time::{Duration, SystemTime},
};

/// The largest upload through the relay, as for what is read through it
/// (the private app's `RELAYED_VIDEO_BYTES`).
pub const RELAYED_BYTES: u64 = 50_000_000;
/// The largest upload over this computer's network or Tailscale.
pub const NEARBY_BYTES: u64 = 2_000_000_000;
/// The most one piece carries: what fits in one message of the link with
/// its base64.
pub const PIECE: u64 = 512 * 1024;
/// How long an upload is kept.
const KEPT: Duration = Duration::from_secs(7 * 24 * 3600);
/// A name kept shorter than this, in bytes.
const NAME_BYTES: usize = 120;

/// The folder uploads are kept in, one folder per upload by its identity.
pub struct Uploads {
    folder: PathBuf,
}

/// Why a piece was not taken, as the page reads it.
#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Not an upload identity, a size or a piece this route takes.
    Invalid,
    /// Larger than the route it came on takes.
    TooLarge,
    /// The piece does not start where the upload stands: `received` says
    /// where it does.
    Out {
        received: u64,
    },
    Failed,
}

impl Uploads {
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }
    /// Takes one piece of upload `id`, `size` bytes in all, at `offset`.
    /// Answers how much of it is here; once all of it is, the upload has its
    /// name and a message may name it.
    pub fn receive(
        &self,
        id: &str,
        name: &str,
        size: u64,
        offset: u64,
        data: &[u8],
        relayed: bool,
    ) -> Result<u64, Refusal> {
        let (Some(folder), Some(name)) = (self.upload(id), clean_name(name)) else {
            return Err(Refusal::Invalid);
        };
        if size > if relayed { RELAYED_BYTES } else { NEARBY_BYTES } {
            return Err(Refusal::TooLarge);
        }
        if data.len() as u64 > PIECE || offset + data.len() as u64 > size {
            return Err(Refusal::Invalid);
        }
        let done = folder.join(&name);
        let part = folder.join(format!("{name}.part"));
        if offset == 0 {
            // A start over: what an earlier try left goes.
            let _ = fs::remove_dir_all(&folder);
            fs::create_dir_all(&folder).map_err(|_| Refusal::Failed)?;
        } else if done.is_file() {
            return Err(Refusal::Out { received: size });
        }
        let received = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
        if received != offset {
            return Err(Refusal::Out { received });
        }
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&part)
            .map_err(|_| Refusal::Failed)?;
        file.write_all(data).map_err(|_| Refusal::Failed)?;
        let received = offset + data.len() as u64;
        if received == size {
            drop(file);
            fs::rename(&part, &done).map_err(|_| Refusal::Failed)?;
        }
        Ok(received)
    }
    /// The path of upload `id` named `name`, once all of it is here.
    pub fn path(&self, id: &str, name: &str) -> Option<PathBuf> {
        let file = self.upload(id)?.join(clean_name(name)?);
        file.is_file().then_some(file)
    }
    /// Removes the uploads older than a week.
    pub fn sweep(&self, now: SystemTime) {
        let Ok(entries) = fs::read_dir(&self.folder) else {
            return;
        };
        for entry in entries.flatten() {
            let old = entry
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|at| now.duration_since(at).ok())
                .is_some_and(|age| age > KEPT);
            if old {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
    }
    fn upload(&self, id: &str) -> Option<PathBuf> {
        let id = uuid::Uuid::parse_str(id).ok()?;
        Some(self.folder.join(id.hyphenated().to_string()))
    }
}

/// A file name of the person's that is safe to keep: its last part, without
/// control characters or a leading dot, and not too long.
fn clean_name(name: &str) -> Option<String> {
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let mut clean: String = last
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .collect();
    clean = clean.trim().trim_start_matches('.').trim().to_string();
    if clean.ends_with(".part") {
        clean.push('_');
    }
    while clean.len() > NAME_BYTES {
        // Keep the end, where the kind of file is said.
        let cut = clean
            .char_indices()
            .nth(1)
            .map(|(at, _)| at)
            .unwrap_or(clean.len());
        clean.drain(..cut);
    }
    (!clean.is_empty()).then_some(clean)
}

/// The words a message goes in with: the person's, then each upload's path
/// on a line of its own.
pub fn with_paths(text: &str, paths: &[PathBuf]) -> String {
    let mut words = text.trim_end().to_string();
    if !paths.is_empty() && !words.is_empty() {
        words.push_str("\n\n");
    }
    let lines: Vec<String> = paths.iter().map(|p| p.display().to_string()).collect();
    words.push_str(&lines.join("\n"));
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uploads() -> (tempfile::TempDir, Uploads) {
        let dir = tempfile::tempdir().unwrap();
        let uploads = Uploads::new(dir.path().join("uploads"));
        (dir, uploads)
    }
    const ID: &str = "0f8fad5b-d9cb-469f-a165-70867728950e";

    #[test]
    fn an_upload_has_its_name_only_once_all_of_it_is_here() {
        let (_dir, uploads) = uploads();
        assert_eq!(uploads.receive(ID, "shot.png", 6, 0, b"abc", true), Ok(3));
        assert_eq!(uploads.path(ID, "shot.png"), None);
        assert_eq!(
            uploads.receive(ID, "shot.png", 6, 1, b"x", true),
            Err(Refusal::Out { received: 3 })
        );
        assert_eq!(uploads.receive(ID, "shot.png", 6, 3, b"def", true), Ok(6));
        let path = uploads.path(ID, "shot.png").unwrap();
        assert_eq!(fs::read(path).unwrap(), b"abcdef");
    }

    #[test]
    fn the_relay_takes_less_than_the_network() {
        let (_dir, uploads) = uploads();
        assert_eq!(
            uploads.receive(ID, "a.mov", RELAYED_BYTES + 1, 0, b"a", true),
            Err(Refusal::TooLarge)
        );
        assert_eq!(
            uploads.receive(ID, "a.mov", RELAYED_BYTES + 1, 0, b"a", false),
            Ok(1)
        );
    }

    #[test]
    fn names_and_identities_cannot_leave_the_folder() {
        let (_dir, uploads) = uploads();
        assert_eq!(
            uploads.receive("../x", "a", 1, 0, b"a", false),
            Err(Refusal::Invalid)
        );
        assert_eq!(
            uploads.receive(ID, "../../etc/passwd", 1, 0, b"a", false),
            Ok(1)
        );
        let path = uploads.path(ID, "passwd").unwrap();
        assert!(path.starts_with(uploads.folder.join(ID)));
        assert_eq!(clean_name(".."), None);
        assert_eq!(clean_name(".env").as_deref(), Some("env"));
        assert_eq!(clean_name("a\u{0}b.txt").as_deref(), Some("a_b.txt"));
    }

    #[test]
    fn paths_follow_the_words_one_per_line() {
        let folder = std::env::temp_dir();
        let paths = [folder.join("a.png"), folder.join("b c.txt")];
        let [a, b] = [&paths[0], &paths[1]].map(|path| path.display().to_string());
        assert_eq!(with_paths("look ", &paths), format!("look\n\n{a}\n{b}"));
        assert_eq!(with_paths("", &paths[..1]), a);
        assert_eq!(with_paths("hi", &[]), "hi");
    }

    #[test]
    fn a_week_old_upload_is_removed() {
        let (_dir, uploads) = uploads();
        uploads.receive(ID, "a", 1, 0, b"a", false).unwrap();
        uploads.sweep(SystemTime::now());
        assert!(uploads.path(ID, "a").is_some());
        uploads.sweep(SystemTime::now() + KEPT + Duration::from_secs(60));
        assert!(uploads.path(ID, "a").is_none());
    }
}
