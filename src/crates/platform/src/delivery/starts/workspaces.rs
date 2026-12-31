//! Saved project roots. The picker only reads native catalogs. Registration
//! belongs to the selected client's start, after authorization.
use super::*;

impl SessionStarts {
    /// Harness's workspaces in its own order, absolute paths only.
    pub(super) fn deepseek_workspaces(&self) -> Vec<PathBuf> {
        let home =
            crate::hud_tools::Places::new(&self.config.home, &self.client_environment()).deepseek;
        harness_roots(&home)
    }

    pub(super) fn antigravity_projects(&self, env: &crate::os::Environment) -> PathBuf {
        crate::os::variable(env, "GEMINI_CLI_HOME")
            .unwrap_or_else(|| self.config.home.join(".gemini"))
            .join("config/projects")
    }

    pub(super) fn native_roots(&self, follows: &impl Fn(&str) -> bool) -> Vec<PathBuf> {
        let mut roots = Vec::new();
        if follows(Provider::Codex.as_str()) {
            roots.extend(self.codex_projects.roots(self));
        }
        let home = &self.config.home;
        let env = self.client_environment();
        if follows(Provider::DeepSeek.as_str()) {
            let places = crate::hud_tools::Places::new(home, &env);
            for base in places.deepseek_homes() {
                roots.extend(harness_roots(&base));
            }
        }
        if follows(Provider::Antigravity.as_str()) {
            roots.extend(
                antigravity::active_projects(&self.antigravity_projects(&env))
                    .flat_map(|(_, paths)| paths),
            );
        }
        if follows(Provider::Kimi.as_str()) {
            let kimi = crate::os::variable(&env, "KIMI_CODE_HOME")
                .unwrap_or_else(|| home.join(".kimi-code"));
            // Migration leaves the old file behind. Never revive its deleted roots.
            let catalog = if kimi.join("projects.json").exists() {
                "projects"
            } else {
                "workspaces"
            };
            let data = read_json(&kimi.join(format!("{catalog}.json")));
            if let Some(items) = data[catalog].as_object() {
                roots.extend(
                    items
                        .values()
                        .filter_map(|row| row["root"].as_str())
                        .map(PathBuf::from),
                );
            }
        }
        if follows(Provider::OpenCode.as_str()) {
            for db in crate::os::resolve(home, &env, &runs::OPENCODE_DATABASE) {
                // The global project uses "/" as a placeholder for non-repositories.
                if let Some(paths) =
                    sqlite_roots(&db, "SELECT worktree FROM project WHERE id != 'global'")
                {
                    roots.extend(paths);
                }
            }
        }
        roots
    }
}

pub(super) fn sqlite_roots(file: &Path, sql: &str) -> Option<Vec<PathBuf>> {
    use rusqlite::{Connection, OpenFlags};
    if !file.is_file() {
        return None;
    }
    let db = Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    db.busy_timeout(Duration::ZERO).ok()?;
    let mut query = db.prepare(sql).ok()?;
    let rows = query
        .query_map([], |row| row.get::<_, String>(0).map(PathBuf::from))
        .ok()?;
    rows.collect::<rusqlite::Result<_>>().ok()
}

fn harness_roots(home: &Path) -> Vec<PathBuf> {
    let file = read_json(&home.join("storages").join("workspace.json"));
    let tables = &file["tables"];
    file["global"]["workspaceIds"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|id| {
            let workspace = &tables["workspaces"][id.as_str()?];
            // Harness 0.4 moved the starting directory to the first
            // resource of the default environment. Additional resources
            // are accessible folders, never alternative start locations.
            if let Some(path) = workspace["path"].as_str() {
                return Some(path);
            }
            let environment = workspace["defaultEnvironmentId"].as_str()?;
            let first = &tables["environments"][environment]["resources"][0];
            if first["kind"] != "dir" {
                return None;
            }
            first["path"].as_str()
        })
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .collect()
}
