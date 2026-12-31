//! The logs waiting to be read and when the next pass is due: what the
//! watcher and hooks point at, and the cheap look between passes.
use crate::{log_files, AgentHudCore};
use chrono::Utc;
use std::{collections::HashSet, path::PathBuf, time::Duration};

/// What a pass reads at most while no log waits, in bytes.
const PASS_BUDGET: u64 = 16 * 1024 * 1024;
/// What a pass reads at most while logs wait to be read.
const WAITING_BUDGET: u64 = 128 * 1024 * 1024;

/// How long a pass reads logs at most before it lets the snapshot out: the
/// core lock is held meanwhile, and the app's worker, its windows and the
/// phones wait for it. What is left is read in the next pass, 2 s later
/// while logs wait (2026-12-07: reading Antigravity's databases held it for
/// seconds a pass, for minutes after a launch).
#[cfg(not(test))]
const PASS_TIME: Duration = Duration::from_millis(400);
/// A test's pass reads all it was given, however slow the computer is; one
/// about the limit sets its own (`Reads::time`).
#[cfg(test)]
const PASS_TIME: Duration = Duration::MAX;

impl super::Reads {
    /// Newest first, keeping paused failures visible without retrying them.
    pub(super) fn ready(
        &mut self,
        only: Option<&HashSet<PathBuf>>,
        errors: &mut Vec<String>,
    ) -> Vec<(PathBuf, log_files::FileStamp)> {
        let mut found = self
            .pending
            .iter()
            .filter(|path| only.is_none_or(|only| only.contains(*path)))
            .filter_map(|path| {
                self.listing
                    .files
                    .get(path)
                    .map(|file| (path.clone(), *file))
            })
            .collect::<Vec<_>>();
        found.sort_unstable_by_key(|(_, file)| std::cmp::Reverse(file.modified));
        let started = Utc::now().timestamp_millis();
        if only.is_none() {
            self.failed.keep(&self.listing.files);
        }
        found.retain(|(path, _)| {
            if self.failed.pausing(path, started) {
                errors.extend(self.failed.reason(path).map(str::to_owned));
                false
            } else {
                true
            }
        });
        found
    }

    /// How many bytes this pass may read.
    pub(crate) fn budget(&self) -> u64 {
        self.budget.unwrap_or(PASS_BUDGET)
    }
    /// How long this pass may read.
    pub(crate) fn time(&self) -> Duration {
        self.time.unwrap_or(PASS_TIME)
    }
}

impl AgentHudCore {
    /// Queues the logs the listing found changed, and waits no more for those
    /// it has not: one deleted before its first read, or one a hook named
    /// that is gone, has no file to read and would be waited for until the
    /// app quits. One that comes back is listed as changed, and waits again.
    pub(crate) fn queue_changed_logs(&mut self) {
        let files = &self.reads.listing.files;
        for path in &self.reads.listing.changed {
            let file = files.get(path);
            if file.is_some_and(|file| super::needs_read(self.logs.get(path), file)) {
                self.reads.pending.insert(path.clone());
            }
        }
        self.reads.pending.retain(|path| files.contains_key(path));
        self.reads.forced.retain(|path| files.contains_key(path));
    }

    /// Whether logs are still waiting to be read: while indexing, the
    /// collector reads again every 2 s (agent-hud-native-open
    /// UsageRefresh.indexingInterval).
    pub fn indexing(&self) -> bool {
        self.waiting_reads() > 0
    }

    /// Logs still to be read, leaving out those pausing after a failed read,
    /// which are neither read nor waited for meanwhile.
    pub(crate) fn waiting_reads(&self) -> usize {
        let now = Utc::now().timestamp_millis();
        self.reads
            .pending
            .iter()
            .filter(|path| !self.reads.failed.pausing(path, now))
            .count()
    }

    /// The collector still schedules every pending page. A reader that has
    /// already committed a watermark only follows the live tail, so it need
    /// not hold the historical run open. Failed reads stay visible.
    pub(crate) fn historical_reads(&self) -> impl Iterator<Item = &PathBuf> {
        self.reads.pending.iter().filter(|path| {
            self.reads.failed.retry_at(path).is_some()
                || !self.logs.get(*path).is_some_and(|log| {
                    log.has_watermark
                        && !log.gone
                        && log.parser_version == crate::PARSER_VERSION
                        && log.reader_version == crate::source_db::reader_version(path, &log.source)
                })
        })
    }

    /// Paces reading after a pass whose reading took `took`. While logs wait,
    /// the next pass may read twice as much after a quick pass and half as
    /// much after a slow one, so a pass spends a quarter to half a second
    /// reading on whatever computer this is, between 16 and 128 MB. Once none
    /// waits, a pass reads 16 MB at most.
    pub(crate) fn pace_reads(&mut self, took: Duration) {
        let budget = self.reads.budget();
        self.reads.budget = Some(if self.waiting_reads() == 0 {
            PASS_BUDGET
        } else if took < Duration::from_millis(250) {
            (budget * 2).min(WAITING_BUDGET)
        } else if took > Duration::from_millis(500) {
            (budget / 2).max(PASS_BUDGET)
        } else {
            budget
        });
    }

    pub fn file_changes(&mut self, paths: Option<HashSet<PathBuf>>) {
        self.reads.listing.note_changes(paths);
    }

