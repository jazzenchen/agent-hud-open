//! The snapshot every window, the menu bar and MCP draw from: one collection
//! pass, then sessions, quotas, balances, accounts and providers as of the
//! metrics clock.
use super::*;
use crate::l10n::tr;

mod api_shown;
pub(crate) mod apis;
mod balances;
mod meters;
mod providers;
mod quotas;
mod session_rows;

/// A pass that changed nothing the snapshot shows, before any time it shows
/// falls due, renders nothing: the collector then sends pages the time alone.
/// Until every clock-driven change has a deadline, one is due this often.
pub(crate) const SAFETY_REFRESH_MS: i64 = 30_000;

/// The wall clock a snapshot is rendered at, in milliseconds. Tests pin it,
/// so two renders compare at moments they choose rather than whenever the
/// test thread happens to run.
pub(crate) fn wall_clock_ms() -> i64 {
    #[cfg(test)]
    if let Some(pinned) = PINNED_CLOCK.get() {
        return pinned;
    }
    Utc::now().timestamp_millis()
}

#[cfg(test)]
thread_local! {
    pub(crate) static PINNED_CLOCK: std::cell::Cell<Option<i64>> =
        const { std::cell::Cell::new(None) };
}

#[derive(Default)]
pub(crate) struct Rendered {
    /// Bumped when the account readings change.
    pub(crate) accounts: u64,
    /// What the last snapshot was rendered from, and when it falls due.
    pub(super) last: Option<(u64, i64)>,
}

/// The session rows a render built, kept for the next one.
pub(crate) struct ListedRows {
    /// Each listed session's row with the log it came from.
    rows: Vec<(PathBuf, Value)>,
}

impl crate::AgentHudCore {
    pub(crate) fn snapshot(&mut self) -> Result<Value, String> {
        self.collect();
        self.render_snapshot()
    }

    /// The reading half of a collection pass: new log lines, the indexes the
    /// session list joins, and the notice the snapshot carries.
    pub(crate) fn collect(&mut self) {
        self.prepare_timing();
        let previous_pending = self.reads.pending.len();
        let started = std::time::Instant::now();
        self.queue_due_bot_poll();
        let notice = self.scan(None).err();
        self.pace_reads(started.elapsed());
        if previous_pending != self.reads.pending.len() {
            self.usage_projection = None;
        }
        self.finish_indexing_run();
        let remaining = self.historical_reads().count();
        // The lists agents keep of their own sessions are read every pass, so
        // archiving a session there needs no log change to show.
        if self.own_lists.refresh(&self.provider_roots) {
            self.usage_projection = None;
        }
        // So is what the apps keep of whether the person saw a session's
        // latest reply, which no list depends on.
        self.refresh_reply_seen();
        // So is Claude Code's process registry, so that a session whose
        // process has gone stops running or waiting within a pass, not after
        // the transcript's half hour.
        let now = wall_clock_ms();
        self.claude_desktop
            .processes
            .refresh(&self.provider_roots, now);
        // A session its log says runs or waits that no running process
        // claims has ended, from a Claude Code that registers every process:
        // its own terminal, desktop app or headless run. Sub-agents and
        // other clients keep the transcript's clock.
        let unclaimed = self
            .logs
            .values()
            .filter(|log| {
                log.source == "claude"
                    && !log.gone
                    && log.live.parent_id.is_none()
                    && !crate::demo::is_demo(&log.path)
                    && matches!(
                        log.client.as_deref(),
                        Some("cli" | "sdk-cli" | "claude-desktop" | "claude-desktop-3p")
                    )
                    && matches!(
                        log.live.session_state(now, &log.source, None),
                        "running" | "waiting"
                    )
            })
            .map(|log| (log.id.as_str(), log.path.as_path()));
        self.claude_desktop.processes.unclaimed(unclaimed, now);
        if self.usage_projection.is_none() {
            self.read_projection_sources();
        }
        self.source_notice = notice.or_else(|| {
            (remaining > 0).then(|| {
                tr!(
                    count = remaining,
                    "Indexing {{count}} transcript files. Token totals are partial until indexing finishes."
                )
            })
        });
    }

    /// The snapshot, or with `changesOnly` and nothing changed since the last
    /// one before its deadline, `{"unchanged": true}`.
    pub(crate) fn render_if_changed(&mut self, params: &Value) -> Result<Value, String> {
        let now = wall_clock_ms();
        if params["changesOnly"] == true
            && self
                .render
                .last
                .is_some_and(|(key, due)| key == self.render_key() && now < due)
        {
            return Ok(json!({"unchanged": true}));
        }
        self.render_snapshot()
    }

