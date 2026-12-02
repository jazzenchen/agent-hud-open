//! The optional transcript sources for the two CLIs with configurable homes.
use super::homes;
use agent_hud_core::SourceRoot;
use serde_json::Value;
use std::{collections::HashSet, path::Path};

pub fn with_profile_transcripts(
    base: &[SourceRoot],
    home: &Path,
    settings: &Value,
) -> Vec<SourceRoot> {
    let mut roots = base.to_vec();
    if settings["includeExtraAccountTranscripts"] != true {
        return roots;
    }
    let canonical = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_owned());
    let mut seen: HashSet<_> = roots
        .iter()
        .map(|root| (root.provider, canonical(&root.path)))
        .collect();
    let mut add = |key: &str, sources: &[(&'static str, &str)]| {
        for dir in homes::paths(home, &settings[key]).unwrap_or_default() {
            for &(provider, leaf) in sources {
                let path = dir.join(leaf);
                if seen.insert((provider, canonical(&path))) {
                    roots.push(SourceRoot { path, provider });
                }
            }
        }
    };
    add("claudeHomes", &[("claude", "projects")]);
    add(
        "codexHomes",
        &[
            ("codex", "sessions"),
            ("codex", "archived_sessions"),
            ("codex-index", "session_index.jsonl"),
        ],
    );
    roots
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_explicit_opt_in_adds_extra_cli_transcripts_and_skips_duplicates() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("user");
        let base = [SourceRoot {
            provider: "claude",
            path: home.join("first/projects"),
        }];
        let mut settings = json!({"claudeHomes":["~/first", "~/second"], "codexHomes":["~/work"]});
        assert_eq!(with_profile_transcripts(&base, &home, &settings).len(), 1);
        settings["includeExtraAccountTranscripts"] = json!(true);
        let expanded = with_profile_transcripts(&base, &home, &settings);
        assert_eq!(expanded.len(), 5);
        assert!(expanded
            .iter()
            .any(|root| root.path == home.join("work/session_index.jsonl")
                && root.provider == "codex-index"));
        assert!(expanded
            .iter()
            .any(|root| root.path == home.join("second/projects") && root.provider == "claude"));
    }
}
