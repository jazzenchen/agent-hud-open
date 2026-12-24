use super::*;

#[test]
fn antigravity_switches_one_file_per_session_on_either_log_event() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("antigravity/brain");
    let dir = root.join("one/.system_generated/logs");
    let compact = dir.join(transcript::COMPACT);
    let full = dir.join(transcript::FULL);
    let other = root
        .join("two/.system_generated/logs")
        .join(transcript::FULL);
    fs::create_dir_all(&dir).unwrap();
    fs::create_dir_all(other.parent().unwrap()).unwrap();
    fs::write(&compact, "compact").unwrap();
    fs::write(&other, "full only").unwrap();
    let roots = [(root, "antigravity")];
    let mut listing = LogFiles::default();
    assert!(listing.refresh(&roots, &[]).is_empty());
    assert_eq!(
        listing.changed,
        HashSet::from([compact.clone(), other.clone()])
    );

    fs::write(&full, "full").unwrap();
    assert!(listing.stale(&roots, std::slice::from_ref(&compact)));
    listing.note_changes(Some(HashSet::from([compact.clone()])));
    assert!(listing.refresh(&roots, &[]).is_empty());
    assert_eq!(listing.changed, HashSet::from([full.clone()]));
    assert_eq!(listing.removed, HashSet::from([compact.clone()]));

    // Appending to the compact file cannot cause a second read.
    fs::write(&compact, "compact has more bytes").unwrap();
    assert!(!listing.stale(&roots, std::slice::from_ref(&compact)));
    listing.note_changes(Some(HashSet::from([compact.clone(), full.clone()])));
    assert!(listing.refresh(&roots, &[]).is_empty());
    assert!(listing.changed.is_empty());
    assert!(listing.removed.is_empty());

    // Directory notifications and full reconciliation must make the same choice.
    for paths in [Some(HashSet::from([dir])), None] {
        listing.note_changes(paths);
        assert!(listing.refresh(&roots, &[]).is_empty());
        assert_eq!(listing.files.len(), 2);
        assert!(listing.files.contains_key(&full));
        assert!(listing.files.contains_key(&other));
    }

    fs::remove_file(&full).unwrap();
    listing.note_changes(Some(HashSet::from([full.clone()])));
    assert!(listing.refresh(&roots, &[]).is_empty());
    assert_eq!(listing.removed, HashSet::from([full.clone()]));
    assert_eq!(listing.changed, HashSet::from([compact.clone()]));

    // An active log check also catches a missed creation event.
    fs::write(&full, "new full").unwrap();
    assert!(listing
        .refresh(&roots, std::slice::from_ref(&compact))
        .is_empty());
    assert_eq!(listing.removed, HashSet::from([compact]));
    assert_eq!(listing.changed, HashSet::from([full]));
}

#[cfg(unix)]
mod unix {
    use super::*;

    #[test]
    fn antigravity_never_follows_a_symlink_to_a_full_log() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("antigravity/brain");
        let dir = root.join("one/.system_generated/logs");
        let compact = dir.join(transcript::COMPACT);
        let full = dir.join(transcript::FULL);
        fs::create_dir_all(&dir).unwrap();
        fs::write(&compact, "compact").unwrap();
        let outside = temp.path().join("outside");
        fs::write(&outside, "not a transcript").unwrap();
        std::os::unix::fs::symlink(&outside, &full).unwrap();
        let roots = [(root, "antigravity")];
        let mut listing = LogFiles::default();
        assert!(listing.refresh(&roots, &[]).is_empty());
        assert_eq!(listing.changed, HashSet::from([compact.clone()]));
        listing.note_changes(Some(HashSet::from([full])));
        assert!(listing.refresh(&roots, &[]).is_empty());
        assert_eq!(listing.files.len(), 1);
        assert!(listing.files.contains_key(&compact));
    }
}

/// The stat-only look between passes reads no file and changes nothing:
/// it says whether a held log no longer matches the listing.
#[test]
fn a_stale_look_sees_a_grown_or_gone_log_and_leaves_the_listing_alone() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join(".claude/projects");
    let path = root.join("p/s.jsonl");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, "{}\n").unwrap();
    let roots = vec![(root, "claude")];
    let mut files = LogFiles::default();
    files.refresh(&roots, &[]);
    let active = vec![path.clone()];
    assert!(!files.stale(&roots, &active));
    assert!(files.next_reconcile().is_some());
    fs::write(&path, "{}\n{}\n").unwrap();
    assert!(files.stale(&roots, &active));
    assert!(files.stale(&roots, &active), "the look changed nothing");
    files.refresh(&roots, &active);
    assert!(files.changed.contains(&path));
    assert!(!files.stale(&roots, &active));
    fs::remove_file(&path).unwrap();
    assert!(files.stale(&roots, &active));
    assert!(
        !files.stale(&roots, &[]),
        "only the held logs are looked at"
    );
}

