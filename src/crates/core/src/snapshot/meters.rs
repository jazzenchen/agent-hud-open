//! The meter view, the quota samples and the balance metrics, brought up to
//! date with the ledger before a snapshot is read from them.
use super::*;
use crate::l10n::tr;

impl crate::AgentHudCore {
    /// Brings the meter view, the quota samples and the balance metrics up to
    /// date with the ledger, and returns the time the snapshot is read at.
    pub(crate) fn prepare_meters(&mut self) -> Result<i64, String> {
        let now = wall_clock_ms();
        self.statistics.observed_at = Some(now);
        if let Some(database) = &self.database {
            if self.meters.view.is_none() || !self.meters.changes.is_empty() {
                let paths = self
                    .usage_projection
                    .as_ref()
                    .unwrap()
                    .selected
                    .iter()
                    .map(|path| path.to_string_lossy().into_owned())
                    .collect::<Vec<_>>();
                let result = if let Some(view) = &mut self.meters.view {
                    view.update(
                        database,
                        &paths,
                        &self.meters.changes,
                        now,
                        &self.price_regions,
                    )
                } else {
                    self.meters.billing = Default::default();
                    metering::View::load(database, &paths, now, &self.price_regions)
                        .map(|view| self.meters.view = Some(view))
                };
                if result.is_err() {
                    self.meters.view = None;
                    self.storage_issue = Some(tr!("Usage metrics could not be read from SQLite"))
                }
            }
        }
        if let Some(view) = &mut self.meters.view {
            if view.valid_until.is_some_and(|until| now >= until) || now < view.loaded_at {
                view.refresh_clock(now);
            }
        }
        if let (Some(db), Some(view)) = (&self.database, &self.meters.view) {
            self.meters.billing.prepare(
                db,
                view,
                &self.meters.changes,
                &self.accounts.billing,
                now,
            )?;
        } else {
            self.meters.billing = Default::default();
        }
        self.meters.changes.clear();
        if self.meters.samples.is_none() {
            if let Some(database) = &self.database {
                match metering::samples(database, now) {
                    Ok(samples) => self.meters.samples = Some(samples),
                    Err(_) => {
                        self.storage_issue =
                            Some(tr!("Quota history could not be read from SQLite"))
                    }
                }
            }
        }
        Ok(now)
    }
}
