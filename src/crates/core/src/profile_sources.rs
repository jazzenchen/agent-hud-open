//! Reconfigure transcript discovery when either this process or another HUD
//! changes the opt-in or the additional homes. Ordinary snapshots reuse roots.
use super::{AgentHudCore, SourceRoot};
use serde_json::Value;

type Resolve = dyn Fn(&Value) -> Vec<SourceRoot> + Send + Sync;
pub(super) struct ProfileSources {
    resolve: Box<Resolve>,
    active: Option<(bool, Value, Value)>,
    watch: Option<Vec<SourceRoot>>,
}

impl AgentHudCore {
    pub fn profile_homes(&mut self, key: &str) -> Result<Value, String> {
        self.reload_preferences()?;
        Ok(self.settings[key].clone())
    }

    pub fn configure_profile_sources(
        &mut self,
        resolve: impl Fn(&Value) -> Vec<SourceRoot> + Send + Sync + 'static,
    ) -> Result<(), String> {
        self.profile_sources = Some(ProfileSources {
            resolve: Box::new(resolve),
            active: None,
            watch: None,
        });
        self.sync_profile_sources()
    }

    pub(super) fn sync_profile_sources(&mut self) -> Result<(), String> {
        let Some(sources) = &self.profile_sources else {
            return Ok(());
        };
        let enabled = self.settings["includeExtraAccountTranscripts"] == true;
        let claude = &self.settings["claudeHomes"];
        let codex = &self.settings["codexHomes"];
        if sources
            .active
            .as_ref()
            .is_some_and(|(on, c, x)| *on == enabled && (!enabled || (c == claude && x == codex)))
        {
            return Ok(());
        }
        let next = (enabled, claude.clone(), codex.clone());
        let roots = (sources.resolve)(&self.settings);
        self.set_source_roots(roots.clone())?;
        let sources = self.profile_sources.as_mut().expect("configured above");
        sources.active = Some(next);
        sources.watch = Some(roots);
        Ok(())
    }

    pub fn take_profile_watch_roots(&mut self) -> Option<Vec<SourceRoot>> {
        self.profile_sources.as_mut()?.watch.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };

    #[test]
    fn another_window_changing_the_opt_in_updates_roots_before_the_next_request() {
        let dir = tempfile::tempdir().unwrap();
        let mut collector = AgentHudCore::new(Vec::new(), dir.path().into());
        let resolutions = Arc::new(AtomicUsize::new(0));
        let count = resolutions.clone();
        let projects = dir.path().join("profile/projects");
        let path = projects.clone();
        collector
            .configure_profile_sources(move |settings| {
                count.fetch_add(1, Ordering::Relaxed);
                if settings["includeExtraAccountTranscripts"] == true {
                    vec![SourceRoot {
                        provider: "claude",
                        path: path.clone(),
                    }]
                } else {
                    Vec::new()
                }
            })
            .unwrap();

        assert!(collector.take_profile_watch_roots().unwrap().is_empty());
        let mut editor = AgentHudCore::new(Vec::new(), dir.path().into());
        for enabled in [true, false] {
            editor
                .request(
                    "set_setting",
                    json!({"key":"includeExtraAccountTranscripts","value":enabled}),
                )
                .unwrap();
            collector.request("request_snapshot", json!({})).unwrap();
            let roots = collector.take_profile_watch_roots().unwrap();
            assert_eq!(
                roots.first().map(|source| &source.path),
                enabled.then_some(&projects)
            );
            collector.request("request_snapshot", json!({})).unwrap();
            assert!(collector.take_profile_watch_roots().is_none());
        }
        assert_eq!(resolutions.load(Ordering::Relaxed), 3);
    }
}
