//! The command lines editors' extensions carry.
use std::path::{Path, PathBuf};

/// The folders editors built on VS Code keep their extensions in.
const EXTENSION_ROOTS: [&str; 11] = [
    ".vscode",
    ".vscode-insiders",
    ".vscode-oss",
    ".cursor",
    ".windsurf",
    ".antigravity",
    ".antigravity-ide",
    ".trae",
    ".trae-cn",
    ".qoder",
    ".kiro",
];

/// The command line an editor extension carries: Claude Code's
/// (`anthropic.claude-code-<version>-<os>/resources/native-binary/claude`)
/// and Codex's (`openai.chatgpt-<version>-<os>/bin/<os>-<cpu>/codex`), the
/// newest version of each editor first. Both run on their own (checked on
/// macOS with Claude Code 2.1.325 in Cursor and Codex 26.1123 in VS Code).
pub(super) fn extension_programs(home: &Path, name: &str) -> Vec<PathBuf> {
    let prefix = match name {
        "claude" => "anthropic.claude-code-",
        "codex" => "openai.chatgpt-",
        _ => return Vec::new(),
    };
    let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    let mut programs = Vec::new();
    for root in EXTENSION_ROOTS {
        let folder = home.join(root).join("extensions");
        let mut versions: Vec<(Vec<u64>, PathBuf)> = std::fs::read_dir(&folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name();
                let version = name.to_str()?.strip_prefix(prefix)?;
                Some((numbers(version), entry.path()))
            })
            .collect();
        versions.sort_by(|a, b| b.cmp(a));
        for (_, extension) in versions {
            if name == "claude" {
                programs.push(extension.join("resources/native-binary").join(&file));
                continue;
            }
            let mut builds: Vec<PathBuf> = std::fs::read_dir(extension.join("bin"))
                .into_iter()
                .flatten()
                .flatten()
                .map(|entry| entry.path().join(&file))
                .collect();
            builds.sort();
            programs.extend(builds);
        }
    }
    programs
}

/// The numbers in a version, to order versions by.
fn numbers(text: &str) -> Vec<u64> {
    text.split(|c: char| !c.is_ascii_digit())
        .filter_map(|part| part.parse().ok())
        .collect()
}
