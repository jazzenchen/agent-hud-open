//! Client evidence overlays presentation; it never changes token accounting.
use super::*;
use crate::naming::surfaces;

mod family;

pub(super) struct Presentation<'a> {
    hooks: &'a hook_events::HookEvidence,
    /// The lists agents keep of their own sessions.
    own_lists: &'a agent_hud_agents::sessions::OwnLists,
    clients: crate::clients::sessions::ClientSessions<'a>,
    discovery: &'a [ProviderDiscovery],
    pending: HashMap<String, HashMap<String, Vec<Value>>>,
    native_waiting: HashMap<String, HashSet<String>>,
    now: i64,
}
impl AgentHudCore {
    pub(super) fn presentation(&self, now: i64) -> Presentation<'_> {
        Presentation {
            hooks: &self.hook_events,
            own_lists: &self.own_lists,
            clients: self.client_sessions(),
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
        self.clients.settle(session);
    }
    /// Who has the session: whom its client says (`ClientSessions::kept_by`),
    /// else what its log and hooks tell (`surfaces::of_session`).
    fn surface(
        &self,
        source: &str,
        id: &str,
        log: Option<&Path>,
        client: Option<&str>,
        hook: Option<&surfaces::Surface>,
    ) -> surfaces::Surface {
        self.clients
            .kept_by(source, id, log)
            .unwrap_or_else(|| surfaces::of_session(source, client, hook))
    }
    /// The same for a session by its log's head alone.
    pub(super) fn kept_by(&self, head: &LogHead) -> surfaces::Surface {
        let reports = self.hooks.reports(&head.source, &head.id);
        let hook = reports.hook.as_ref().map(|report| &report.surface);
        let log = head.origin_path.as_deref().unwrap_or(&head.path);
        let client = head.client.as_deref();
        self.surface(&head.source, &head.id, Some(log), client, hook)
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
        // Who has the session, which stays as its prompts come from elsewhere.
        let hook = reports.hook.as_ref().map(|report| &report.surface);
        let id = session["id"].as_str().unwrap_or("").to_owned();
        let log = session["logPath"].as_str().map(Path::new);
        let surface = self.surface(&source, &id, log, client, hook);
        session["surface"] = json!(surface.tag());
        // A client the log does not name, its latest hook may: Devin CLI or
        // Devin Desktop, which share one session store.
        if session["client"].is_null() {
            if let Some(name) = reports.hook.as_ref().and_then(|report| {
                agent_hud_agents::naming::clients::reported_client(&source, &report.surface)
            }) {
                session["client"] = json!(name);
            }
        }
        self.family(session);
        // A way back the log itself gives; a client hook's origin, overlaid
        // next, replaces it.
        if session["navigationTarget"].is_null() {
            if let Some(target) = self.clients.way_back(session) {
                session["navigationTarget"] = target;
            }
        }
        if self.hooks.has_evidence(
            session["source"].as_str().unwrap_or(""),
            session["id"].as_str().unwrap_or(""),
        ) {
            self.hooks.overlay(session, self.now, own_line, client);
        }
        if session["navigationTarget"].is_null() {
            if let Some(target) = self.clients.way_back_after_hooks(session) {
                session["navigationTarget"] = target;
            }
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
                // A held request replaces its own transcript card. A different
                // question (even in the same turn) must keep its own blocking flag.
                || !pending.iter().any(|p| {
                    p["kind"] == existing["kind"]
                        && if p["itemId"].is_string() || existing["itemId"].is_string() {
                            p["itemId"] == existing["itemId"]
                        } else {
                            existing["isBlocking"] != false && p["isBlocking"] != false
                        }
                })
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
    pub(super) fn session(&self, log: &LogHead, child: Option<i64>) -> Value {
        let mut session = log.live_session(self.now, child);
        self.overlay(
            &mut session,
            log.updated_at,
            log.client.as_deref(),
            &log.prompts,
        );
        let origin = log.live.claude_project_origin.as_ref();
        self.clients.overlay_project(&mut session, origin);
        session
    }
    /// The same evidence overlay as a rendered row, without serializing every
    /// head during list filtering. Only hook-backed heads need a temporary row.
    pub(super) fn session_state(&self, log: &LogHead, child: Option<i64>) -> &'static str {
        let state = self.evidence_state(log, child);
        self.clients.state(log, state).unwrap_or(state)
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
    pub(super) fn effective_activity_at(&self, log: &LogHead, child: Option<i64>) -> Option<i64> {
        LogHead::plausible_at(self.activity_at(log, child), self.now).or_else(|| {
            let base = log.plausible_activity_at(self.now, child);
            let at = if self.hooks.has_evidence(&log.source, &log.id) {
                self.hooks.presentation_activity_at(
                    &log.source,
                    &log.id,
                    base,
                    matches!(
                        log.live.session_state(self.now, &log.source, child),
                        "running" | "waiting"
                    ),
                    LogHead::plausible_at(log.updated_at, self.now),
                    self.now,
                )
            } else {
                base
            };
            let pending = self
                .pending(&log.source, &log.id)
                .into_iter()
                .flatten()
                .filter_map(|row| {
                    LogHead::plausible_at(row["at"].as_str().and_then(metering::date_ms), self.now)
                })
                .max();
            at.into_iter().chain(pending).max()
        })
    }
    pub(super) fn within_window(&self, log: &LogHead, child: Option<i64>, days: i64) -> bool {
        LogHead::within_recent_days(self.effective_activity_at(log, child), self.now, days)
    }
    pub(super) fn recent(&self, log: &LogHead, days: i64, child: Option<i64>) -> bool {
        self.pending(&log.source, &log.id).is_some()
            || self.native_waiting(&log.source, &log.id)
            || log.listed_recent(self.now, days, child)
            || self.within_window(log, child, days)
    }
}
pub(super) fn sort_sessions(sessions: &mut [Value], now: i64) {
    let rank = |row: &Value| {
        LogHead::plausible_at(row["updatedAt"].as_str().and_then(metering::date_ms), now)
    };
    sessions.sort_unstable_by(|a, b| {
        rank(b)
            .cmp(&rank(a))
            .then_with(|| b["updatedAt"].as_str().cmp(&a["updatedAt"].as_str()))
            .then_with(|| a["source"].as_str().cmp(&b["source"].as_str()))
            .then_with(|| a["id"].as_str().cmp(&b["id"].as_str()))
    });
}

#[cfg(test)]
mod tests;
