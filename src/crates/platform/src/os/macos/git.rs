//! The git a repository's state is read with on macOS.
use std::path::{Path, PathBuf};

/// A git that runs without asking for anything: Homebrew's, or the developer
/// tools' own. `/usr/bin/git` is only a stand-in until the developer tools are
/// installed, and running it then puts up their installer, so it is taken
/// only once a developer folder is chosen (`xcode-select`).
pub(crate) fn git_command() -> Option<PathBuf> {
    [
        "/opt/homebrew/bin/git",
        "/usr/local/bin/git",
        "/Library/Developer/CommandLineTools/usr/bin/git",
    ]
    .into_iter()
    .map(PathBuf::from)
    .find(|path| path.is_file())
    .or_else(|| {
        Path::new("/var/db/xcode_select_link")
            .exists()
            .then(|| PathBuf::from("/usr/bin/git"))
    })
}