    /// When the next snapshot is due though nothing changes: the earliest
    /// clock-driven change the last one showed, or the safety refresh.
    pub fn next_due(&self) -> Option<i64> {
        self.render.last.map(|(_, due)| due)
    }

    /// What a snapshot is rendered from, apart from the clock: the logs and
    /// the ledger, the account readings, hook facts, requests, whether the
    /// person saw the latest replies, settings, and what the collection pass
    /// noticed.
    fn render_key(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        self.statistics.revision.hash(&mut hash);
        self.render.accounts.hash(&mut hash);
        self.hook_events.revision().hash(&mut hash);
        self.requests.revision().hash(&mut hash);
        self.claude_desktop.processes.revision().hash(&mut hash);
        self.reply_seen.revision().hash(&mut hash);
        crate::starters::revision().hash(&mut hash);
        self.settings.to_string().hash(&mut hash);
        self.source_notice.hash(&mut hash);
        self.storage_issue.hash(&mut hash);
        self.reads.pending.len().hash(&mut hash);
        self.reads.recent_input.hash(&mut hash);
        self.indexing_run.is_some().hash(&mut hash);
        (
            self.usage_projection.is_none(),
            self.meters.view.is_none(),
            self.meters.changes.len(),
            self.meters.samples.is_none(),
        )
            .hash(&mut hash);
        hash.finish()
    }

    /// The earliest time after `now` at which a clock-driven part of the
    /// snapshot changes: a session going quiet or idle, a request or a hook
    /// fact lapsing, the meter view's hour or week moving on.
    fn render_due(&self, now: i64) -> i64 {
        let projection = self
            .usage_projection
            .as_ref()
            .expect("usage projection prepared");
        let logs = projection
            .selected
            .iter()
            .filter_map(|path| self.logs.get(path))
            .filter(|head| {
                !head.gone && !head.live.is_internal && !projection.earlier.contains_key(&head.path)
            })
            .collect::<Vec<_>>();
        let children = Self::active_subagents(&logs, now);
        // Every state change a log can make without a new event falls within
        // half an hour of its last event or a sub-agent's.
        let live = logs
            .iter()
            .filter_map(|log| {
                let child = children
                    .get(&(log.source.as_str(), log.id.as_str()))
                    .copied();
                let recent = log.live.last_event().into_iter().chain(child).max()?;
                (now - recent < 1_800_000)
                    .then(|| log.live.next_change(now, &log.source, child))
                    .flatten()
            })
            .min();
        [
            Some(now + SAFETY_REFRESH_MS),
            live,
            self.hook_events.next_change(now),
            self.requests.next_deadline(),
            self.meters.view.as_ref().and_then(|view| view.valid_until),
        ]
        .into_iter()
        .flatten()
        .filter(|at| *at > now)
        .min()
        .unwrap_or(now + SAFETY_REFRESH_MS)
    }

