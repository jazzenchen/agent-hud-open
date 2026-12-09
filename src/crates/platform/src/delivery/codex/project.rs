//! A Codex Desktop project: its identity and the folders it covers. Listed
//! and made on Windows (`projects`); a start on any system names the one it
//! joins.
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Project {
    pub(super) id: String,
    /// Each root as Codex lists it, and as the file system resolves it.
    pub(super) roots: Vec<(PathBuf, PathBuf)>,
}

impl Project {
    pub(crate) fn id(&self) -> &str {
        &self.id
    }

    pub(crate) fn roots(&self) -> impl Iterator<Item = &Path> {
        self.roots.iter().map(|(path, _)| path.as_path())
    }
}
