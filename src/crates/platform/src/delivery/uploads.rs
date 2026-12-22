//! Pictures and files a person attaches to a message sent from another
//! device. They arrive in pieces before the message;
//! this computer keeps each in a folder of its own, outside every project,
//! and the message goes in naming it by its path there (`with_paths`), which
//! every client can read. Partial uploads expire after a day without a write.
//! Completed uploads are kept for a week.
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::Mutex,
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
const PARTIAL: Duration = Duration::from_secs(24 * 3600);
const KEPT: Duration = Duration::from_secs(7 * 24 * 3600);
/// A name kept shorter than this, in bytes.
const NAME_BYTES: usize = 120;

/// The size announced to the sender and checked for each piece and probe.
pub fn limit(relayed: bool) -> u64 {
    if relayed {
        RELAYED_BYTES
    } else {
        NEARBY_BYTES
    }
}

/// The folder uploads are kept in, one folder per upload by its identity.
pub struct Uploads {
    folder: PathBuf,
    /// A retry can arrive while its original piece is still being written.
    /// Check the length, append and publish under one lock, shared with cleanup.
    access: Mutex<()>,
}

/// The bytes on disk. An empty file is complete only after the final rename.
#[derive(Debug, PartialEq, Eq)]
pub struct Progress {
    pub received: u64,
    pub complete: bool,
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
        Self {
            folder,
            access: Mutex::new(()),
        }
    }

    /// Reports progress without extending the lifetime of either file.
    pub fn probe(
        &self,
        id: &str,
        name: &str,
        size: u64,
        relayed: bool,
    ) -> Result<Progress, Refusal> {
        let upload = self.upload(id, name)?;
        let _access = self.access.lock().unwrap_or_else(|e| e.into_inner());
        upload.progress(size, relayed)
    }

    /// Append only at the actual end of the partial file. Even an offset of
    /// zero may be a retry whose earlier acknowledgement was lost.
    pub fn receive(
        &self,
        id: &str,
        name: &str,
        size: u64,
        offset: u64,
        data: &[u8],
        relayed: bool,
    ) -> Result<u64, Refusal> {
        let upload = self.upload(id, name)?;
        let _access = self.access.lock().unwrap_or_else(|e| e.into_inner());
        let Progress { received, complete } = upload.progress(size, relayed)?;
        let end = offset
            .checked_add(data.len() as u64)
            .ok_or(Refusal::Invalid)?;
        if data.len() as u64 > PIECE || end > size || (data.is_empty() && end != size) {
            return Err(Refusal::Invalid);
        }
        // A crash after writing the last piece can leave a full .part.
        // A 409 at the final offset would tell a retry the file is ready.
        // Only an empty piece at that offset may finish publishing it.
        if !complete && received == size && offset < received {
            return Err(Refusal::Failed);
        }
        if complete || received != offset {
            return Err(Refusal::Out { received });
        }
        if offset == 0 {
            fs::create_dir_all(&upload.folder).map_err(|_| Refusal::Failed)?;
            if !upload.part.exists()
                && fs::read_dir(&upload.folder)
                    .map_err(|_| Refusal::Failed)?
                    .next()
                    .is_some()
            {
                return Err(Refusal::Invalid);
            }
        }
        let mut file = fs::OpenOptions::new()
            .create(offset == 0)
            .append(true)
            .open(&upload.part)
            .map_err(|_| Refusal::Failed)?;
        file.write_all(data).map_err(|_| Refusal::Failed)?;
        if end == size {
            drop(file);
            fs::rename(&upload.part, &upload.done).map_err(|_| Refusal::Failed)?;
            // An empty final write does not update the file date.
            if data.is_empty() {
                fs::OpenOptions::new()
                    .write(true)
                    .open(&upload.done)
                    .and_then(|file| file.set_modified(SystemTime::now()))
                    .map_err(|_| Refusal::Failed)?;
            }
        }
        Ok(end)
    }

    /// Only completed files still in their retention period can be delivered.
    pub fn path(&self, id: &str, name: &str) -> Option<PathBuf> {
        let done = self.upload(id, name).ok()?.done;
        let _access = self.access.lock().unwrap_or_else(|e| e.into_inner());
        retained(&done, SystemTime::now()).ok()??;
        Some(done)
    }

    /// A directory's date stays unchanged when another piece is appended.
    pub fn sweep(&self, now: SystemTime) {
        let Ok(entries) = fs::read_dir(&self.folder) else {
            return;
        };
        for entry in entries.flatten() {
            if !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                continue;
            }
            let _access = self.access.lock().unwrap_or_else(|e| e.into_inner());
            let Ok(files) = fs::read_dir(entry.path()) else {
                continue;
            };
            for file in files.flatten() {
                let _ = retained(&file.path(), now);
            }
            // Only an empty directory is removed.
            let _ = fs::remove_dir(entry.path());
        }
    }

    fn upload(&self, id: &str, name: &str) -> Result<Upload, Refusal> {
        let id = uuid::Uuid::parse_str(id).map_err(|_| Refusal::Invalid)?;
        let folder = self.folder.join(id.hyphenated().to_string());
        let name = clean_name(name).ok_or(Refusal::Invalid)?;
        Ok(Upload {
            done: folder.join(&name),
            part: folder.join(format!("{name}.part")),
            folder,
        })
    }
}

