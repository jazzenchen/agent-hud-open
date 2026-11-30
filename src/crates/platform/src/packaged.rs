//! The programs the package puts with the app: the engine, the MCP relay
//! and the ACP helper (`src/tooling/package-resources.mjs`).
use std::path::{Path, PathBuf};

/// The packaged program `name` beside this executable, when it is there: a
/// development run has none until the package's resources are built.
pub fn packaged(name: &str) -> Option<PathBuf> {
    packaged_beside(&std::env::current_exe().ok()?, name)
}

/// A program the package puts with the app `executable`: in the bundle's
/// `Resources` on macOS, in `resources` or beside the executable on Windows
/// and in a build's own folder, and on Linux in `/usr/lib/<the executable's
/// name>`, where a .deb or .rpm puts an app's resources while the executable
/// itself is in `/usr/bin`.
fn packaged_beside(executable: &Path, name: &str) -> Option<PathBuf> {
    let directory = executable.parent()?;
    let extension = std::env::consts::EXE_SUFFIX;
    let file = format!("{name}{extension}");
    let mut places = vec![
        directory.join("../Resources").join(&file),
        directory.join("resources").join(&file),
        directory.join(&file),
    ];
    if let Some(app) = executable.file_name() {
        places.push(directory.join("../lib").join(app).join(&file));
    }
    places.into_iter().find(|path| path.is_file())
}

#[cfg(test)]
mod tests {
    use super::packaged_beside;

    /// A Linux package keeps the executable in `bin` and its helpers in
    /// `lib/<the executable's name>`; the other layouts keep them nearer.
    #[test]
    fn a_packaged_helper_is_found_where_each_system_puts_it() {
        let root = tempfile::tempdir().unwrap();
        let helper = format!("agent-hud-mcp{}", std::env::consts::EXE_SUFFIX);
        for (executable, place) in [
            ("usr/bin/Agent HUD", "usr/lib/Agent HUD"),
            ("mac/Contents/MacOS/Agent HUD", "mac/Contents/Resources"),
            ("win/Agent HUD.exe", "win/resources"),
            ("build/agent-hud", "build"),
        ] {
            let executable = root.path().join(executable);
            std::fs::create_dir_all(executable.parent().unwrap()).unwrap();
            std::fs::write(&executable, "").unwrap();
            assert!(packaged_beside(&executable, "agent-hud-mcp").is_none());
            let place = root.path().join(place);
            std::fs::create_dir_all(&place).unwrap();
            std::fs::write(place.join(&helper), "").unwrap();
            let found = packaged_beside(&executable, "agent-hud-mcp").unwrap();
            assert_eq!(
                found.canonicalize().unwrap(),
                place.join(&helper).canonicalize().unwrap()
            );
        }
    }
}
