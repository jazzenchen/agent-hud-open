//! Extra transcript roots the user enabled before. Their ledger entries survive
//! removal, but stay out of the selection until the root is enabled again.
use super::*;
use rusqlite::OptionalExtension;
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct History {
    known: BTreeSet<PathBuf>,
    inactive: Vec<PathBuf>,
    active: Vec<PathBuf>,
}

fn variants(path: &Path) -> impl Iterator<Item = PathBuf> {
    std::iter::once(path.to_owned()).chain(fs::canonicalize(path).ok())
}

/// Keep every root any instance enabled, so a second HUD never overwrites the
/// first one's remembered exclusions.
fn known_roots(db: &Connection) -> Result<BTreeSet<PathBuf>, String> {
    let json: Option<String> = db
        .query_row(
            "SELECT value FROM ingestion_meta WHERE key='profile_source_roots'",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    match json {
        Some(value) => serde_json::from_str(&value).map_err(|e| e.to_string()),
        None => Ok(BTreeSet::new()),
    }
}

impl History {
    pub(super) fn load(database: Option<&Connection>, roots: &[SourceRoot]) -> Self {
        let known = database
            .and_then(|db| known_roots(db).ok())
            .unwrap_or_default();
        Self::new(known, roots)
    }

    fn new(known: BTreeSet<PathBuf>, roots: &[SourceRoot]) -> Self {
        if known.is_empty() {
            return Self::default();
        }
        let active: BTreeSet<_> = roots.iter().flat_map(|root| variants(&root.path)).collect();
        let inactive = known.difference(&active).cloned().collect();
        Self {
            known,
            inactive,
            active: active.into_iter().collect(),
        }
    }

    pub(super) fn excludes(&self, path: &Path) -> bool {
        self.inactive.iter().any(|removed| {
            path.starts_with(removed) && !self.active.iter().any(|root| path.starts_with(root))
        })
    }
}

impl AgentHudCore {
    pub fn set_source_roots(&mut self, roots: Vec<SourceRoot>) -> Result<(), String> {
        if roots
            .iter()
            .map(|r| (&r.path, r.provider))
            .eq(self.provider_roots.iter().map(|(p, s)| (p, *s)))
        {
            return Ok(());
        }
        let previous: BTreeSet<_> = self.provider_roots.iter().map(|(p, _)| p).collect();
        let next: BTreeSet<_> = roots.iter().map(|r| &r.path).collect();
        let mut known = self.profile_root_history.known.clone();
        for path in previous.symmetric_difference(&next) {
            known.extend(variants(path));
        }
        if known != self.profile_root_history.known {
            if let Some(db) = &mut self.database {
                let tx = db
                    .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
                    .map_err(|e| e.to_string())?;
                known.extend(known_roots(&tx)?);
                let value = serde_json::to_string(&known).map_err(|e| e.to_string())?;
                tx.execute(
                    "INSERT OR REPLACE INTO ingestion_meta(key,value) VALUES('profile_source_roots',?1)",
                    [value],
                ).map_err(|e|e.to_string())?;
                tx.commit().map_err(|e| e.to_string())?;
            }
        }
        self.profile_root_history = History::new(known, &roots);
        self.provider_roots = roots
            .into_iter()
            .map(|source| (source.path, source.provider))
            .collect();
        self.reads.listing.note_changes(None);
        self.reads
            .pending
            .retain(|path| !self.profile_root_history.excludes(path));
        self.reads
            .listing
            .files
            .retain(|path, _| !self.profile_root_history.excludes(path));
        self.reads
            .forced
            .retain(|path| !self.profile_root_history.excludes(path));
        self.window_shares = None;
        self.usage_projection = None;
        self.meters.view = None;
        self.sessions_checked = None;
        self.sessions_fingerprint = None;
        self.listed_rows = None;
        self.render.last = None;
        self.statistics.revision = self.statistics.revision.wrapping_add(1);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removing_an_extra_root_preserves_transcripts_already_in_a_default_root() {
        let dir = tempfile::tempdir().unwrap();
        let default = dir.path().join("sessions");
        let nested = default.join("extra/sessions");
        let separate = dir.path().join("other/sessions");
        let history = History::new(
            BTreeSet::from([nested.clone(), separate.clone()]),
            &[SourceRoot {
                path: default,
                provider: "codex",
            }],
        );
        assert!(!history.excludes(&nested.join("log.jsonl")));
        assert!(history.excludes(&separate.join("log.jsonl")));
    }
}
