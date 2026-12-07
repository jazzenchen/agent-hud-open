//! Project lookup and start offers for Windows Codex Desktop.
use super::*;
use std::sync::Arc;

#[cfg(test)]
type CatalogResult = Result<Vec<codex::Project>>;

const OFFER_CACHE_TTL: Duration = Duration::from_secs(300);
const RETRY_DELAY: Duration = Duration::from_secs(60);

#[derive(Default)]
struct CatalogCache {
    last_ok: Option<(std::time::Instant, Vec<codex::Project>)>,
    last_attempt: Option<(std::time::Instant, bool)>,
    refreshing: bool,
}

#[derive(Default)]
pub(super) struct ProjectCatalog {
    cache: Arc<Mutex<CatalogCache>>,
    #[cfg(test)]
    fixture: Option<CatalogResult>,
}

impl ProjectCatalog {
    #[cfg(test)]
    pub(super) fn set_fixture(&mut self, result: CatalogResult) {
        self.fixture = Some(result);
    }

    #[cfg(test)]
    pub(super) fn fixture(&self) -> Option<&CatalogResult> {
        self.fixture.as_ref()
    }

    #[cfg(test)]
    pub(super) fn has_fixture(&self) -> bool {
        self.fixture.is_some()
    }

    pub(super) fn record_ok(&self, projects: Vec<codex::Project>) {
        let mut cache = self
            .cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let now = std::time::Instant::now();
        cache.last_ok = Some((now, projects));
        cache.last_attempt = Some((now, true));
        cache.refreshing = false;
    }

    /// Offers never block `list_sessions` on a cold `codex app-server`
    /// startup; instead they return the last known catalog at once and refresh
    /// asynchronously in the background when the cache expires.
    fn cached_or_refresh(&self, config: &StartConfig) -> Vec<codex::Project> {
        #[cfg(test)]
        if let Some(result) = &self.fixture {
            return result.clone().unwrap_or_default();
        }
        let mut cache = self
            .cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let cached = cache
            .last_ok
            .as_ref()
            .map(|(_, projects)| projects.clone())
            .unwrap_or_default();
        let now = std::time::Instant::now();
        let fresh = cache
            .last_ok
            .as_ref()
            .is_some_and(|(at, _)| now.saturating_duration_since(*at) < OFFER_CACHE_TTL);
        let cooling = cache
            .last_attempt
            .as_ref()
            .is_some_and(|(at, _)| now.saturating_duration_since(*at) < RETRY_DELAY);
        if fresh
            || cooling
            || cache.refreshing
            || !config.codex().is_some_and(|path| path.is_file())
        {
            return cached;
        }
        let shared = Arc::clone(&self.cache);
        let config = config.clone();
        cache.refreshing = true;
        drop(cache);
        if std::thread::Builder::new()
            .name("codex-projects-refresh".into())
            .spawn(move || {
                struct Reset<'a>(&'a Mutex<CatalogCache>, bool);
                impl Drop for Reset<'_> {
                    fn drop(&mut self) {
                        if !self.1 {
                            let mut cache = self
                                .0
                                .lock()
                                .unwrap_or_else(std::sync::PoisonError::into_inner);
                            cache.refreshing = false;
                            cache.last_attempt = Some((std::time::Instant::now(), false));
                        }
                    }
                }
                let mut reset = Reset(&shared, false);
                let outcome = codex::projects(&config);
                let mut cache = shared
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let now = std::time::Instant::now();
                cache.refreshing = false;
                match outcome {
                    Ok(projects) => {
                        cache.last_ok = Some((now, projects));
                        cache.last_attempt = Some((now, true));
                    }
                    Err(_) => {
                        cache.last_attempt = Some((now, false));
                    }
                }
                reset.1 = true;
            })
            .is_err()
        {
            let mut cache = self
                .cache
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            cache.refreshing = false;
            cache.last_attempt = Some((std::time::Instant::now(), false));
        }
        cached
    }

    /// The client's recent folders, then each Codex Desktop project's root
    /// that is not one of them. A recent folder no project covers is offered
    /// too: Codex starts there with no project (#237). Only a folder two
    /// projects cover at the same depth is left out, since a start there
    /// would have to pick one of them.
    pub(super) fn offer_folders(
        &self,
        starts: &SessionStarts,
        recent: impl Iterator<Item = PathBuf>,
    ) -> Vec<String> {
        let projects = self.cached_or_refresh(&starts.config);
        let startable = |folder: &Path| codex::project_for_folder(&projects, folder).is_ok();
        let mut folders = starts.recent_folders(recent.filter(|folder| startable(folder)));
        for root in projects.iter().flat_map(codex::Project::roots) {
            let written = starts.written(root);
            if root.is_dir() && !folders.contains(&written) && startable(root) {
                folders.push(written);
            }
        }
        folders
    }
}

impl SessionStarts {
    pub(super) fn can_start_codex(&self) -> bool {
        self.desktop(Provider::Codex)
            && self
                .executable(Provider::Codex)
                .is_some_and(|path| path.is_file())
    }

    pub(super) fn codex_start_project(
        &self,
        folder: &Path,
        request: &StartRequest,
    ) -> Result<Option<String>> {
        if request.model.is_some() {
            return Err(Failure::Unsupported(
                "Codex Desktop runs the first queued message in its own model".into(),
            ));
        }
        if !self.can_start_codex() {
            return Err(Failure::Unavailable(
                "Starting Codex on Windows requires Codex Desktop and its executable".into(),
            ));
        }
        if request.folder.is_empty() {
            return Ok(None);
        }
        #[cfg(test)]
        if let Some(result) = self.codex_projects.fixture() {
            let projects = result.clone()?;
            return Ok(codex::project_for_folder(&projects, folder)?.map(str::to_owned));
        }
        let _ = folder;
        // Avoid spawning a separate app-server cold start before `start_codex`:
        // `resolve_codex_project_on` queries `project/list` on the same open
        // `StdioServer` right before `thread/start`.
        Ok(None)
    }

    pub(super) fn resolve_codex_project_on(
        &self,
        server: &mut super::super::process::StdioServer,
        folder: &Path,
        request: &StartRequest,
        prefetched: Option<&str>,
    ) -> Result<Option<String>> {
        if request.folder.is_empty() {
            return Ok(None);
        }
        #[cfg(test)]
        if self.codex_projects.has_fixture() {
            return Ok(prefetched.map(str::to_owned));
        }
        let _ = prefetched;
        // Reads `project/list` fresh before `thread/start` so an old offer
        // cannot assign a stale or wrong project.
        let projects = codex::read_projects_on(server).map_err(|error| {
            Failure::Unavailable(format!("Could not list Codex Desktop projects: {error}"))
        })?;
        self.codex_projects.record_ok(projects.clone());
        Ok(codex::project_for_folder(&projects, folder)?.map(str::to_owned))
    }
}
