//! Read Codex roots locally for remote offers. Local and agent offers stay recent-only.
use super::*;

#[derive(Default)]
pub(super) struct ProjectCatalog;

impl ProjectCatalog {
    pub(super) fn roots(&self, starts: &SessionStarts) -> Vec<PathBuf> {
        let home = &starts.config.codex_data;
        if let Some(roots) = workspaces::sqlite_roots(
            &home.join("state_5.sqlite"),
            "SELECT path FROM project_roots",
        ) {
            return roots;
        }
        // Desktop before the app-server project migration.
        let state = read_json(&home.join(".codex-global-state.json"));
        state["local-projects"]
            .as_object()
            .into_iter()
            .flat_map(|items| items.values())
            .filter_map(|item| item["rootPaths"].as_array())
            .flatten()
            .filter_map(Value::as_str)
            .map(PathBuf::from)
            .collect()
    }
    pub(super) fn offer_folders(
        &self,
        starts: &SessionStarts,
        recent: impl Iterator<Item = PathBuf>,
    ) -> Vec<String> {
        starts.recent_folders(recent)
    }
}

impl SessionStarts {
    pub(super) fn can_start_codex(&self) -> bool {
        self.executable(Provider::Codex).is_some()
    }

    pub(super) fn codex_start_project(
        &self,
        _folder: &Path,
        _request: &StartRequest,
        _server: &mut Option<codex::WarmServer>,
    ) -> Result<Option<codex::Project>> {
        Ok(None)
    }
}
