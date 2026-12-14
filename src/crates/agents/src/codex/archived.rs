//! When Codex archived its threads: its rollouts tell that they are archived
//! by their folder, `archived_sessions`, and the time is in its database
//! alone.
use rusqlite::{Connection, OpenFlags};
use std::{collections::HashMap, path::Path, time::Duration};

/// When each archived thread of the Codex `home` was archived, in
/// milliseconds. Empty where the database does not say.
pub fn times(home: &Path) -> HashMap<String, i64> {
    read(&home.join("state_5.sqlite")).unwrap_or_default()
}

fn read(database: &Path) -> rusqlite::Result<HashMap<String, i64>> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let db = Connection::open_with_flags(database, flags)?;
    db.busy_timeout(Duration::from_millis(50))?;
    let mut query =
        db.prepare("SELECT id, archived_at * 1000 FROM threads WHERE archived_at IS NOT NULL")?;
    let rows = query.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    rows.collect()
}