struct Upload {
    folder: PathBuf,
    part: PathBuf,
    done: PathBuf,
}

impl Upload {
    fn progress(&self, size: u64, relayed: bool) -> Result<Progress, Refusal> {
        if size > limit(relayed) {
            return Err(Refusal::TooLarge);
        }
        let now = SystemTime::now();
        let length = |path: &Path| retained(path, now).map_err(|_| Refusal::Failed);
        let done = length(&self.done)?;
        let received = match done {
            Some(bytes) if bytes != size => return Err(Refusal::Invalid),
            Some(bytes) => bytes,
            None => length(&self.part)?.unwrap_or(0),
        };
        if received > size {
            return Err(Refusal::Invalid);
        }
        Ok(Progress {
            received,
            complete: done.is_some(),
        })
    }
}

/// Expiration applies immediately, even between scheduled sweeps.
fn retained(path: &Path, now: SystemTime) -> io::Result<Option<u64>> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() => metadata,
        Ok(_) => return Err(io::Error::from(io::ErrorKind::InvalidData)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let lifetime = if path.extension().is_some_and(|ext| ext == "part") {
        PARTIAL
    } else {
        KEPT
    };
    if now
        .duration_since(metadata.modified()?)
        .is_ok_and(|age| age >= lifetime)
    {
        fs::remove_file(path)?;
        return Ok(None);
    }
    Ok(Some(metadata.len()))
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
    if clean.to_ascii_lowercase().ends_with(".part") {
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

    fn stamp(file: &Path, modified: SystemTime) {
        fs::OpenOptions::new()
            .write(true)
            .open(file)
            .unwrap()
            .set_modified(modified)
            .unwrap();
    }

    #[test]
    fn a_restart_and_lost_receipts_never_replace_existing_bytes() {
        let (_dir, store) = uploads();
        store.receive(ID, "a", 6, 0, b"abc", false).unwrap();
        let reopened = Uploads::new(store.folder.clone());
        assert_eq!(
            reopened.probe(ID, "a", 6, true),
            Ok(Progress {
                received: 3,
                complete: false
            })
        );
        assert_eq!(
            reopened.receive(ID, "a", 6, 0, b"xxx", true),
            Err(Refusal::Out { received: 3 })
        );
        assert_eq!(reopened.probe(ID, "a", 2, true), Err(Refusal::Invalid));
        reopened.receive(ID, "a", 6, 3, b"def", true).unwrap();
        for offset in [0, 3] {
            assert_eq!(
                reopened.receive(ID, "a", 6, offset, b"xxx", true),
                Err(Refusal::Out { received: 6 })
            );
        }
        assert_eq!(reopened.probe(ID, "a", 7, true), Err(Refusal::Invalid));
        assert_eq!(
            reopened.probe(ID, "a", 6, true),
            Ok(Progress {
                received: 6,
                complete: true
            })
        );
        assert_eq!(
            fs::read(reopened.path(ID, "a").unwrap()).unwrap(),
            b"abcdef"
        );
    }

    #[test]
    fn empty_and_missing_are_distinct() {
        let (_dir, store) = uploads();
        let probe = || store.probe(ID, "empty", 0, true).unwrap();
        assert_eq!(
            probe(),
            Progress {
                received: 0,
                complete: false
            }
        );
        assert!(!store.folder.exists());
        assert_eq!(store.receive(ID, "empty", 0, 0, b"", true), Ok(0));
        assert_eq!(
            probe(),
            Progress {
                received: 0,
                complete: true
            }
        );
        assert_eq!(
            store.receive(ID, "empty", 0, 0, b"", true),
            Err(Refusal::Out { received: 0 })
        );
    }

    #[test]
    fn a_full_unpublished_part_needs_an_empty_final_piece_and_gets_a_whole_week() {
        let (_dir, store) = uploads();
        let file = store.upload(ID, "a").unwrap();
        let now = SystemTime::now();
        // The process stopped after the last write and before the rename.
        store.receive(ID, "a", 2, 0, b"a", false).unwrap();
        fs::OpenOptions::new()
            .append(true)
            .open(&file.part)
            .unwrap()
            .write_all(b"b")
            .unwrap();
        stamp(&file.part, now - Duration::from_secs(3_600));
        assert_eq!(
            store.receive(ID, "a", 2, 1, b"b", true),
            Err(Refusal::Failed)
        );
        assert!(store.path(ID, "a").is_none());
        assert_eq!(
            store.probe(ID, "a", 2, true),
            Ok(Progress {
                received: 2,
                complete: false
            })
        );
        assert_eq!(store.receive(ID, "a", 2, 2, b"", true), Ok(2));
        assert_eq!(
            store.probe(ID, "a", 2, true),
            Ok(Progress {
                received: 2,
                complete: true
            })
        );
        store.sweep(now + KEPT - Duration::from_secs(60));
        assert_eq!(fs::read(store.path(ID, "a").unwrap()).unwrap(), b"ab");
        store.sweep(now + KEPT + Duration::from_secs(60));
        assert!(!file.folder.exists());
    }

    #[test]
    fn concurrent_retries_append_only_once() {
        let (_dir, store) = uploads();
        store.receive(ID, "a", 3, 0, b"a", true).unwrap();
        std::thread::scope(|scope| {
            let write = || store.receive(ID, "a", 3, 1, b"b", true);
            let first = scope.spawn(write);
            let second = scope.spawn(write);
            let results = [first.join().unwrap(), second.join().unwrap()];
            assert!(results.contains(&Ok(2)));
            assert!(results.contains(&Err(Refusal::Out { received: 2 })));
        });
        store.receive(ID, "a", 3, 2, b"c", true).unwrap();
        assert_eq!(fs::read(store.path(ID, "a").unwrap()).unwrap(), b"abc");
    }

    #[test]
    fn partial_retention_tracks_the_last_piece_without_extending_on_probe() {
        let (_dir, store) = uploads();
        let now = SystemTime::now();
        store.receive(ID, "a", 4, 0, b"a", false).unwrap();
        let file = store.upload(ID, "a").unwrap();
        stamp(&file.part, now - PARTIAL + Duration::from_secs(60));
        let before = fs::metadata(&file.part).unwrap().modified().unwrap();
        assert_eq!(store.probe(ID, "a", 4, true).unwrap().received, 1);
        assert_eq!(
            fs::metadata(&file.part).unwrap().modified().unwrap(),
            before
        );
        store.receive(ID, "a", 4, 1, b"b", false).unwrap();
        store.sweep(now + Duration::from_secs(120));
        assert_eq!(store.probe(ID, "a", 4, true).unwrap().received, 2);
        store.sweep(now + PARTIAL + Duration::from_secs(60));
        assert!(!file.folder.exists());
    }

    #[test]
    fn expired_files_cannot_be_resumed_or_sent_between_sweeps() {
        let (_dir, store) = uploads();
        let file = store.upload(ID, "a").unwrap();
        let now = SystemTime::now();
        store.receive(ID, "a", 2, 0, b"x", false).unwrap();
        stamp(&file.part, now - PARTIAL);
        assert_eq!(
            store.receive(ID, "a", 2, 1, b"b", true),
            Err(Refusal::Out { received: 0 })
        );
        assert_eq!(
            store.probe(ID, "a", 2, true),
            Ok(Progress {
                received: 0,
                complete: false
            })
        );
        store.receive(ID, "a", 2, 0, b"ab", true).unwrap();
        assert_eq!(fs::read(&file.done).unwrap(), b"ab");
        store.sweep(now + PARTIAL + Duration::from_secs(60));
        assert!(store.path(ID, "a").is_some());
        stamp(&file.done, now - KEPT);
        assert!(store.path(ID, "a").is_none());
        assert_eq!(
            store.probe(ID, "a", 2, true),
            Ok(Progress {
                received: 0,
                complete: false
            })
        );
    }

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
