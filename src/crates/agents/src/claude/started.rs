//! Where a session of Claude Code, or of a client that keeps its logs alike,
//! was started.
use std::path::Path;

/// The folder a session was started in, from where it is now (`cwd`) and
/// where its log is: a `cd` inside the session moves its cwd, but not its
/// log, which is kept in a folder named after the start (every mark but
/// letters and digits as `-`). The cwd or the folder above it that has that
/// name; none where the session has gone elsewhere altogether.
pub fn started_in<'a>(cwd: &'a str, log: &Path) -> Option<&'a str> {
    let named = log.parent()?.file_name()?.to_str()?;
    let mark = |path: &str| -> String {
        path.chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect()
    };
    Path::new(cwd)
        .ancestors()
        .filter_map(|path| path.to_str())
        .find(|path| mark(path) == named)
}
