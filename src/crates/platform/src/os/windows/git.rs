//! The git a repository's state is read with on Windows.
use std::path::PathBuf;

/// Git for Windows on the app's `PATH`, else where its installer puts it.
pub(crate) fn git_command() -> Option<PathBuf> {
    std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter()
        .chain(
            std::env::var_os("ProgramFiles")
                .map(|programs| PathBuf::from(programs).join("Git").join("cmd")),
        )
        .map(|folder| folder.join("git.exe"))
        .find(|path| path.is_file())
}
