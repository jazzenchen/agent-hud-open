//! Project lookup and start offers for Windows Codex Desktop.
use super::*;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

type CatalogResult = Result<Vec<codex::Project>>;
type Cached = Option<(std::time::Instant, CatalogResult)>;

/// How long offers reuse a catalog before it is read again behind them.
const OFFER_AGE: Duration = Duration::from_secs(30);

#[derive(Default)]
pub(super) struct ProjectCatalog {
    cache: Arc<Mutex<Cached>>,
    /// A read for offers is under way, so another is not started.
    refreshing: Arc<AtomicBool>,
    #[cfg(test)]
    fixture: Option<CatalogResult>,
}

impl ProjectCatalog {
    #[cfg(test)]
    pub(super) fn set_fixture(&mut self, result: CatalogResult) {
        self.fixture = Some(result);
    }

    /// Offers' answer and whether a read behind them is still under way, for
    /// tests that run the real read.
    #[cfg(test)]
    pub(super) fn offered(&self, config: &StartConfig) -> (CatalogResult, bool) {
        let result = self.cached(config);
        (result, self.refreshing.load(Ordering::Acquire))
    }

    /// The catalog Codex Desktop gives now, kept for offers. A start reads it
    /// here before creating a thread, so an old offer cannot assign the wrong
    /// project. A cold `codex app-server` on Windows can take well over five
    /// seconds to answer (#242), so the read waits as long as the start's
    /// own requests do.
    fn read(&self, config: &StartConfig) -> CatalogResult {
        #[cfg(test)]
        if let Some(result) = &self.fixture {
            return result.clone();
        }
        read_into(&self.cache, config)
    }

    /// The last catalog read, at once. One older than `OFFER_AGE`, or none,
    /// is read again on a thread of its own, so listing sessions never waits
    /// for Codex Desktop (#242); offers take it once it is in.
    fn cached(&self, config: &StartConfig) -> CatalogResult {
        #[cfg(test)]
        if let Some(result) = &self.fixture {
            return result.clone();
        }
        let cached = self
            .cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        let due = cached
            .as_ref()
            .is_none_or(|(read, _)| read.elapsed() >= OFFER_AGE);
        if due && !self.refreshing.swap(true, Ordering::AcqRel) {
            let (cache, refreshing, config) =
                (self.cache.clone(), self.refreshing.clone(), config.clone());
            std::thread::spawn(move || {
                let _ = read_into(&cache, &config);
                refreshing.store(false, Ordering::Release);
            });
        }
        cached.map_or_else(|| Ok(Vec::new()), |(_, result)| result)
    }

    pub(super) fn roots(&self, starts: &SessionStarts) -> Vec<PathBuf> {
        self.cached(&starts.config)
            .unwrap_or_default()
            .iter()
            .flat_map(codex::Project::roots)
            .map(Path::to_path_buf)
            .collect()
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
        let projects = self.cached(&starts.config).unwrap_or_default();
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
    ) -> Result<Option<codex::Project>> {
        // start_linked already validates model and effort against the
        // selected route. Only the desktop queue lacks these options.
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
        let projects = self.codex_projects.read(&self.config)?;
        Ok(codex::project_for_folder(&projects, folder)?.cloned())
    }
}

/// Reads the catalog and keeps it, without holding the cache while Codex
/// answers.
fn read_into(cache: &Mutex<Cached>, config: &StartConfig) -> CatalogResult {
    let result = read_catalog(config).map_err(|error| {
        Failure::Unavailable(format!("Could not list Codex Desktop projects: {error}"))
    });
    *cache
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) =
        Some((std::time::Instant::now(), result.clone()));
    result
}

fn read_catalog(config: &StartConfig) -> CatalogResult {
    let route = config
        .codex_queue()
        .ok_or_else(|| Failure::Unavailable("Codex executable".into()))?;
    let mut server = process::StdioServer::open(
        &route.program()?,
        &config.codex_data,
        &route.environment,
        Duration::from_secs(20),
    )?;
    let result = codex::projects(&mut server);
    server.end();
    result
}
