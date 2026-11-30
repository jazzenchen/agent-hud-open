//! The folders each client offers to start in: the latest ten of its own
//! sessions' projects, Codex Desktop projects on Windows, Harness workspaces,
//! and a task with no project.
use super::*;

/// The clients Agent HUD starts sessions in (`Abilities::starts`), in the
/// order they are offered.
pub(in crate::delivery) fn started() -> impl Iterator<Item = Provider> {
    Provider::ALL
        .into_iter()
        .filter(|provider| provider.abilities().starts != crate::delivery::Starts::Nobody)
}

impl SessionStarts {
    pub fn update_offers(&mut self, sessions: &[Value]) -> Vec<StartOffer> {
        let offers = self.offers_for(sessions);
        self.offers = offers.clone();
        offers
    }
    /// What `sessions` offer to start in, without keeping it as the phone's
    /// offers: the latest ten folders per client, and its own task folder.
    pub fn offers_for(&self, sessions: &[Value]) -> Vec<StartOffer> {
        self.offers_by(sessions, By::default())
    }
    /// What `offers_for` gives when `by` asks: no client Agent HUD has closed
    /// starts of for them. `offers_for` does not say, and gives what an agent
    /// may start.
    pub fn offers_by(&self, sessions: &[Value], by: By) -> Vec<StartOffer> {
        let asked = Asked { by, agent: None };
        let mut rows = sessions
            .iter()
            .filter(|session| session["parentId"].is_null())
            .collect::<Vec<_>>();
        rows.sort_by(|a, b| {
            b["updatedAt"]
                .as_str()
                .cmp(&a["updatedAt"].as_str())
                .then_with(|| b["id"].as_str().cmp(&a["id"].as_str()))
        });
        let mut offers = Vec::new();
        let mut claude = None;
        for provider in started() {
            if check_open(self.access, provider, Use::Starts, asked).is_err() {
                continue;
            }
            // Each only where it is installed: Antigravity's app alone will
            // do; Pi and OpenCode need their command line.
            let offered = match provider {
                Provider::DeepSeek => self.starts_deepseek(),
                Provider::Antigravity => {
                    self.executable(provider).is_some() || self.desktop(provider)
                }
                Provider::Pi | Provider::OpenCode => self.command(provider).is_some(),
                Provider::Codex => self.can_start_codex(),
                _ => self.executable(provider).is_some(),
            };
            if !offered {
                continue;
            }
            let name = provider.as_str();
            // Claude Code's settings, read once for every folder.
            let trust = (provider == Provider::Claude)
                .then(|| &*claude.get_or_insert_with(|| self.claude_trust()));
            let recent = rows
                .iter()
                .filter(|session| session["source"] == name)
                .filter_map(|session| self.project_folder(session["cwd"].as_str()?))
                .filter(|folder| {
                    folder.is_dir()
                        && trust.is_none_or(|settings| super::trust::trusts(settings, folder))
                });
            let mut folders = if provider == Provider::Codex {
                self.codex_projects.offer_folders(self, recent)
            } else {
                self.recent_folders(recent)
            };
            // Harness also offers the workspaces of its own sidebar, however
            // long since a session ran in them.
            if provider == Provider::DeepSeek {
                for folder in self.deepseek_workspaces() {
                    let written = self.written(&folder);
                    if folder.is_dir() && !folders.contains(&written) {
                        folders.push(written);
                    }
                }
            }
            // Each client also offers a task with no project, in a folder of
            // its own under the task folder. Claude Code starts only in a
            // folder it trusts, so that start trusts the task folder first.
            offers.push(StartOffer {
                provider,
                app: if self.desktop(provider) {
                    "desktop"
                } else {
                    "cli"
                }
                .into(),
                folders,
                without_folder: true,
            });
        }
        offers
    }
    pub(super) fn recent_folders(&self, recent: impl Iterator<Item = PathBuf>) -> Vec<String> {
        let mut folders = Vec::new();
        for folder in recent {
            let written = self.written(&folder);
            if !folders.contains(&written) {
                folders.push(written);
            }
            if folders.len() == 10 {
                break;
            }
        }
        folders
    }
    /// The folder `cwd` names as an offer would write it: a worktree's
    /// repository, under `~` when inside home. None for Codex's own worktrees.
    pub fn offered_folder(&self, cwd: &str) -> Option<String> {
        self.project_folder(cwd).map(|folder| self.written(&folder))
    }
    pub fn resolve_offered_folder(&self, folder: &str) -> Option<PathBuf> {
        self.project_folder(folder)
    }
    /// An explicit MausBot workspace has to survive the start path unchanged.
    /// The normal start still checks the provider's trust for this folder.
    pub fn exact_start_folder(&self, folder: &Path) -> Option<String> {
        let name = folder.to_str()?;
        let project = self.project_folder(name)?;
        let real = folder.canonicalize().ok()?;
        let codex_worktrees = self.config.home.join(".codex/worktrees").canonicalize();
        (project == folder
            && real.is_dir()
            && !codex_worktrees.is_ok_and(|root| real.starts_with(root))
            && self.project_folder(real.to_str()?).as_ref() == Some(&real))
        .then(|| name.to_owned())
    }
    pub fn update_offers_ref(&self) -> &[StartOffer] {
        &self.offers
    }
    pub(super) fn project_folder(&self, path: &str) -> Option<PathBuf> {
        let expanded = if path == "~" {
            self.config.home.clone()
        } else if let Some(tail) = path.strip_prefix("~/") {
            self.config.home.join(tail)
        } else {
            PathBuf::from(path)
        };
        if !expanded.is_absolute() {
            return None;
        }
        if expanded.starts_with(self.config.home.join(".codex/worktrees")) {
            return None;
        }
        let project = expanded
            .ancestors()
            .find(|path| {
                path.file_name().is_some_and(|name| name == "worktrees")
                    && path
                        .parent()
                        .and_then(Path::file_name)
                        .is_some_and(|name| name == ".claude")
            })
            .and_then(Path::parent)
            .and_then(Path::parent)
            .map(Path::to_path_buf);
        Some(project.unwrap_or(expanded))
    }
    pub(super) fn written(&self, path: &Path) -> String {
        if path == self.config.home {
            "~".into()
        } else if let Ok(tail) = path.strip_prefix(&self.config.home) {
            format!(
                "~/{}",
                tail.iter()
                    .map(|part| part.to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("/")
            )
        } else {
            path.to_string_lossy().into()
        }
    }
}
