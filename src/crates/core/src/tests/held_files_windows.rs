use std::{fs, os::windows::fs::OpenOptionsExt, path::Path};

/// Holds `file` open and shares it with no one until dropped, as a program
/// writing it may.
pub fn hold(file: &Path) -> Option<fs::File> {
    let mut alone = fs::File::options();
    Some(alone.read(true).share_mode(0).open(file).unwrap())
}
