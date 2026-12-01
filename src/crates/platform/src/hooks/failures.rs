//! What a delivery hook could not do, left for the app to read: the hook has
//! nobody to tell, and must never hold its client up. Each queue in the hook
//! channel has one small file at most, however often its hooks fail. Nothing
//! is kept where the hook cannot write there.
use std::{fs, path::Path, time::Duration};

const FOLDER: &str = "failures";
/// One nobody read in this long says nothing of a message that waits now.
const KEPT: Duration = Duration::from_secs(3_600);

/// Notes that a hook could not read `key`'s queue in the hook channel
/// `channel`. A key is a valid file name (`take_next` refuses any other).
pub(super) fn note(channel: &Path, key: &str) {
    let folder = channel.join(FOLDER);
    if crate::os::private_directory(&folder).is_ok() {
        let _ = crate::delivery::atomic_json(&folder.join(format!("{key}.json")), &());
    }
}

/// The queues hooks could not read since this was last asked; the notes of
/// them are removed.
pub(crate) fn take(channel: &Path) -> Vec<String> {
    let files = fs::read_dir(channel.join(FOLDER));
    let mut keys = Vec::new();
    for file in files.into_iter().flatten().flatten() {
        let path = file.path();
        if path.extension().is_none_or(|kind| kind != "json") {
            continue;
        }
        let recent = file
            .metadata()
            .and_then(|file| file.modified())
            .is_ok_and(|at| at.elapsed().unwrap_or_default() < KEPT);
        let removed = fs::remove_file(&path).is_ok();
        if let Some(key) = path.file_stem().and_then(|key| key.to_str()) {
            if recent && removed {
                keys.push(key.to_owned());
            }
        }
    }
    keys
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_is_read_once_however_often_it_was_noted() {
        let root = tempfile::tempdir().unwrap();
        let channel = root.path().join("hook-channel");
        crate::os::private_directory(&channel).unwrap();
        assert!(take(&channel).is_empty());
        note(&channel, "cursor--s1");
        note(&channel, "cursor--s1");
        assert_eq!(take(&channel), ["cursor--s1"]);
        assert!(take(&channel).is_empty());
    }
}
