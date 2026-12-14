//! A small file of Claude's as last read. A look reads it again only where
//! its time or size changed, and one that can't be read now (its writer holds
//! it) keeps what it said before and is read again at the next look.
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

/// A file's modification time and size.
type Stamp = (Option<SystemTime>, u64);

#[derive(Clone)]
pub(super) struct ReadFile<T> {
    stamp: Stamp,
    pub(super) says: T,
}

/// The files of one look, by path.
pub(super) type ReadFiles<T> = HashMap<PathBuf, ReadFile<T>>;

/// What the file at `path` says by `parse`, `meta` being of now and `kept`
/// of the last look. None where it can't be read and never was.
pub(super) fn read<T>(
    path: &Path,
    meta: &fs::Metadata,
    kept: Option<ReadFile<T>>,
    parse: impl FnOnce(&[u8]) -> T,
) -> Option<ReadFile<T>> {
    let stamp = (meta.modified().ok(), meta.len());
    if kept.as_ref().is_some_and(|kept| kept.stamp == stamp) {
        return kept;
    }
    match fs::read(path) {
        Ok(bytes) => Some(ReadFile {
            stamp,
            says: parse(&bytes),
        }),
        Err(_) => kept,
    }
}
