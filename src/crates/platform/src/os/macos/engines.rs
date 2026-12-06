//! Where each client's command line may be on macOS.
use super::super::{path_entries, unix, Environment};
use super::registered_applications;
use std::path::{Path, PathBuf};

/// Where a client's command line may be, in the order taken, and which of
/// those are copies an app carries inside itself: known here, where each is
/// listed, not read off the path.
pub(crate) fn engine_places(
    home: &Path,
    env: &Environment,
    name: &str,
) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let mut paths = Vec::new();
    let mut carried = Vec::new();
    if name == "kimi" {
        paths.push(unix::kimi_code(home, env));
    }
    // WorkBuddy's key is read only by the WorkBuddy app itself, never by
    // whatever else on PATH carries the name.
    if name == "workbuddy-app" {
        let mut apps: Vec<PathBuf> = [PathBuf::from("/Applications"), home.join("Applications")]
            .into_iter()
            .map(|root| root.join("WorkBuddy.app"))
            .collect();
        if !apps.iter().any(|app| app.is_dir()) {
            apps.extend(registered_applications("com.tencent.workbuddy.mac"));
        }
        for app in apps {
            let plist =
                std::fs::read_to_string(app.join("Contents/Info.plist")).unwrap_or_default();
            if !plist.contains("com.workbuddy.workbuddy-ai") {
                paths.push(app.join("Contents/MacOS/Electron"));
                paths.push(app.join("Contents/MacOS/WorkBuddy"));
            }
        }
        return (paths.clone(), paths);
    }
    // The copies Codex's and ChatGPT's apps carry come after the person's
    // own command line (`~/.bun/bin`, Homebrew, PATH): one they installed is
    // the one they mean, and runs as their terminal's does.
    let mut codex_apps = Vec::new();
    if name == "codex" {
        let paths = &mut codex_apps;
        let engines = |app: PathBuf| {
            [
                "Contents/Resources/codex-cli/bin/codex",
                "Contents/Resources/codex",
            ]
            .map(|tail| app.join(tail))
        };
        for root in [PathBuf::from("/Applications"), home.join("Applications")] {
            for app in ["Codex.app", "ChatGPT.app"] {
                paths.extend(engines(root.join(app)));
            }
        }
        // Then the app wherever Launch Services finds it, as when it was
        // renamed or installed elsewhere (agent-hud-native-open CodexLocator); asked
        // only when no app sits under a known name.
        if !paths.iter().any(|path| unix::executable(path)) {
            for app in registered_applications("com.openai.codex") {
                paths.extend(engines(app));
            }
        }
        carried.extend(paths.iter().cloned());
    }
    paths.extend([
        home.join(".local/bin").join(name),
        home.join(".bun/bin").join(name),
        home.join(".claude/local").join(name),
        PathBuf::from("/opt/homebrew/bin").join(name),
        PathBuf::from("/usr/local/bin").join(name),
    ]);
    if name == "claude" {
        paths.extend(unix::newest(&home.join(".local/share/claude/versions")));
    }
    paths.extend(path_entries(env).into_iter().map(|dir| dir.join(name)));
    paths.extend(codex_apps);
    if name == "opencode" {
        // OpenCode's install script's folder, then the copy of the command
        // line its desktop app carries: `Resources/opencode-cli` in the
        // Electron app, `MacOS/opencode-cli` in the earlier Tauri one.
        paths.push(home.join(".opencode/bin/opencode"));
        let from = paths.len();
        for root in [PathBuf::from("/Applications"), home.join("Applications")] {
            for app in ["OpenCode.app", "OpenCode Beta.app"] {
                let app = root.join(app).join("Contents");
                paths.push(app.join("Resources/opencode-cli"));
                paths.push(app.join("MacOS/opencode-cli"));
            }
        }
        carried.extend(paths[from..].iter().cloned());
    }
    if matches!(name, "agy" | "antigravity") {
        paths.push(home.join(".antigravity/antigravity/bin").join(name));
        let from = paths.len();
        let bundled = |app: PathBuf| {
            [
                "Contents/Resources/app/bin/agy",
                "Contents/Resources/app/bin/antigravity",
                "Contents/Resources/bin/agy",
                // Gemini.app (Antigravity 2.0 Desktop) keeps its own copy here.
                "Contents/Helpers/agy",
            ]
            .map(|tail| app.join(tail))
        };
        for root in [PathBuf::from("/Applications"), home.join("Applications")] {
            for app in ["Antigravity.app", "Antigravity IDE.app", "Gemini.app"] {
                paths.extend(bundled(root.join(app)));
            }
        }
        if !paths.iter().any(|path| unix::executable(path)) {
            for id in ["com.google.antigravity", "com.google.GeminiMacOS"] {
                for app in registered_applications(id) {
                    paths.extend(bundled(app));
                }
            }
        }
        carried.extend(paths[from..].iter().cloned());
    }
    if name == "claude" {
        let from = paths.len();
        for version in unix::newest(&home.join("Library/Application Support/Claude/claude-code")) {
            for build in unix::newest(&version) {
                paths.push(build.join("claude.app/Contents/MacOS/claude"));
            }
        }
        carried.extend(paths[from..].iter().cloned());
    }
    (paths, carried)
}
