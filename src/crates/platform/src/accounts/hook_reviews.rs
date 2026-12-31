//! Codex reports hook trust separately from login and quota. Keep successful
//! replies for this run only and reuse them when the launch check arrives.
use super::AccountService;
use std::{
    collections::{BTreeMap, HashSet},
    path::{Path, PathBuf},
    sync::PoisonError,
};

#[derive(Default)]
pub(super) struct Reports {
    homes: BTreeMap<PathBuf, Vec<String>>,
    // A pending pass skips homes already answered by an ordinary read.
    requested: Option<HashSet<PathBuf>>,
}

impl Reports {
    pub(super) fn record(&mut self, home: &Path, events: &[String]) {
        self.homes.insert(home.to_owned(), events.to_vec());
        if let Some(answered) = &mut self.requested {
            answered.insert(home.to_owned());
        }
    }

    pub(super) fn reset_homes(&mut self) {
        self.homes.clear();
        if let Some(answered) = &mut self.requested {
            answered.clear();
        }
    }

    pub(super) fn events(&self) -> Option<Vec<String>> {
        if self.homes.is_empty() {
            return None;
        }
        let mut events = Vec::new();
        for event in self.homes.values().flatten() {
            if !events.contains(event) {
                events.push(event.clone());
            }
        }
        Some(events)
    }

    pub(super) fn take_request(&mut self) -> Option<HashSet<PathBuf>> {
        self.requested.take()
    }
}

impl AccountService {
    pub fn check_hook_review(&self, recheck: bool) {
        let _state = self
            .shared
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let mut reports = self
            .context
            .hook_reviews
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if recheck {
            reports.requested = Some(HashSet::new());
        } else if reports.requested.is_none() {
            reports.requested = Some(reports.homes.keys().cloned().collect());
        }
        self.shared.wake.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_report_cancels_the_extra_read_and_a_trusted_hook_clears_the_prompt() {
        let home = Path::new("default");
        let mut reports = Reports {
            requested: Some(HashSet::new()),
            ..Default::default()
        };
        assert_eq!(reports.events(), None);
        reports.record(home, &["stop".into()]);
        assert_eq!(
            reports.take_request().unwrap(),
            HashSet::from([home.to_owned()])
        );
        reports.record(Path::new("work"), &[]);
        assert_eq!(reports.events().unwrap(), ["stop"]);
        reports.record(home, &[]);
        assert_eq!(reports.events(), Some(vec![]));
    }
}
