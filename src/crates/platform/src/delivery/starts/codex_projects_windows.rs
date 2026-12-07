//! Project lookup and start offers for Windows Codex Desktop.
use super::*;

type CatalogResult = Result<Vec<codex::Project>>;

const START_CACHE_TTL: Duration = Duration::from_secs(30);
const OFFER_CACHE_TTL: Duration = Duration::from_secs(300);
const OFFER_RETRY_DELAY: Duration = Duration::from_secs(60);

#[derive(Default)]
struct CatalogState {
    last_read: Option<(std::time::Instant, CatalogResult)>,
    projects: Vec<codex::Project>,
    refreshing: bool,
}

#[derive(Default)]
pub(super) struct ProjectCatalog {
    cache: Arc<Mutex<CatalogState>>,
    #[cfg(test)]
    fixture: Option<CatalogResult>,
}

fn read_projects(config: &StartConfig) -> CatalogResult {
    codex::projects(config).map_err(|error| {
        Failure::Unavailable(format!("Could not list Codex Desktop projects: {error}"))
    })
}

impl ProjectCatalog {
    #[cfg(test)]
    pub(super) fn set_fixture(&mut self, result: CatalogResult) {
        self.fixture = Some(result);
    }

    /// Offers return the cached catalog immediately and refresh in a background
    /// thread so cold `codex app-server` startup never stalls `list_sessions`.
    fn cached_or_refresh(&self, config: &StartConfig) -> Vec<codex::Project> {
        #[cfg(test)]
        if let Some(result) = &self.fixture {
            return result.clone().unwrap_or_default();
        }
        let mut state = self
            .cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let stale = match &state.last_read {
            None => true,
            Some((at, Ok(_))) => at.elapsed() >= OFFER_CACHE_TTL,
            Some((at, Err(_))) => at.elapsed() >= OFFER_RETRY_DELAY,
        };
        if stale && !state.refreshing {
            state.refreshing = true;
            let cache = Arc::clone(&self.cache);
            let config = config.clone();
            std::thread::spawn(move || {
                let result = read_projects(&config);
                let mut state = cache
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                if let Ok(ref list) = result {
                    state.projects = list.clone();
                }
                state.last_read = Some((std::time::Instant::now(), result));
                state.refreshing = false;
            });
        }
        state.projects.clone()
    }

    /// Offers can reuse a recent catalog; a start reads it again before
    /// creating a thread so an old offer cannot assign the wrong project.
    fn read(&self, config: &StartConfig, fresh: bool) -> CatalogResult {
        #[cfg(test)]
        if let Some(result) = &self.fixture {
            return result.clone();
        }
        let mut state = self
            .cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((read, result)) = state.last_read.as_ref() {
            if !fresh && read.elapsed() < START_CACHE_TTL {
                return result.clone();
            }
        }
        let result = read_projects(config);
        if let Ok(ref list) = result {
            state.projects = list.clone();
        }
        state.last_read = Some((std::time::Instant::now(), result.clone()));
        result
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
        // The project that covers the folder, so the thread shows under it in
        // Codex Desktop; where none does, `thread/start` with only `cwd`, as
        // Codex Desktop itself starts a thread outside its projects (#237).
        let projects = self.codex_projects.read(&self.config, true)?;
        Ok(codex::project_for_folder(&projects, folder)?.map(str::to_owned))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cached_or_refresh_returns_immediately_and_retains_last_good_catalog() {
        let catalog = ProjectCatalog::default();
        let known = codex::Project::new("known".into(), vec![PathBuf::from("C:\\work\\known")]);
        {
            let mut state = catalog.cache.lock().unwrap();
            state.projects = vec![known];
            state.last_read = Some((
                std::time::Instant::now() - OFFER_CACHE_TTL - Duration::from_secs(1),
                Err(Failure::Unavailable("transient".into())),
            ));
        }
        let mut config = StartConfig::find(&std::env::temp_dir());
        config.codex_executable = Some(PathBuf::new());
        let started = std::time::Instant::now();
        let projects = catalog.cached_or_refresh(&config);
        assert!(started.elapsed() < Duration::from_secs(1));
        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0].roots().count(), 1);
    }
}