    /// The cheap half of collection, between passes: a stat-only look at the
    /// logs clients hold open, whose writes can reach the watcher late, and at
    /// the lists agents keep of their sessions. Reads no log; true when a pass is due.
    pub fn look(&mut self) -> bool {
        let active = self.active_logs();
        let mut due = self.reads.listing.stale(&self.provider_roots, &active);
        due |= self.queue_due_bot_poll();
        if due {
            // The pass rechecks the logs held open at once and reads them.
            self.reads.active_checked_at = None;
        }
        // Archiving a session in an agent that keeps it in a list of its own
        // changes no log. Those files are stat-checked here and only the
        // changed ones read again.
        if self.own_lists.refresh(&self.provider_roots) {
            self.usage_projection = None;
            due = true;
        }
        // Opening a session in its own app changes no log either, nor any
        // list: the usage projection stands.
        due |= self.refresh_reply_seen();
        due
    }

    /// Queues a working Grok Bot turn's roster to be read again once its
    /// poll falls due; true when it did. A look and a pass both take it: the
    /// poll makes a pass due (`next_pass_due`), and a pass that left it in
    /// place would stay due and run again at once, for as long as the turn
    /// works.
    pub(crate) fn queue_due_bot_poll(&mut self) -> bool {
        if !self
            .reads
            .bot_poll
            .as_ref()
            .is_some_and(|(at, _)| Utc::now().timestamp_millis() >= *at)
        {
            return false;
        }
        if let Some((_, path)) = self.reads.bot_poll.take() {
            self.reads.pending.insert(path.clone());
            self.reads.forced.insert(path);
        }
        true
    }

    /// When a pass is due even without an event: reconcile logs, retry a
    /// failed read, poll a bot or age a cached observation on manual pace.
    pub fn next_pass_due(&self) -> Option<std::time::Instant> {
        use agent_hud_agents::account::ways::{LOCAL_RECORD_FRESH_MS, LOCAL_RECORD_RETENTION_MS};
        let now = Utc::now().timestamp_millis();
        let retry = self
            .reads
            .pending
            .iter()
            .filter_map(|path| self.reads.failed.retry_at(path))
            .min();
        let bot = self.reads.bot_poll.as_ref().map(|(at, _)| *at);
        let quota = self
            .accounts
            .quotas
            .iter()
            .filter(|row| crate::accounts::external_quota(row))
            .filter_map(|row| {
                let observed = crate::metering::date_ms(row["observedAt"].as_str()?)?;
                if row["status"] == "stale" {
                    return Some(observed.saturating_add(LOCAL_RECORD_RETENTION_MS));
                }
                let fresh = observed.saturating_add(LOCAL_RECORD_FRESH_MS);
                let reset = row["resetAt"].as_str().and_then(crate::metering::date_ms);
                Some(reset.map_or(fresh, |at| at.min(fresh)))
            })
            .min();
        let next = [retry, bot, quota].into_iter().flatten().min().map(|at| {
            let delay = u64::try_from(at.saturating_sub(now)).unwrap_or(0);
            std::time::Instant::now() + Duration::from_millis(delay)
        });
        self.reads
            .listing
            .next_reconcile()
            .into_iter()
            .chain(next)
            .min()
    }

    /// Whether logs a hook pointed at still wait to be read.
    pub fn has_reminded_reads(&self) -> bool {
        !self.reads.forced.is_empty()
    }

    pub fn remind_paths(&mut self, paths: Vec<PathBuf>) -> usize {
        let mut accepted = HashSet::new();
        for path in paths {
            // The hook may name the compact stream even when only the full
            // stream exists. Resolve its directory, then validate the file
            // under the configured root before queuing a read.
            let canonical = path.canonicalize().ok();
            let Some(real) = canonical.clone().or_else(|| {
                let name = path.file_name()?.to_str()?;
                if !agent_hud_agents::antigravity::transcript::is_transcript_name(name) {
                    return None;
                }
                Some(path.parent()?.canonicalize().ok()?.join(name))
            }) else {
                continue;
            };
            for (root, source) in &self.provider_roots {
                let Ok(real_root) = root.canonicalize() else {
                    continue;
                };
                if (real == real_root || real.starts_with(&real_root))
                    && log_files::accepts_source(&real, source)
                {
                    let mapped = if root.is_file() {
                        root.clone()
                    } else {
                        match real.strip_prefix(&real_root) {
                            Ok(tail) => root.join(tail),
                            Err(_) => continue,
                        }
                    };
                    let mapped = if *source == "antigravity" {
                        let selected = log_files::antigravity_path(&mapped);
                        if !selected.symlink_metadata().is_ok_and(|m| m.is_file()) {
                            continue;
                        }
                        if let Some(other) = log_files::other_transcript(&selected, source) {
                            self.reads.pending.remove(&other);
                            self.reads.forced.remove(&other);
                            accepted.remove(&other);
                        }
                        selected
                    } else if canonical.is_some() {
                        mapped
                    } else {
                        continue;
                    };
                    self.reads.pending.insert(mapped.clone());
                    self.reads.forced.insert(mapped.clone());
                    accepted.insert(mapped);
                    break;
                }
            }
        }
        accepted.len()
    }
}
