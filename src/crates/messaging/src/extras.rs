//! Live sessions outside the 24-hour snapshot (such as checked-in DeepSeek
//! Harness sessions before collection or reopened after 24 hours), provided
//! through one shared list and `session_detail` cache so `list_sessions`,
//! `send_message`, `user_sessions`, `user_send` and `LocalClients` targets
//! agree.
use super::*;
use std::time::{Duration, Instant, SystemTime};

/// How long one round of live extras may wait in all for the application's
/// data, which a collection pass may hold for many seconds, before it keeps
/// what it found last time.
const EXTRAS_WAIT: Duration = Duration::from_secs(2);

/// Whether an indexed session is an active, visible root session (not a
/// sub-agent and not archived).
fn is_visible_root(session: &Value) -> bool {
    session["parentId"].is_null() && session["archived"] != true
}

impl Messaging {
    /// Live sessions outside the 24-hour snapshot, collected from each
    /// client's extra-session provider.
    /// Their lookups wait for the application's data for `EXTRAS_WAIT` in
    /// all, so a long collection pass never holds up the call for long.
    pub(crate) fn live_extras(&self, host: &Host<'_>) -> Vec<Value> {
        let now = SystemTime::now();
        let mono = Instant::now();
        let deadline = mono + EXTRAS_WAIT;
        let channel = self.clients.deepseek_channel();
        let cache = &self.extra_cache;
        let mut extras = deepseek_extras(channel.as_ref(), host, cache, now, mono, deadline);
        extras.extend(codex_extras(
            &self.places.codex_data,
            host,
            cache,
            mono,
            deadline,
        ));
        extras.extend(muse_extra(self, host));
        extras
    }

    /// Resolves a journaled Codex sender for `reply_to` when it is absent from
    /// both the 24-hour snapshot and `extras`, refusing sub-agents and any
    /// archived or deleted thread.
    pub(crate) fn reply_extra(
        &self,
        host: &Host<'_>,
        extras: &[Value],
        from: &Party,
    ) -> Option<Value> {
        if from.client != "codex"
            || !agent_on(host.snapshot, "codex")
            || find_in_any(host.snapshot, extras, &from.client, &from.session_id).is_some()
        {
            return None;
        }
        let mono = Instant::now();
        if let Some(session) =
            self.extra_cache
                .session_detail(host, "codex", &from.session_id, mono, None)
        {
            if is_visible_root(&session)
                && !delivery::codex_thread_archived(&self.places.codex_data, &from.session_id)
            {
                return Some(session);
            }
            return None;
        }
        if !delivery::codex_thread_active(&self.places.codex_data, &from.session_id) {
            return None;
        }
        Some(json!({
            "id": from.session_id,
            "source": "codex",
            "title": from.title,
            "cwd": Value::Null,
            "project": Value::Null,
            "state": "idle",
            "model": Value::Null,
            "parentId": Value::Null,
            "updatedAt": Value::Null,
        }))
    }

    /// A main session the app's index knows (`hud_sessions` with `scope:
    /// "all"`) though neither the 24-hour snapshot nor the live extras list
    /// it (Open #232): an idle "contact window" a send names by its exact id.
    /// Of `client` where one is named; never a sub-agent, an archived
    /// session, or one of a client the person turned off. Whether it takes
    /// a message now is still decided as for any other session.
    pub(crate) fn indexed_session(
        &self,
        host: &Host<'_>,
        client: Option<&str>,
        id: &str,
    ) -> Option<Value> {
        let detail = (host.query)("session_detail", json!({"id": id})).ok()?;
        let session = &detail["session"];
        let source = session["source"].as_str()?;
        let known = Provider::parse(source).is_some()
            && client.is_none_or(|client| client == source)
            && session["id"]
                .as_str()
                .is_some_and(|own| same_session(own, id))
            && agent_on(host.snapshot, source)
            && is_visible_root(session)
            && !(source == "codex" && delivery::codex_thread_archived(&self.places.codex_data, id));
        known.then(|| session.clone())
    }

    /// Updates `LocalClients` targets with both snapshot sessions and `extras`.
    pub(crate) fn sync_targets(&self, host: &Host<'_>, extras: &[Value]) {
        self.clients
            .update_targets(sessions_targets_with(host.snapshot, extras));
    }

    /// Canonicalizes an MCP caller's session id against the snapshot and live
    /// extra sessions (for example, adding `deepseek:` to a bare checked-in
    /// DeepSeek Harness session id).
    pub(crate) fn canonical_caller(
        &self,
        snapshot: &Value,
        extras: &[Value],
        mut caller: Caller,
    ) -> Caller {
        if let Some(session_id) = find_in_any(snapshot, extras, &caller.client, &caller.session_id)
            .and_then(|s| s["id"].as_str())
        {
            caller.session_id = session_id.to_owned();
        } else if caller.client == "muse-code" && !caller.session_id.starts_with("muse-code:") {
            caller.session_id = format!("muse-code:{}", caller.session_id);
        } else if caller.client == "muse" && !caller.session_id.starts_with("muse:") {
            caller.session_id = format!("muse:{}", caller.session_id);
        } else if caller.client == "deepseek"
            && !caller.session_id.starts_with("deepseek:")
            && self
                .clients
                .deepseek_channel()
                .as_ref()
                .is_some_and(|ch| ch.runs(&caller.session_id, SystemTime::now()))
        {
            caller.session_id = format!("deepseek:{}", caller.session_id);
        }
        caller
    }
}

