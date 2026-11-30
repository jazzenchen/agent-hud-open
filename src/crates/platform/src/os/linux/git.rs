//! The git a repository's state is read with on Linux.
use std::path::PathBuf;

/// The first git on the app's `PATH`, else the system's.
pub(crate) fn git_command() -> Option<PathBuf> {
    std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter()
        .chain([PathBuf::from("/usr/bin")])
        .map(|folder| folder.join("git"))
        .find(|path| path.is_file())
}
