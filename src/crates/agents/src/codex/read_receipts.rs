//! Whether the person has read a thread's latest reply, as Codex keeps it in
//! its database (`state_5.sqlite`, table `thread_read_receipts`, since its
//! migration 61; an older Codex has no such table). Each row names turns by
//! the same id as the rollout's `turn_id`: `last_published_turn` is the
//! latest turn that finished, and `first_unread_turn` the first one the
//! person has not read since. Codex sets that one as a turn finishes, only
//! while it is empty; opening the thread empties it (NULL); "mark unread"
//! sets a turn, or `''` for unread from the start. Turn ids are UUIDv7,
//! which sort by when they were made.
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use std::{collections::HashMap, path::Path, time::Duration};

/// One thread's receipt.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Receipt {
    pub first_unread: Option<String>,
    pub last_published: Option<String>,
}

impl Receipt {
    /// Whether the person has read `turn`'s reply since it came; None where
    /// the receipt does not say: Codex has recorded no turn as late as it
    /// yet, or the turn is not one of Codex's ids.
    pub fn seen(&self, turn: &str) -> Option<bool> {
        let turn = turn_id(turn)?;
        let published = turn_id(self.last_published.as_deref()?)?;
        if published < turn {
            return None;
        }
        Some(match self.first_unread.as_deref() {
            None => true,
            Some(first) => turn_id(first).is_some_and(|first| first > turn),
        })
    }
}

/// A turn id as it sorts: lowercase. None for one that is no UUID, as the id
/// a log without turn ids is given (`completed-…`).
fn turn_id(id: &str) -> Option<String> {
    let uuid = id.len() == 36
        && id.bytes().enumerate().all(|(at, byte)| match at {
            8 | 13 | 18 | 23 => byte == b'-',
            _ => byte.is_ascii_hexdigit(),
        });
    uuid.then(|| id.to_ascii_lowercase())
}

/// The receipts of `threads` in the database of the Codex `home`, by thread
/// id; a thread with none is left out, and every one where this Codex keeps
/// no receipts. None where the database cannot be read now.
pub fn read(home: &Path, threads: &[&str]) -> Option<HashMap<String, Receipt>> {
    let database = home.join("state_5.sqlite");
    if !database.is_file() {
        return Some(HashMap::new());
    }
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let db = Connection::open_with_flags(database, flags).ok()?;
    // A writer delays the look by 50 ms at most; it is read again next time.
    db.busy_timeout(Duration::from_millis(50)).ok()?;
    let known =
        "SELECT 1 FROM pragma_table_info('thread_read_receipts') WHERE name='last_published_turn'";
    let has = db.query_row(known, [], |_| Ok(())).optional().ok()?;
    if has.is_none() {
        return Some(HashMap::new());
    }
    let sql = "SELECT first_unread_turn, last_published_turn FROM thread_read_receipts WHERE thread_id=?1";
    let mut query = db.prepare(sql).ok()?;
    let mut receipts = HashMap::new();
    for thread in threads {
        let row = query.query_row([thread], |row| {
            Ok(Receipt {
                first_unread: row.get(0)?,
                last_published: row.get(1)?,
            })
        });
        match row.optional().ok()? {
            Some(receipt) => receipts.insert((*thread).to_owned(), receipt),
            None => continue,
        };
    }
    Some(receipts)
}

#[cfg(test)]
#[path = "read_receipts_tests.rs"]
mod tests;
