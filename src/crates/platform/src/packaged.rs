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
        let lib = directory.join("../lib");
        places.push(lib.join(app).join(&file));
        // The AppImage renames the executable to agent-hud but keeps the
        // product name for the directory containing the helpers.
        if app == "agent-hud" {
            places.push(lib.join("Agent HUD").join(&file));
        }
    }
    places.into_iter().find(|path| path.is_file())
}

#[cfg(test)]
mod tests {
    use super::packaged_beside;

    /// The deb and AppImage keep the same helper directory but name the
    /// executable differently. The other layouts keep the helpers nearer.
    #[test]
    fn a_packaged_helper_is_found_where_each_system_puts_it() {
        let root = tempfile::tempdir().unwrap();
        let helper = format!("agent-hud-mcp{}", std::env::consts::EXE_SUFFIX);
        for (executable, place) in [
            ("usr/bin/Agent HUD", "usr/lib/Agent HUD"),
            ("appimage/usr/bin/agent-hud", "appimage/usr/lib/Agent HUD"),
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
