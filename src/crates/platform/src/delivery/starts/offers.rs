//! The folders each client offers to start in: the latest ten of its own
//! sessions' projects, Codex Desktop projects on Windows, Harness workspaces,
//! the folders the person keeps for starts, and a task with no project.
use super::*;

/// The clients Agent HUD starts sessions in (`Abilities::starts`), in the
/// order they are offered.
pub(in crate::delivery) fn started() -> impl Iterator<Item = Provider> {
    Provider::ALL
        .into_iter()
        .filter(|provider| provider.abilities().starts != crate::delivery::Starts::Nobody)
}

/// Why a folder the person keeps for starts is not offered to a client.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeptRefusal {
    /// The folder is gone.
    Missing,
    /// Claude Code has not trusted it: it starts only in a folder it trusts.
    Untrusted,
}

impl SessionStarts {
    /// Why `folder`, one the person keeps for starts (`kept`), is not
    /// offered to `provider`; None when it is not one of them, or nothing
    /// here keeps it out.
    pub fn kept_refusal(
        &self,
        provider: Provider,
        kept: &[String],
        folder: &str,
    ) -> Option<KeptRefusal> {
        let parts = |folder: &str| {
            self.project_folder(folder)
                .map(|folder| folder.components().collect::<PathBuf>())
        };
        let folder = parts(folder)?;
        if !kept
            .iter()
            .any(|kept| parts(kept).as_ref() == Some(&folder))
        {
            return None;
        }
        if !folder.is_dir() {
            Some(KeptRefusal::Missing)
        } else if !self.accepts(provider, &folder) {
            Some(KeptRefusal::Untrusted)
        } else {
            None
        }
    }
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
        self.offers_kept(sessions, by, &[])
    }
    /// `offers_by`, with the folders the person keeps for starts (`kept`, as
    /// Settings holds them) offered too, however long since a session ran in
    /// one: each that exists, after the client's own, where the client would
    /// start in it (Claude Code's workspace trust). Only the person adds to them; agents only choose among them.
    pub fn offers_kept(&self, sessions: &[Value], by: By, kept: &[String]) -> Vec<StartOffer> {
        self.offers_from_rows(&Self::recent_rows(sessions), by, kept)
    }

    fn recent_rows(sessions: &[Value]) -> Vec<&Value> {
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
        rows
    }

    fn offers_from_rows(&self, rows: &[&Value], by: By, kept: &[String]) -> Vec<StartOffer> {
        let asked = Asked { by, agent: None };
        let mut offers = Vec::new();
        let mut claude = None;
        for provider in started() {
            if check_open(self.access, provider, Use::Starts, asked).is_err() {
                continue;
            }
            if !self.can_start(provider) {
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
            // Each as the folder's own parts, so `D:/work` and `D:\work`, or a
            // trailing `/`, are one folder.
            let kept = kept
                .iter()
                .filter_map(|folder| self.project_folder(folder))
                .map(|folder| folder.components().collect::<PathBuf>());
            for folder in kept {
                let written = self.written(&folder);
                if folder.is_dir()
                    && !folders.contains(&written)
                    && trust.is_none_or(|settings| super::trust::trusts(settings, &folder))
                {
                    folders.push(written);
                }
            }
            if provider == Provider::Gemini {
                folders.clear();
            }
            // Each client also offers a task with no project, in a folder of
            // its own under the task folder. Claude Code starts only in a
            // folder it trusts, so that start trusts the task folder first.
            let (app, apps) = self.start_routes(provider);
            let levels = self.permission_levels_in(provider, app == StartApp::Desktop);
            let default = Self::default_for(provider, &levels);
            let permissions = levels
                .into_iter()
                .map(|level| OfferedLevel {
                    default: default.as_deref() == Some(level.id.as_str()),
                    never_asks: level.never_asks,
                    needs_consent: level.needs_consent,
                    id: level.id,
                    name: level.name,
                })
                .collect();
            offers.push(StartOffer {
                provider,
                app: app.as_str().into(),
                folders,
                without_folder: true,
                apps: apps
                    .into_iter()
                    .map(|app| app.as_str().to_owned())
                    .collect(),
                permissions,
            });
        }
        // TRAE CN has no static start way. It is offered only when the local
        // receiver declares a fresh, explicitly enabled capability bound to
        // exactly one project, and only the bound project is selectable.
        if let Some(offer) = self.trae_offer(by) {
            offers.push(offer);
        }
        offers
    }
    /// A remote picker may offer any folder already offered to this person,
    /// subject to the selected client's trust. Rank the union once across clients.
    pub fn remote_offers(
        &self,
        sessions: &[Value],
        same_access: Option<&[StartOffer]>,
    ) -> Vec<StartOffer> {
        let mut rows = Self::recent_rows(sessions);
        // A session's project flag belongs to its listed folder. Its current
        // working directory (the start offer) can be somewhere else.
        let mut projects = std::collections::BTreeSet::new();
        let mut latest = HashMap::new();
        for row in &rows {
            let cwd = row["cwd"].as_str();
            if row["agentProject"] == true {
                if let Some(folder) = row["folder"]
                    .as_str()
                    .or(cwd)
                    .and_then(|p| self.offered_folder(p))
                {
                    projects.insert(folder);
                }
            }
            if let Some(folder) = cwd.and_then(|p| self.offered_folder(p)) {
                latest
                    .entry(folder)
                    .or_insert(row["updatedAt"].as_str().unwrap_or_default());
            }
        }
        // Apply the same priority before each client takes ten distinct folders.
        // Reuse local offers only when the cutoff and access rules match.
        let mut offers = if let Some(local) = same_access.filter(|_| projects.is_empty()) {
            local.to_vec()
        } else {
            rows.sort_by_cached_key(|row| {
                !row["cwd"]
                    .as_str()
                    .and_then(|cwd| self.offered_folder(cwd))
                    .is_some_and(|folder| projects.contains(&folder))
            });
            self.offers_from_rows(&rows, By::Remote, &[])
        };
        // Windows also offers saved Codex roots with no recent session.
        if offers.iter().any(|offer| offer.provider == Provider::Codex) {
            projects.extend(self.codex_projects.roots(self));
        }
        let mut ordered = offers
            .iter()
            .flat_map(|offer| offer.folders.iter().cloned())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>();
        ordered.sort_by_key(|path| {
            (
                !projects.contains(path),
                std::cmp::Reverse(latest.get(path)),
            )
        });
        for offer in &mut offers {
            if offer.provider == Provider::Gemini {
                continue;
            }
            let trust = (offer.provider == Provider::Claude).then(|| self.claude_trust());
            offer.folders = ordered
                .iter()
                .filter(|folder| {
                    trust.as_ref().is_none_or(|settings| {
                        self.offered_path(folder)
                            .is_some_and(|path| super::trust::trusts(settings, &path))
                    })
                })
                .cloned()
                .collect();
        }
        offers
    }
    /// Whether `provider` can start a session here now. Each only where it
    /// is installed: Antigravity's app alone will do while its language
    /// server is open, else its command line is needed, as Pi's and
    /// OpenCode's are.
    pub(super) fn can_start(&self, provider: Provider) -> bool {
        match provider {
            Provider::Trae => self.trae_capability().is_some(),
            Provider::Gemini => crate::delivery::gemini::available(None),
            Provider::DeepSeek => self.starts_deepseek(),
            Provider::Antigravity if !self.antigravity_service() => self.agy().is_ok(),
            Provider::Antigravity => self.agy_program().is_some() || self.desktop(provider),
            Provider::Pi | Provider::OpenCode => self.command(provider).is_some(),
            _ if self.kap_drives(provider).is_some() => self.starts_over_kap(provider),
            _ if provider.over_acp() => self.starts_over_acp(provider),
            Provider::Codex => self.can_start_codex(),
            _ => self.executable(provider).is_some(),
        }
    }
    /// The clients the person uses here that cannot start a session now,
    /// each with why: one with a session in `sessions` or its desktop app
    /// installed, whose starts Agent HUD has not closed for `by`, and that
    /// `offers_by` leaves out because what starts it is missing (Claude
    /// Code's command line, say, where only the desktop app is installed).
    /// A phone or page shows them greyed out, so a missing agent says why.
    pub fn unstarted(&self, sessions: &[Value], by: By) -> Vec<Unstarted> {
        let asked = Asked { by, agent: None };
        started()
            .filter(|&provider| check_open(self.access, provider, Use::Starts, asked).is_ok())
            .filter(|&provider| {
                sessions
                    .iter()
                    .any(|session| session["source"] == provider.as_str())
                    || self.desktop(provider)
            })
            .filter(|&provider| !self.can_start(provider))
            .map(Unstarted::missing)
            .collect()
    }
    /// Why `provider` cannot start a session here now, whether or not the
    /// person uses it; None where it can.
    pub fn missing(&self, provider: Provider) -> Option<Unstarted> {
        (!self.can_start(provider)).then(|| Unstarted::missing(provider))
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
    pub fn update_offers_ref(&self) -> &[StartOffer] {
        &self.offers
    }
    /// The folder an offer names. An offer is written from the folder to
    /// start in, so it is read back as it is: a Harness workspace that is a
    /// worktree, Codex's own included, starts in that worktree.
    pub(super) fn offered_path(&self, offered: &str) -> Option<PathBuf> {
        let expanded = if offered == "~" {
            self.config.home.clone()
        } else if let Some(tail) = offered.strip_prefix("~/") {
            self.config.home.join(tail)
        } else {
            PathBuf::from(offered)
        };
        expanded.is_absolute().then_some(expanded)
    }
    /// The project a session in `path` belongs to: a Claude Code worktree's
    /// repository. None for Codex's own worktrees, which are no project.
    pub(super) fn project_folder(&self, path: &str) -> Option<PathBuf> {
        let expanded = self.offered_path(path)?;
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
    /// The offered spelling of `folder`, when `folders` names that folder.
    /// A client spells a folder its own way: the real path behind a directory
    /// junction (the common Windows mirror layout) or a symbolic link, another
    /// letter case, or a trailing separator, while the client being started
    /// only knows the folders it has worked in. None when no offer names it.
    pub fn offered_named(&self, folder: &str, folders: &[String]) -> Option<String> {
        if folder.is_empty() {
            return None;
        }
        if let Some(known) = folders.iter().find(|known| known.as_str() == folder) {
            return Some(known.clone());
        }
        // The folder itself first, since an offer may be a worktree (a
        // Harness workspace); then the project it belongs to.
        [self.offered_path(folder), self.project_folder(folder)]
            .into_iter()
            .flatten()
            .map(|wanted| Self::folder_key(&wanted))
            .find_map(|wanted| {
                folders.iter().find(|known| {
                    self.offered_path(known)
                        .is_some_and(|known| Self::folder_key(&known) == wanted)
                })
            })
            .cloned()
    }
    /// How this host tells two spellings of one folder apart: its path with
    /// every link followed (a directory junction, a symbolic link), as the
    /// file system itself compares folder names.
    fn folder_key(path: &Path) -> String {
        let followed = path.canonicalize();
        let path = followed.as_deref().unwrap_or(path);
        crate::os::comparable_folder(&path.to_string_lossy())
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
