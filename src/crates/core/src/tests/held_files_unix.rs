use std::{fs, os::unix::fs::PermissionsExt, path::*};

pub struct Held(PathBuf);

/// Keeps `file` from being read until dropped; None for root, who reads all.
pub fn hold(file: &Path) -> Option<Held> {
    fs::set_permissions(file, fs::Permissions::from_mode(0o000)).unwrap();
    let held = Held(file.to_owned());
    fs::File::open(file).is_err().then_some(held)
}
impl Drop for Held {
    fn drop(&mut self) {
        fs::set_permissions(&self.0, fs::Permissions::from_mode(0o600)).unwrap();
    }
}