    pub(crate) fn render_snapshot(&mut self) -> Result<Value, String> {
        crate::l10n::follow(&self.settings["language"]);
        let notice = self.source_notice.clone();
        self.ensure_usage_projection();
        let now = self.prepare_meters()?;
        self.requests.expire(now);
        self.hook_events.ingest(&[], now);
        let deliveries = self.requests.deliveries(now);
        self.refresh_sessions_revision(now);
        let at = self.metrics_clock(now);
        // Sessions are presented as of the pass; what follows is as of now.
        let presented_at = now;
        let now = wall_clock_ms();
        let sessions = self.session_rows(presented_at, now, at);
        let approvals = self.answered_here(self.requests.views(now), &sessions);
        let mut providers = self.provider_rows(at);
        let clients = self.client_rows(&providers, at);
        let pending_meter = self.pending_meter_bounds();
        // Pausing a failed read stops the indexing timer, but does not make
        // its unread history complete. Consumers use this fact, not notices.
        let files = &self.reads.listing.files;
        let (bytes_done, bytes_total) = data_version::progress(files, &self.logs);
        // How far back a run has read, by day: only while one runs.
        let (oldest, unread) = self.indexing_run.map_or((None, None), |_| {
            data_version::reach(files, &self.logs, |path| {
                self.reads.failed.pausing(path, now)
            })
        });
        let pending = self.historical_reads().count();
        let indexing = json!({
            "complete": self.database.is_some()
                && self.storage_issue.is_none()
                && pending == 0,
            "pending": pending,
            "startedAtMs": self.reads.timing.as_ref().and_then(|t| t.started),
            "lastDurationMs": self.reads.timing.as_ref().and_then(|t| t.last_ms),
            "recentRead": self.recent_index_read(),
            "kind": self.indexing_run.map(data_version::Run::name),
            "dataVersion": crate::DATA_VERSION,
            "bytesDone": bytes_done,
            "bytesTotal": bytes_total,
            "oldestLogAt": oldest.map(crate::iso),
            "readBackTo": unread.map(crate::iso),
        });
        let quotas = self.quota_rows(at, now, &pending_meter);
        let relay_users = self.relay_users(at);
        let mut billing = self.billing_rows(at, &pending_meter, &relay_users, &quotas);
        let mut accounts = self.account_rows();
        let relays = self.relay_rows(&relay_users);
        // What each key read, before any merge: an agent's own page still
        // says what the API its configuration points at has left.
        let read_by_key = billing.clone();
        // Every balance read with a key, and every relay, as the profiles
        // the person names and merges; a merged one gives way here.
        let profiles = apis::apply(
            &mut accounts,
            &mut billing,
            &relays,
            &self.settings[apis::SETTING],
            &|id| {
                let agent = agent_hud_agents::split::agent_of(id).unwrap_or(id);
                agent_hud_agents::by_id(agent)
                    .map_or(id, |agent| agent.name)
                    .to_owned()
            },
        );
        // A relay or another vendor's API an agent spends is one of the
        // ways its quota is read (agents `relays::source`).
        for provider in &mut providers {
            let apis = agent_hud_agents::relays::source::of_agent(
                provider["id"].as_str().unwrap_or_default(),
                &relays,
                &self.accounts.services,
                &read_by_key,
            );
            if !apis.is_empty() {
                let mut shown = apis;
                let agent = provider["id"].as_str().unwrap_or_default().to_owned();
                let saved = &self.settings[apis::SETTING];
                api_shown::complete(&mut shown, &agent, &profiles, &accounts, &billing, saved);
                provider["thirdPartyApis"] = json!(shown);
            }
        }
        let island_events = self
            .island_events
            .update(&sessions, &quotas, &accounts, &providers, now);
        self.render.last = Some((self.render_key(), self.render_due(now)));
        let projection = self
            .usage_projection
            .as_ref()
            .expect("usage projection prepared");
        Ok({
            let mut snapshot = json!({"islandEvents":island_events,"schemaVersion":1,"statisticsRevision":self.statistics.revision,"sessionsRevision":self.sessions_revision,"sessionScope":"recent","indexing":indexing,"generatedAt":Utc::now().to_rfc3339(),"mode":if self.demo{"demo"}else{"live"},"connection":{"status":"connected","platform":self.platform,"message":notice.unwrap_or_else(|| tr!("Local transcripts and client events; hook connection status is reported separately."))},"totals":projection.totals.json(),"quotas":quotas,"accounts":accounts,"sessions":sessions,"timeline":projection.timeline,"providers":providers,"clients":clients,"approvals":approvals,"requestDeliveries":deliveries,"settings":self.settings,"language":crate::l10n::current().code(),"capabilities":serde_json::from_str::<Value>(include_str!("../../../packages/protocol/capabilities.json")).expect("checked-in capability manifest"),"billing":billing,"relays":relays,"apis":profiles});
            // What the person asked to read again that is not read yet.
            snapshot["accountsAsking"] = json!(self.accounts.asking);
            snapshot["archived"] = self.archive_facts();
            let reports = self.hook_events.custom_report_times();
            if !reports.is_empty() {
                snapshot["customAgentReports"] = json!(reports);
            }
            snapshot
        })
    }

    /// The time rates, forecasts and cost windows are worked out at: when what
    /// they are made of last changed (usage written, a quota or balance read),
    /// and at most a minute ago. A pass that brought nothing new then renders
    /// the snapshot it rendered before, and the host sends pages only the time.
    fn metrics_clock(&mut self, now: i64) -> i64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        self.statistics.revision.hash(&mut hasher);
        for rows in [&self.accounts.quotas, &self.accounts.billing] {
            serde_json::to_string(rows)
                .unwrap_or_default()
                .hash(&mut hasher);
        }
        let inputs = hasher.finish();
        match self.metrics_clock {
            Some((seen, at)) if seen == inputs && (at..at + 60_000).contains(&now) => at,
            _ => {
                self.metrics_clock = Some((inputs, now));
                now
            }
        }
    }
}
