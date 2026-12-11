//! Client evidence overlays presentation; it never changes token accounting.
use super::*;
use crate::naming::surfaces;

pub(super) struct Presentation<'a> {
    hooks: &'a hook_events::HookEvidence,
    claude_desktop: &'a agent_hud_agents::claude::transcript::ClaudeDesktopIndex,
    claude_projects_supported: bool,
    claude_jobs: &'a claude_jobs::ClaudeJobs,
    claude_processes: &'a agent_hud_agents::claude::processes::ClaudeProcesses,
    discovery: &'a [ProviderDiscovery],
    pending: HashMap<String, HashMap<String, Vec<Value>>>,
    native_waiting: HashMap<String, HashSet<String>>,
    now: i64,
}
impl AgentHudCore {
    pub(super) fn presentation(&self, now: i64) -> Presentation<'_> {
        Presentation {
            hooks: &self.hook_events,
            claude_desktop: &self.claude_desktop.index,
            claude_projects_supported: self.claude_projects_supported,
            claude_jobs: &self.claude_desktop.jobs,
            claude_processes: &self.claude_desktop.processes,
            discovery: &self.discovery,
            pending: self.requests.session_attention(),
            native_waiting: self.requests.native_waiting_sessions(),
            now,
        }
    }
}
impl Presentation<'_> {
    fn pending(&self, source: &str, id: &str) -> Option<&Vec<Value>> {
        self.pending
            .get(source)
            .and_then(|sessions| sessions.get(id))
    }
    fn native_waiting(&self, source: &str, id: &str) -> bool {
        self.native_waiting
            .get(source)
            .is_some_and(|sessions| sessions.contains(id))
    }
    /// `client` is the client the session's log last named (Claude Code's
    /// `entrypoint`), which decides between a hook origin and a newer log;
    /// `prompts` are the log's first and latest prompts, which hooks and
    /// deliveries tell where they were typed. A Claude Code session whose
    /// process has gone is settled last, over whatever the evidence said.
    pub(super) fn overlay(
        &self,
        session: &mut Value,
        own_line: Option<i64>,
        client: Option<&str>,
        prompts: &surfaces::PromptStamps,
    ) {
        self.overlay_evidence(session, own_line, client, prompts);
        crate::clients::claude_processes::settle(session, self.claude_processes);
        if session["source"] == "claude" {
            self.job_question(session);
        }
    }
    fn overlay_evidence(
        &self,
        session: &mut Value,
        own_line: Option<i64>,
        client: Option<&str>,
        prompts: &surfaces::PromptStamps,
    ) {
        let source = session["source"].as_str().unwrap_or("").to_owned();
        let reports = self
            .hooks
            .reports(&source, session["id"].as_str().unwrap_or(""));
        session["origins"] = surfaces::resolve(&source, prompts, client, &reports).json();
        // A client the log does not name, its latest hook may: Devin CLI or
        // Devin Desktop, which share one session store.
        if session["client"].is_null() {
            if let Some(name) = reports.hook.as_ref().and_then(|report| {
                agent_hud_agents::naming::clients::reported_client(&source, &report.surface)
            }) {
                session["client"] = json!(name);
            }
        }
        let claude = session["source"].as_str() == Some("claude");
        let desktop = claude
            .then(|| session["id"].as_str())
            .flatten()
            .and_then(|id| self.claude_desktop.targets.get(id))
            .cloned();
        // The session that started this one from within the desktop app.
        if let Some(starter) = claude
            .then(|| session["id"].as_str())
            .flatten()
            .and_then(|id| self.claude_desktop.started_by.get(id))
        {
            session["startedBy"] = json!(starter);
        }
        // The session this one is its owner's side chat of.
        if let Some(beside) = claude
            .then(|| session["id"].as_str())
            .flatten()
            .and_then(|id| self.claude_desktop.side_chats.get(id))
        {
            session["sideChatOf"] = json!(beside);
        }
        // A way back the log itself gives; a client hook's origin, overlaid
        // next, replaces it. A Claude Code session opens in the desktop app's
        // tab only when it runs there (its entrypoint), and a Codex Desktop
        // thread opens in Codex without hooks (agent-hud-native-open
        // ClaudeCodeProvider.navigationTarget, CodexTranscript).
        if session["navigationTarget"].is_null() {
            let id = session["id"].as_str().unwrap_or("").to_owned();
            match session["source"].as_str() {
                Some("claude") => {
                    let kind = agent_hud_agents::claude::transcript::desktop_kind(
                        session["client"].as_str(),
                    );
                    if let Some(target) = desktop
                        .as_ref()
                        .filter(|target| kind.is_some_and(|kind| target["kind"] == kind))
                    {
                        session["navigationTarget"] = target.clone();
                    }
                }
                Some("codex")
                    if session["client"] == "Codex Desktop"
                        && agent_hud_agents::claude::transcript::uuid(&id) =>
                {
                    session["navigationTarget"] = json!({"kind":"codex-thread","id":id});
                }
                _ => {}
            }
        }
        if self.hooks.has_evidence(
            session["source"].as_str().unwrap_or(""),
            session["id"].as_str().unwrap_or(""),
        ) {
            self.hooks.overlay(session, self.now, own_line, client);
        }
        // Another app-server client's thread (a wrapper's own originator)
        // opens in the Codex app, which lists it too. Its app-server runs
        // outside Codex Desktop, so a hook origin has cleared the way back.
        if session["source"] == "codex"
            && session["navigationTarget"].is_null()
            && agent_hud_agents::naming::clients::codex_other_client(session["client"].as_str())
        {
            let id = session["id"].as_str().unwrap_or("").to_owned();
            if agent_hud_agents::claude::transcript::uuid(&id) {
                session["navigationTarget"] = json!({"kind":"codex-thread","id":id});
            }
        }
        if claude && session["navigationTarget"].is_null() {
            self.background_job_target(session, desktop);
        }
        let app = self
            .discovery
            .iter()
            .find(|found| found.id == source)
            .and_then(|found| found.navigation_target.as_ref());
        // A Harness session opens through the desktop app's link, so it has
        // a way back only where that link opens on this host.
        if app.is_none() && session["navigationTarget"]["kind"] == "deepseek-session" {
            session["navigationTarget"] = Value::Null;
        }
        if session["navigationTarget"].is_null() {
            if let Some(target) = app {
                session["navigationTarget"] = target.clone();
            }
        }
        let source = session["source"].as_str().unwrap_or("");
        let id = session["id"].as_str().unwrap_or("");
        let Some(pending) = self.pending(source, id) else {
            if self.native_waiting(source, id) {
                session["state"] = json!("waiting");
            }
            return;
        };
        let at = pending
            .iter()
            .filter_map(|row| row["at"].as_str().and_then(metering::date_ms))
            .max();
        session["state"] = json!("waiting");
        if !session["liveFacts"].is_object() {
            session["liveFacts"] = json!({"turnId":null,"turnStartedAt":null,"outcome":null,"endedAt":null,"limitedUntil":null,"observedAt":session["updatedAt"],"lastEventAt":session["updatedAt"],"activity":null,"requests":[]});
        }
        let mut requests = session["liveFacts"]["requests"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        requests.retain(|existing| {
            !existing["id"]
                .as_str()
                .is_some_and(|id| id.starts_with("log:"))
                || !pending.iter().any(|p| p["kind"] == existing["kind"])
        });
        requests.extend(pending.iter().cloned());
        session["liveFacts"]["requests"] = json!(requests);
        if let Some(at) = at {
            let at = at.max(
                session["updatedAt"]
                    .as_str()
                    .and_then(metering::date_ms)
                    .unwrap_or(at),
            );
            if let Some(date) = DateTime::<Utc>::from_timestamp_millis(at) {
                session["updatedAt"] = json!(date.to_rfc3339());
                session["liveFacts"]["lastEventAt"] = session["updatedAt"].clone();
                session["liveFacts"]["observedAt"] = session["updatedAt"].clone();
            }
        }
    }
    /// A background job waiting with no request here: its question went to
    /// Claude Code's own prompt (the permission hook found no app, or was
    /// told to leave it), which only `claude attach <job>` shows. The session
    /// carries that question so a page can say what it asks and where to
    /// answer it.
    fn job_question(&self, session: &mut Value) {
        if session["state"] != "waiting"
            || session["liveFacts"]["requests"]
                .as_array()
                .is_some_and(|requests| !requests.is_empty())
        {
            return;
        }
        let Some(asking) = session["id"]
            .as_str()
            .and_then(|id| self.claude_jobs.asking(id))
        else {
            return;
        };
        if session["liveFacts"].is_object() {
            session["liveFacts"]["clientQuestion"] = asking.clone();
        }
    }
    /// A Claude Code background job's own hooks name the command line and no
    /// destination, which says nothing of where its session is. Until the
    /// desktop app took it in, returning to it moves it there; after that it
    /// returns to the desktop app's session, even before the desktop app wrote
    /// to its log. A session another client runs keeps what hooks decided.
    fn background_job_target(&self, session: &mut Value, desktop: Option<Value>) {
        let Some(place) = session["id"]
            .as_str()
            .and_then(|id| self.claude_jobs.place(id))
        else {
            return;
        };
        session["navigationTarget"] = match place {
            claude_jobs::JobPlace::Elsewhere => return,
            claude_jobs::JobPlace::Desktop => {
                desktop.unwrap_or_else(|| json!({"kind":"claude-desktop","id":session["id"]}))
            }
            claude_jobs::JobPlace::Job(job) => desktop.unwrap_or(job),
        };
    }
    pub(super) fn session(&self, log: &LogHead, child: Option<i64>) -> Value {
        let mut session = log.live_session(self.now, child);
        self.overlay(
            &mut session,
            log.updated_at,
            log.client.as_deref(),
            &log.prompts,
        );
        if self.claude_projects_supported {
            crate::clients::claude_project::overlay_worker(
                self.claude_desktop,
                &mut session,
                log.live.claude_project_origin.as_ref(),
            );
        }
        session
    }
    /// The same evidence overlay as a rendered row, without serializing every
    /// head during list filtering. Only hook-backed heads need a temporary row.
    pub(super) fn session_state(&self, log: &LogHead, child: Option<i64>) -> &'static str {
        let state = self.evidence_state(log, child);
        if log.source == "claude" {
            if let Some(told) = crate::clients::claude_processes::state(
                self.claude_processes,
                &log.id,
                log.live.last_event(),
                state,
            ) {
                return told;
            }
        }
        state
    }
    /// The state the log and the hooks give, before a process says otherwise.
    fn evidence_state(&self, log: &LogHead, child: Option<i64>) -> &'static str {
        if self.pending(&log.source, &log.id).is_some() || self.native_waiting(&log.source, &log.id)
        {
            return "waiting";
        }
        if self.hooks.has_evidence(&log.source, &log.id) {
            return match self.session(log, child)["state"].as_str() {
                Some("running") => "running",
                Some("waiting") => "waiting",
                Some("idle") => "idle",
                _ => "unverified",
            };
        }
        log.live.session_state(self.now, &log.source, child)
    }
    pub(super) fn activity_at(&self, log: &LogHead, child: Option<i64>) -> Option<i64> {
        let base = log.activity_at(child);
        let at = if self.hooks.has_evidence(&log.source, &log.id) {
            self.hooks.presentation_activity_at(
                &log.source,
                &log.id,
                base,
                matches!(
                    log.live.session_state(self.now, &log.source, child),
                    "running" | "waiting"
                ),
                log.updated_at,
                self.now,
            )
        } else {
            base
        };
        let pending = self
            .pending(&log.source, &log.id)
            .into_iter()
            .flatten()
            .filter_map(|row| row["at"].as_str().and_then(metering::date_ms))
            .max();
        at.into_iter().chain(pending).max()
    }
    pub(super) fn recent(&self, log: &LogHead, days: i64, child: Option<i64>) -> bool {
        self.pending(&log.source, &log.id).is_some()
            || self.native_waiting(&log.source, &log.id)
            || log.listed_recent(self.now, days, child)
            || self
                .activity_at(log, child)
                .is_some_and(|at| at >= self.now - days * 86_400_000)
    }
}
pub(super) fn sort_sessions(sessions: &mut [Value]) {
    sessions.sort_unstable_by(|a, b| {
        b["updatedAt"]
            .as_str()
            .cmp(&a["updatedAt"].as_str())
            .then_with(|| a["source"].as_str().cmp(&b["source"].as_str()))
            .then_with(|| a["id"].as_str().cmp(&b["id"].as_str()))
    });
}

#[cfg(test)]
mod tests;
