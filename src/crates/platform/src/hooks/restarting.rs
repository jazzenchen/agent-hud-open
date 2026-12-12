//! Word that the app is coming back: whoever restarts it (an update, a test
//! build relaunched) leaves a deadline beside the hooks channel first, and the
//! next app clears it once it listens. A permission request that finds no app
//! while the word stands waits for the next one instead of falling to the
//! client's own prompt, where Agent HUD could no longer answer it. An app the
//! person quit leaves no word, so nothing waits for it.
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// The longest a restart may announce: a hook waits no longer than this
/// however far off the word says.
const LONGEST: Duration = Duration::from_secs(180);

fn path(data: &Path) -> PathBuf {
    data.join("hooks/restarting")
}

fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis())
}

/// Says the app is about to go and will be back `within` this long.
pub fn announce(data: &Path, within: Duration) -> Result<(), String> {
    let until = now_ms() + within.min(LONGEST).as_millis();
    crate::os::private_directory(&data.join("hooks"))?;
    std::fs::write(path(data), until.to_string())
        .map_err(|_| "The restart could not be announced".to_string())
}

/// The next app listens: the word is done.
pub(super) fn clear(data: &Path) {
    let _ = std::fs::remove_file(path(data));
}

/// Until when a restart said the app will be back, if that is still ahead.
pub(super) fn expected(data: &Path) -> Option<Instant> {
    let until: u128 = std::fs::read_to_string(path(data))
        .ok()?
        .trim()
        .parse()
        .ok()?;
    let left = until.checked_sub(now_ms())?;
    let left = Duration::from_millis(u64::try_from(left).ok()?).min(LONGEST);
    (!left.is_zero()).then(|| Instant::now() + left)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_restart_is_awaited_until_its_deadline_and_cleared_by_the_next_app() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("data");
        assert!(expected(&data).is_none(), "no word, nothing to wait for");
        announce(&data, Duration::from_secs(30)).unwrap();
        let until = expected(&data).unwrap();
        assert!(until > Instant::now() + Duration::from_secs(25));
        clear(&data);
        assert!(expected(&data).is_none());
    }

    #[test]
    fn a_passed_or_unreadable_word_is_none_and_a_far_one_is_capped() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("data");
        crate::os::private_directory(&data.join("hooks")).unwrap();
        std::fs::write(path(&data), (now_ms() - 1_000).to_string()).unwrap();
        assert!(expected(&data).is_none());
        std::fs::write(path(&data), "soon").unwrap();
        assert!(expected(&data).is_none());
        std::fs::write(path(&data), (now_ms() + 86_400_000).to_string()).unwrap();
        assert!(expected(&data).unwrap() <= Instant::now() + LONGEST);
    }
}
