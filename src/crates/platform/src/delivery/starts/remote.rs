//! The remote person's picker. Resolve each distinct input once, then rank
//! the physical directories once for all clients. No agent uses this list.
use super::*;
use std::{cmp::Reverse, collections::HashSet, path::Component};

#[derive(Default)]
struct Rank<'a> {
    project: bool,
    latest: &'a str,
}

impl<'a> Rank<'a> {
    fn include(&mut self, project: bool, updated: &'a str) {
        self.project |= project;
        self.latest = self.latest.max(updated);
    }
}

impl SessionStarts {
    pub fn remote_offers(
        &self,
        sessions: &[Value],
        same_access: Option<&[StartOffer]>,
    ) -> Vec<StartOffer> {
        self.remote_offers_with_projects(sessions, same_access, &[])
    }

    /// For By::Remote only. The host supplies tracked sessions and additional
    /// directories it has authorized on this computer (absolute, ~ or ~/…).
    /// Reuse current local offers only when their start access is identical.
    /// Pass the result only to starts for this person, never to an agent.
    pub fn remote_offers_with_projects(
        &self,
        sessions: &[Value],
        same_access: Option<&[StartOffer]>,
        projects: &[String],
    ) -> Vec<StartOffer> {
        self.remote_offers_for_sources(sessions, same_access, projects, |_| true)
    }

    /// When the person follows only some sources, filter the cached local
    /// offers, session rows and native catalogs before sharing any directory.
    /// The host must already have scoped projects, which carry no source.
    pub fn remote_offers_for_sources(
        &self,
        sessions: &[Value],
        same_access: Option<&[StartOffer]>,
        projects: &[String],
        follows: impl Fn(&str) -> bool,
    ) -> Vec<StartOffer> {
        let mut offers = match same_access {
            Some(local) => {
                let asked = Asked {
                    by: By::Remote,
                    agent: None,
                };
                local
                    .iter()
                    // A cached TRAE CN receiver offer is local to its bound IDE.
                    .filter(|o| o.provider != Provider::Trae)
                    .filter(|o| check_open(self.access, o.provider, Use::Starts, asked).is_ok())
                    .cloned()
                    .collect()
            }
            None => self.client_offers(By::Remote),
        };
        offers.retain(|o| follows(o.provider.as_str()));
        if !offers.iter().any(|o| self.with_folder(o.provider)) {
            for offer in &mut offers {
                offer.folders.clear();
            }
            return offers;
        }
        let mut paths = HashMap::<PathBuf, Rank>::new();
        for row in sessions {
            if !follows(row["source"].as_str().unwrap_or_default()) {
                continue;
            }
            // A tracked source need not have a launch route on this computer.
            let updated = row["updatedAt"].as_str().unwrap_or_default();
            let listed = row["folder"].as_str().filter(|s| !s.is_empty());
            let cwd = row["cwd"].as_str();
            for name in [listed, cwd].into_iter().flatten() {
                if let Some(path) = self.offered_path(name) {
                    let project = row["agentProject"] == true && Some(name) == listed.or(cwd);
                    paths.entry(path).or_default().include(project, updated);
                }
            }
        }
        // A local offer can project a Claude worktree onto the repository.
        // Never import such an inferred directory as an authorization.
        let inferred = paths
            .keys()
            .filter_map(|path| Self::worktree_repository(path))
            .map(Path::to_path_buf)
            .collect::<HashSet<_>>();
        for offer in &mut offers {
            if !self.with_folder(offer.provider) {
                offer.folders.clear();
                continue;
            }
            for kept in offer.folders.drain(..) {
                if let Some(path) = self.offered_path(&kept).filter(|p| !inferred.contains(p)) {
                    paths.entry(path).or_default();
                }
            }
        }
        for path in projects.iter().filter_map(|p| self.offered_path(p)) {
            paths.entry(path).or_default();
        }
        for root in self.native_roots(&follows) {
            paths.entry(root).or_default().project = true;
        }

        let home = self.config.home.canonicalize().ok();
        let mut unique = HashMap::<PathBuf, Rank>::new();
        for (path, rank) in paths {
            if let Some(folder) = self.real_directory(&path, home.as_deref()) {
                unique
                    .entry(folder)
                    .or_default()
                    .include(rank.project, rank.latest);
            }
        }
        let mut ordered = unique
            .into_iter()
            .map(|(folder, rank)| {
                (
                    !rank.project,
                    Reverse(rank.latest),
                    self.written(&folder),
                    folder,
                )
            })
            .collect::<Vec<_>>();
        ordered.sort_unstable();
        for offer in &mut offers {
            if !self.with_folder(offer.provider) {
                continue;
            }
            let trust = (offer.provider == Provider::Claude).then(|| self.claude_trust());
            offer.folders = ordered
                .iter()
                .filter(|(_, _, _, path)| trust.as_ref().is_none_or(|t| trust::trusts(t, path)))
                .map(|(_, _, name, _)| name.clone())
                .collect();
        }
        offers
    }

    /// The remote offer's spelling of this exact existing directory. Never
    /// translate a worktree to its repository or a missing path to its parent.
    pub fn offered_folder(&self, cwd: &str) -> Option<String> {
        let home = self.config.home.canonicalize().ok();
        self.real_directory(&self.offered_path(cwd)?, home.as_deref())
            .map(|path| self.written(&path))
    }

    fn real_directory(&self, path: &Path, home: Option<&Path>) -> Option<PathBuf> {
        if !path.is_absolute() || !path.is_dir() {
            return None;
        }
        let real = path.canonicalize().ok()?;
        let text = real.to_str()?;
        // Keep the configured spelling of home (e.g. /var vs /private/var),
        // but only when the directory still resolves inside that home.
        if let Some(tail) = home.and_then(|home| real.strip_prefix(home).ok()) {
            return Some(self.config.home.join(tail));
        }
        // canonicalize returns Windows drive paths in verbatim form. Client
        // settings and the configured home use ordinary drive paths.
        if matches!(real.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), std::path::Prefix::VerbatimDisk(_)))
        {
            return Some(PathBuf::from(text.strip_prefix(r"\\?\")?));
        }
        Some(real)
    }
}