/// Snapshot targets plus any live extra sessions outside the 24-hour snapshot.
pub(crate) fn sessions_targets_with(snapshot: &Value, extras: &[Value]) -> Vec<SessionTarget> {
    let mut targets = sessions_targets(snapshot);
    for session in extras {
        let Some(provider) = session["source"].as_str().and_then(Provider::parse) else {
            continue;
        };
        let Some(id) = session["id"].as_str() else {
            continue;
        };
        if !targets
            .iter()
            .any(|target| target.provider == provider && same_session(&target.session_id, id))
        {
            targets.push(SessionTarget {
                provider,
                session_id: id.into(),
                thread_id: (provider == Provider::Codex).then(|| id.into()),
                parent_id: session["parentId"].as_str().map(str::to_owned),
            });
        }
    }
    targets
}

/// Checked-in DeepSeek Harness root sessions missing from `host.snapshot`:
/// enriched from `session_detail` (cached per `sessionsRevision`/TTL) when
/// already indexed, otherwise represented from their live plugin check-in so
/// `list_sessions` and `send_message` can address and reply to them immediately.
fn deepseek_extras(
    channel: Option<&delivery::DeepSeekChannel>,
    host: &Host<'_>,
    cache: &ExtraCache,
    now: SystemTime,
    mono: Instant,
    deadline: Instant,
) -> Vec<Value> {
    if !agent_on(host.snapshot, "deepseek") {
        return Vec::new();
    }
    let Some(channel) = channel else {
        return Vec::new();
    };
    let mut ids = channel.loaded(now).into_iter().collect::<Vec<_>>();
    ids.sort();
    let mut extras = Vec::new();
    for bare in ids {
        if find_in(host.snapshot, "deepseek", &bare).is_some() {
            continue;
        }
        let id = format!("deepseek:{bare}");
        if let Some(session) = cache.session_detail(host, "deepseek", &id, mono, Some(deadline)) {
            if is_visible_root(&session) {
                extras.push(session);
            }
            continue;
        }
        let updated = channel
            .last_check_in(&bare)
            .map(|at| chrono::DateTime::<chrono::Utc>::from(at).to_rfc3339());
        extras.push(json!({
            "id": id,
            "source": "deepseek",
            "title": Value::Null,
            "cwd": Value::Null,
            "project": Value::Null,
            "state": "idle",
            "model": Value::Null,
            "parentId": Value::Null,
            "updatedAt": updated,
        }));
    }
    extras
}

/// Live Codex threads whose writer lock an app holds outside the 24-hour
/// snapshot, enriched via cached `session_detail` and excluding sub-agents and
/// archived threads.
fn codex_extras(
    codex_data: &Path,
    host: &Host<'_>,
    cache: &ExtraCache,
    mono: Instant,
    deadline: Instant,
) -> Vec<Value> {
    if !agent_on(host.snapshot, "codex") {
        return Vec::new();
    }
    let mut extras = Vec::new();
    for id in cache.codex_open_threads(codex_data, host.snapshot, mono) {
        if find_in(host.snapshot, "codex", &id).is_some()
            || delivery::codex_thread_archived(codex_data, &id)
        {
            continue;
        }
        if let Some(session) = cache.session_detail(host, "codex", &id, mono, Some(deadline)) {
            if is_visible_root(&session) {
                extras.push(session);
            }
        }
    }
    extras
}

pub(crate) fn party_any(snapshot: &Value, extras: &[Value], client: &str, id: &str) -> Party {
    Party {
        client: client.into(),
        session_id: id.into(),
        title: find_in_any(snapshot, extras, client, id)
            .and_then(|session| session["title"].as_str())
            .map(str::to_owned),
    }
}

/// Like `find`, also considering live extra sessions outside the snapshot.
pub(crate) fn find_any<'a>(
    snapshot: &'a Value,
    extras: &'a [Value],
    id: &str,
) -> Option<&'a Value> {
    let mut found = snapshot["sessions"]
        .as_array()
        .into_iter()
        .flatten()
        .chain(extras.iter())
        .filter(|session| session["id"].as_str().is_some_and(|s| same_session(s, id)));
    let first = found.next()?;
    found
        .all(|other| other["source"] == first["source"] && other["id"] == first["id"])
        .then_some(first)
}

/// Like `find_in`, also considering live extra sessions outside the snapshot.
pub(crate) fn find_in_any<'a>(
    snapshot: &'a Value,
    extras: &'a [Value],
    client: &str,
    id: &str,
) -> Option<&'a Value> {
    find_in(snapshot, client, id).or_else(|| {
        extras.iter().find(|session| {
            session["source"] == client
                && session["id"].as_str().is_some_and(|s| same_session(s, id))
        })
    })
}

/// Personal Muse's one virtual main session, synthesized from the bridge
/// status file the external agent writes (`muse-hud-bridge/status.json`).
/// Present whenever the bridge has ever reported; heartbeat age decides
/// reachability in `listing`, so a stale row still shows as held rather
/// than silently vanishing. Absent entirely before the first report.
fn muse_extra(messaging: &Messaging, host: &Host<'_>) -> Option<Value> {
    if !agent_on(host.snapshot, "muse") || find_in(host.snapshot, "muse", "muse:xixi").is_some() {
        return None;
    }
    let status = delivery::muse_status(&messaging.clients.muse_bridge())?;
    let updated = status
        .updated_at_ms
        .and_then(chrono::DateTime::<chrono::Utc>::from_timestamp_millis)
        .map(|at| at.to_rfc3339());
    Some(json!({
        "id": "muse:xixi",
        "source": "muse",
        "title": status.title.filter(|t| !t.is_empty()).unwrap_or_else(|| "嘻嘻".into()), // l10n-ignore personal Muse default title
        "cwd": Value::Null,
        "project": Value::Null,
        "state": match status.state.as_deref() {
            Some("running") => "running",
            Some("waiting" | "waitingForApproval") => "waitingForApproval",
            _ => "idle",
        },
        "model": status.model,
        "parentId": Value::Null,
        "updatedAt": updated,
    }))
}
