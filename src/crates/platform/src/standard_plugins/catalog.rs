//! A manifest describes what a plugin can receive. Only the user's separate
//! grant can select a subset of those events or authorize content.
use super::*;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

#[derive(Clone, Deserialize, Serialize)]
#[serde(untagged, deny_unknown_fields)]
pub(super) enum Grant {
    All(Vec<String>),
    Selected {
        permissions: Vec<String>,
        events: Vec<String>,
    },
}
impl Grant {
    pub(super) fn permissions(&self) -> &[String] {
        match self {
            Self::All(p) | Self::Selected { permissions: p, .. } => p,
        }
    }
    pub(super) fn includes(&self, kind: &str) -> bool {
        match self {
            Self::All(_) => true,
            Self::Selected { events, .. } => events.iter().any(|s| s == kind),
        }
    }
}
pub(super) type Grants = BTreeMap<String, Grant>;
pub(super) fn grants(base: &Path) -> Result<Grants, String> {
    match fs::read(base.join("enabled-plugins.json")) {
        Ok(bytes) => {
            serde_json::from_slice(&bytes).map_err(|e| format!("enabled-plugins.json: {e}"))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Grants::new()),
        Err(e) => Err(e.to_string()),
    }
}

pub(super) struct Plugin {
    pub folder: PathBuf,
    pub manifest: Manifest,
    pub revision: String,
}

impl Plugin {
    pub(super) fn load(root: &Path, name: &str) -> Option<Self> {
        if name.is_empty()
            || !name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
        {
            return None;
        }
        let folder = root.join(name).canonicalize().ok()?;
        if folder.parent() != Some(root) {
            return None;
        }
        let path = folder.join("plugin.json");
        if !path.is_file() {
            return None;
        }
        let bytes = fs::read(path).ok()?;
        let manifest: Manifest = serde_json::from_slice(&bytes).ok()?;
        if manifest.name != name || manifest.permissions.iter().any(|p| p != "content") {
            return None;
        }
        Some(Self {
            folder,
            manifest,
            revision: format!("{:x}", Sha256::digest(bytes)),
        })
    }
    pub(super) fn content(&self) -> bool {
        self.manifest.permissions.iter().any(|p| p == "content")
    }
    pub(super) fn authorized(&self, grant: &Grant) -> bool {
        self.manifest
            .permissions
            .iter()
            .all(|p| grant.permissions().contains(p))
    }
    pub(super) fn events(&self) -> Vec<&'static str> {
        StandardEvent::types()
            .filter(|event| {
                self.manifest
                    .hooks
                    .iter()
                    .any(|(pattern, hooks)| !hooks.is_empty() && matches_event(pattern, event))
            })
            .collect()
    }
    pub(super) fn targets(&self) -> Option<BTreeSet<String>> {
        self.manifest
            .hooks
            .values()
            .flatten()
            .map(|hook| match &hook.target {
                Target::Command { command } => {
                    command_path(&self.folder, command).map(|_| command.display().to_string())
                }
                // Never send webhook credentials, paths or query tokens to the view.
                Target::Http { url } => endpoint(url).map(|u| u.origin().ascii_serialization()),
            })
            .collect()
    }
}

pub(super) fn command_path(folder: &Path, command: &Path) -> Option<PathBuf> {
    if command.is_absolute() {
        return None;
    }
    let path = folder.join(command).canonicalize().ok()?;
    (path.starts_with(folder) && path.is_file()).then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn wildcard_selection_never_adds_events_or_discloses_webhook_tokens() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        fs::create_dir(root.join("log")).unwrap();
        fs::write(root.join("log/plugin.json"),json!({
            "name":"log","hooks":{"session.request.*":[{"type":"http","url":"https://example.org/private?key=secret"}]}
        }).to_string()).unwrap();
        let plugin = Plugin::load(&root, "log").unwrap();
        assert_eq!(
            plugin.events(),
            ["session.request.opened", "session.request.closed"]
        );
        assert_eq!(
            plugin.targets().unwrap(),
            BTreeSet::from(["https://example.org".into()])
        );
        assert!(!plugin.revision.is_empty());
        let selected: Grant =
            serde_json::from_value(json!({"permissions":[],"events":["session.request.closed"]}))
                .unwrap();
        assert!(selected.includes("session.request.closed"));
        assert!(!selected.includes("session.request.opened"));
        let all: Grant = serde_json::from_value(json!([])).unwrap();
        assert!(all.includes("session.request.opened"));
    }
}
