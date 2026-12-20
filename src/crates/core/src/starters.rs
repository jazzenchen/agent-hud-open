//! The sessions an agent started through Agent HUD (`start_session`), each
//! with the session that asked for it. Messaging tells them (`set`); the
//! lists read them where the client's own app names no starter
//! (`presentation`, `sessions::families`).
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::RwLock;

/// A session by its source (`claude`, `codex`…) and id.
pub type Key = (String, String);

static STARTERS: RwLock<BTreeMap<Key, Key>> = RwLock::new(BTreeMap::new());
static REVISION: AtomicU64 = AtomicU64::new(0);

// A snapshot test needs a stable revision between renders while another test calls set().
// It still reads STARTERS during each render, so it cannot hold that lock across the renders.
#[cfg(test)]
pub(crate) static TEST_CHANGES: RwLock<()> = RwLock::new(());

/// Every started session with its starter, in place of what was told
/// before; a change moves `revision` on.
pub fn set(starters: BTreeMap<Key, Key>) {
    #[cfg(test)]
    let _change = TEST_CHANGES.write().unwrap();
    let mut known = STARTERS
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if *known != starters {
        *known = starters;
        REVISION.fetch_add(1, Ordering::Relaxed);
    }
}

/// The session that started `source`'s session `id` through Agent HUD.
pub fn of(source: &str, id: &str) -> Option<Key> {
    STARTERS
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(&(source.to_owned(), id.to_owned()))
        .cloned()
}

/// Moves on whenever what `of` answers changes.
pub fn revision() -> u64 {
    REVISION.load(Ordering::Relaxed)
}
