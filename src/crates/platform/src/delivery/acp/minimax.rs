//! Manual continuation of an existing MiniMax Code session.
use super::*;

impl AcpDriver {
    /// Resume only the exact existing, unarchived root session, in its recorded folder.
    pub(in crate::delivery) fn send_minimax(
        &self,
        session: &str,
        text: &str,
    ) -> Result<(), AcpError> {
        no_command(text)?;
        let provider = Provider::MiniMaxCode;
        let (acp, command) = self.installed(provider)?;
        let env = |key: &str| {
            command
                .environment
                .get(key)
                .cloned()
                .or_else(|| std::env::var(key).ok())
        };
        let file = agent_hud_agents::minimax_code::HISTORY
            .resolve(&self.config.home, &env, &crate::os::Disk)
            .into_iter()
            .next();
        let unavailable =
            || AcpError::Failed("MiniMax Code session or workspace is unavailable".into());
        let session_id = (acp.server_session)(session);
        let db = rusqlite::Connection::open_with_flags(
            file.ok_or_else(unavailable)?,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .map_err(|_| unavailable())?;
        let folder = workspace(&db, session_id, chrono::Utc::now().timestamp_millis())?;
        drop(db);
        // The client's own turn lock still decides a race after this read.
        self.acp
            .send(&command, session_id, &folder, text, &[])
            .map_err(|error| self.told(provider, error))
    }
}

fn workspace(
    db: &rusqlite::Connection,
    session_id: &str,
    now_ms: i64,
) -> Result<PathBuf, AcpError> {
    let missing = || AcpError::Failed("MiniMax Code session or workspace is unavailable".into());
    let (folder, lease): (PathBuf, Option<i64>) = db.query_row(
            "SELECT workspace_dir,
                    (SELECT MAX(expires_at_ms) FROM local_runtime_session_locks WHERE session_id = ?1)
             FROM local_runtime_sessions
             WHERE session_id = ?1 AND parent_session_id IS NULL AND COALESCE(archived, 0) = 0",
            [session_id],
            |row| Ok((PathBuf::from(row.get::<_, String>(0)?), row.get(1)?)),
        ).map_err(|_| missing())?;
    if lease.is_some_and(|ms| ms > now_ms) {
        return Err(AcpError::InUse(IN_USE.into()));
    }
    if !folder.is_absolute() || !folder.is_dir() {
        return Err(missing());
    }
    Ok(folder)
}

#[cfg(test)]
#[test]
fn minimax_code_distinguishes_a_busy_session_from_an_unavailable_one() {
    let db = rusqlite::Connection::open_in_memory().unwrap();
    db.execute_batch(
        "CREATE TABLE local_runtime_sessions (
             session_id TEXT PRIMARY KEY, workspace_dir TEXT, parent_session_id TEXT, archived INTEGER);
         CREATE TABLE local_runtime_session_locks (session_id TEXT, expires_at_ms INTEGER);
         INSERT INTO local_runtime_session_locks VALUES ('mvs_busy', 100);",
    ).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("workspace");
    std::fs::create_dir(&folder).unwrap(); // plain directory
    db.execute(
        "INSERT INTO local_runtime_sessions VALUES ('mvs_busy', ?1, NULL, 0), ('mvs_archived', ?1, NULL, 1), ('mvs_child', ?1, 'mvs_busy', 0)",
        [folder.to_str().unwrap()],
    ).unwrap();
    assert!(matches!(
        workspace(&db, "mvs_busy", 99),
        Err(AcpError::InUse(_))
    ));
    assert_eq!(workspace(&db, "mvs_busy", 100).unwrap(), folder);
    for id in ["mvs_archived", "mvs_child", "mvs_absent"] {
        assert!(matches!(workspace(&db, id, 99), Err(AcpError::Failed(_))));
    }
}