#[test]
fn claude_and_codex_list_no_hidden_files_and_codex_only_rollouts() {
    let home = std::env::temp_dir();
    let claude = home.join(".claude/projects");
    let codex = home.join(".codex/sessions");
    let roots = [(claude.clone(), "claude"), (codex.clone(), "codex")];
    assert!(accepts(&claude.join("p/s.jsonl"), &roots));
    assert!(!accepts(&claude.join("p/.s.jsonl"), &roots));
    assert!(!accepts(&claude.join(".trash/s.jsonl"), &roots));
    let day = codex.join("2026/10/21");
    assert!(accepts(&day.join("rollout-a.jsonl"), &roots));
    assert!(accepts(&day.join("rollout-a.jsonl.zst"), &roots));
    assert!(!accepts(&day.join("notes.jsonl"), &roots));
}

#[test]
fn claude_lists_sessions_and_subagents_but_not_workflow_journals() {
    let projects = std::env::temp_dir().join(".claude/projects");
    let session = projects.join("p/a13ae0b7-3ba4-4e35-af3f-80f8fb300c67");
    let roots = [(projects, "claude")];
    assert!(accepts(&session.with_extension("jsonl"), &roots));
    let subagents = session.join("subagents");
    assert!(accepts(&subagents.join("agent-a1.jsonl"), &roots));
    let workflow = subagents.join("workflows/wf_93f53f2f-2ce");
    assert!(accepts(&workflow.join("agent-a2.jsonl"), &roots));
    assert!(!accepts(&workflow.join("journal.jsonl"), &roots));
}

/// A reader opening a database leaves an empty write-ahead log beside it:
/// that is no change to the database, so the next read does not start over.
/// A write-ahead log with writes in it is one.
#[test]
fn an_empty_write_ahead_log_is_no_change_to_its_database() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("antigravity/conversations/a.db");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, b"db").unwrap();
    // The WAL has a later timestamp even on filesystems with coarse clock resolution.
    fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(60))
        .unwrap();
    let modified = |path: &Path| stamp(path, "antigravity", &fs::metadata(path).unwrap()).modified;
    let before = modified(&path);
    let wal = path.with_extension("db-wal");
    fs::write(&wal, b"").unwrap();
    assert_eq!(modified(&path), before);
    fs::write(&wal, b"writes").unwrap();
    assert_ne!(modified(&path), before);
}

#[test]
fn unchanged_codex_archives_reuse_cached_decoded_length_without_reopening() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join(".codex/sessions");
    let archive = root.join("2026/10/21/rollout-cache.jsonl.zst");
    fs::create_dir_all(archive.parent().unwrap()).unwrap();

    let write_zst = |content: &[u8]| {
        let mut encoder = zstd::Encoder::new(Vec::new(), 1).unwrap();
        encoder
            .set_pledged_src_size(Some(content.len() as u64))
            .unwrap();
        std::io::Write::write_all(&mut encoder, content).unwrap();
        fs::write(&archive, encoder.finish().unwrap()).unwrap();
    };

    write_zst(b"{\"line\":1}\n");
    let roots = vec![(root, "codex")];
    let mut files = LogFiles::default();

    let before = crate::compressed::header_reads();
    files.refresh(&roots, &[]);
    let after_first = crate::compressed::header_reads();
    assert_eq!(
        after_first - before,
        1,
        "first scan reads the zstd header once"
    );
    assert_eq!(files.files[&archive].length, 11);

    // Force a full reconcile (`changes = None`) without touching the archive on disk.
    files.note_changes(None);
    files.refresh(&roots, std::slice::from_ref(&archive));
    assert!(!files.stale(&roots, std::slice::from_ref(&archive)));
    assert_eq!(
        crate::compressed::header_reads(),
        after_first,
        "reconcile and stale checks reuse cached frame length with zero File::open calls"
    );

    // Rewriting the archive with a different decoded length invalidates the cache.
    write_zst(b"{\"line\":1}\n{\"line\":222}\n");
    files.note_changes(None);
    files.refresh(&roots, &[]);
    assert_eq!(files.files[&archive].length, 24);
    assert_eq!(crate::compressed::header_reads(), after_first + 1);
}
