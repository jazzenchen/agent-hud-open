//! The public projection of the same facts that drive island alerts.
//! Keep content separate until each subscriber's access has been checked.
use super::*;
use crate::requests::End;
use chrono::SecondsFormat;
use std::sync::Arc;

pub(super) type Sink = Arc<dyn Fn(StandardEvent) + Send + Sync>;

impl AgentHudCore {
    /// Register the host dispatcher before collecting sessions. It runs inline
    /// and should enqueue work, never run a plugin while holding the core.
    pub fn on_standard_event(&mut self, dispatch: impl Fn(StandardEvent) + Send + Sync + 'static) {
        let sink: Sink = Arc::new(dispatch);
        self.requests.observe(Some(&sink));
        self.island_events.standard = Some(sink);
    }

    /// Stop projecting committed turns when the last desktop plugin leaves.
    pub fn clear_standard_event_sink(&mut self) {
        self.requests.observe(None);
        self.island_events.standard = None;
        self.island_events.pending.clear();
    }
}

pub struct StandardEvent {
    metadata: Value,
    content: Option<(&'static str, Value)>,
}

const SESSION_TYPES: &[(&str, &str)] = &[
    ("created", "session.created"),
    ("started", "session.turn.started"),
    ("completed", "session.turn.completed"),
    ("failed", "session.turn.failed"),
    ("interrupted", "session.turn.interrupted"),
    ("limited", "session.turn.limited"),
    ("waiting", "session.waiting"),
    ("compacted", "session.context.compacted"),
    ("closed", "session.ended"),
];
const QUOTA_TYPES: &[(&str, &str)] = &[
    ("quota-reset", "quota.reset"),
    ("quota-exhaustion", "quota.low"),
];

/// Confirmed actions by Agent HUD. These have no transcript turn or request id.
#[derive(Clone, Copy)]
pub enum SessionAction {
    TakenOver,
    Returned,
    Archived,
}

impl SessionAction {
    fn name(self) -> &'static str {
        match self {
            Self::TakenOver => "session.taken_over",
            Self::Returned => "session.returned",
            Self::Archived => "session.archived",
        }
    }
}

const OPENED: &str = "session.request.opened";
const CLOSED: &str = "session.request.closed";
const SENDING: &str = "session.message.sending";
const DELIVERED: &str = "session.message.delivered";
const FAILED: &str = "session.message.failed";

/// A receipt supplies the transport. Only a submission may carry words.
pub enum MessagePhase<'a> {
    Sending {
        text: &'a str,
    },
    Delivered {
        turn: Option<&'a str>,
        channel: Option<agent_hud_agents::brand::Means>,
    },
    Failed {
        code: &'a str,
        channel: Option<agent_hud_agents::brand::Means>,
    },
}

fn identify(event: &mut Value, source: &str, id: &str) {
    let native = id.strip_prefix(&format!("{source}:")).unwrap_or(id);
    event["session_id"] = json!(format!("{source}:{native}"));
    event["native_session_id"] = json!(native);
}

impl StandardEvent {
    pub(crate) fn upstream_outcome(kind: &str) -> Option<&'static str> {
        SESSION_TYPES
            .iter()
            .find(|(_, name)| *name == kind)
            .map(|(outcome, _)| *outcome)
    }

    pub fn session_action(action: SessionAction, source: &str, session: &str) -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        // A session can be released and taken again within one clock tick.
        static SEQUENCE: AtomicU64 = AtomicU64::new(0);
        let now = Utc::now();
        let key = json!([
            source,
            session,
            now,
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ])
        .to_string();
        let mut metadata = envelope(action.name(), &key, now.timestamp_millis(), source);
        identify(&mut metadata, source, session);
        Self {
            metadata,
            content: None,
        }
    }

    pub(crate) fn request(
        view: &Value,
        created: i64,
        at: i64,
        end: Option<End<'_>>,
    ) -> Option<Self> {
        let source = view["source"].as_str()?;
        let id = view["id"].as_str()?;
        let key = json!([source, id, created]).to_string();
        let mut metadata = envelope(
            if end.is_some() { CLOSED } else { OPENED },
            &key,
            at,
            source,
        );
        if source.starts_with("custom-") && view["vendor"].is_string() {
            metadata["agent"]["name"] = view["vendor"].clone();
        }
        metadata["request_id"] = json!(id);
        metadata["kind"] = json!(view["kind"].as_str().unwrap_or("permission"));
        if let Some(session) = view["sessionId"].as_str().filter(|s| !s.is_empty()) {
            identify(&mut metadata, source, session);
        }
        for (from, to) in [("toolName", "tool"), ("turnId", "turn_id")] {
            if let Some(value) = view[from].as_str().filter(|s| !s.is_empty()) {
                metadata[to] = json!(value);
            }
        }
        let content = if let Some(end) = end {
            metadata["reason"] = json!(match end {
                End::Answered { by, decision } => {
                    metadata["answered_by"] = json!(by);
                    metadata["decision"] = json!(decision);
                    "answered"
                }
                End::Timeout => {
                    metadata["answered_by"] = json!("timeout");
                    "timeout"
                }
                End::Settled => "settled",
                End::Cancelled => "cancelled",
                End::Disconnected => "disconnected",
                End::Cleared => "cleared",
            });
            None
        } else {
            // Expose display content only. Native adapters may attach private routing data.
            let mut request = json!({});
            for field in [
                "title",
                "summary",
                "detail",
                "input",
                "cwd",
                "path",
                "removed",
                "added",
                "questions",
                "plan",
            ] {
                if !view[field].is_null() {
                    request[field] = view[field].clone();
                }
            }
            Some(("request", request))
        };
        Some(Self { metadata, content })
    }

    /// A start may have no session id yet. The message and request ids
    /// remain available before a client assigns the session.
    pub fn message(
        source: &str,
        session: Option<&str>,
        message_id: &str,
        request_id: &str,
        by: agent_hud_agents::access::By,
        phase: MessagePhase<'_>,
    ) -> Self {
        let (kind, channel, content) = match phase {
            MessagePhase::Sending { text } => (SENDING, None, Some(("text", json!(text)))),
            MessagePhase::Delivered { channel, .. } => (DELIVERED, channel, None),
            MessagePhase::Failed { channel, .. } => (FAILED, channel, None),
        };
        let key = json!([source, message_id, request_id]).to_string();
        let mut metadata = envelope(kind, &key, Utc::now().timestamp_millis(), source);
        if let Some(id) = session.filter(|v| !v.is_empty()) {
            identify(&mut metadata, source, id);
        }
        metadata["message_id"] = json!(message_id);
        metadata["request_id"] = json!(request_id);
        metadata["from"] = json!(by);
        if let Some(channel) = channel {
            metadata["channel"] = json!(channel);
        }
        match phase {
            MessagePhase::Delivered {
                turn: Some(turn), ..
            } => metadata["turn_id"] = json!(turn),
            MessagePhase::Failed { code, .. } => metadata["code"] = json!(code),
            _ => {}
        }
        Self { metadata, content }
    }

    pub fn types() -> impl Iterator<Item = &'static str> {
        SESSION_TYPES
            .iter()
            .chain(QUOTA_TYPES)
            .map(|&(_, name)| name)
            .chain([OPENED, CLOSED, SENDING, DELIVERED, FAILED])
            .chain(
                [
                    SessionAction::TakenOver,
                    SessionAction::Returned,
                    SessionAction::Archived,
                ]
                .map(SessionAction::name),
            )
    }

    /// The default plugin view contains no conversation content.
    pub fn metadata(&self) -> &Value {
        &self.metadata
    }

    pub fn with_content(&self) -> Value {
        let mut event = self.metadata.clone();
        if let Some((field, value)) = &self.content {
            event[*field] = value.clone();
        }
        event
    }
}

fn envelope(kind: &str, key: &str, at: i64, source: &str) -> Value {
    let time = DateTime::<Utc>::from_timestamp_millis(at)
        .expect("parsed event date")
        .to_rfc3339_opts(SecondsFormat::Millis, true);
    let name = by_id(source).map_or(source, |agent| agent.name);
    json!({
        "version": 1, "type": kind, "time": time,
        "event_id": format!("evt_{}", metering::event_key(&format!("{kind}:{key}"))),
        "agent": {"id":source, "name":name}
    })
}

pub(super) fn session(sink: &Sink, key: &str, at: i64, row: &Value, outcome: &str) {
    let source = row["source"].as_str().unwrap();
    let id = row["id"].as_str().unwrap();
    let facts = &row["liveFacts"];
    let Some(&(_, kind)) = SESSION_TYPES.iter().find(|(key, _)| *key == outcome) else {
        return;
    };
    let mut event = envelope(kind, key, at, source);
    identify(&mut event, source, id);
    if let Some(name) = row["agentName"].as_str() {
        event["agent"]["name"] = json!(name);
    }
    if outcome == "compacted" && matches!(facts["trigger"].as_str(), Some("manual" | "auto")) {
        event["trigger"] = facts["trigger"].clone();
    }
    if let Some(client) = row["client"]
        .as_str()
        .or_else(|| split::name_of(row["clientId"].as_str()?))
    {
        event["agent"]["client"] = json!(client);
    }
    if let Some(cwd) = row["cwd"].as_str() {
        event["cwd"] = json!(cwd);
    }
    if !matches!(outcome, "created" | "closed") && facts["turnId"].is_string() {
        event["turn_id"] = facts["turnId"].clone();
    }
    if outcome == "closed" {
        event["reason"] = match facts["reason"].as_str() {
            Some("agent" | "deleted") => facts["reason"].clone(),
            _ => json!("closed"),
        };
    }
    if matches!(outcome, "completed" | "failed" | "limited" | "interrupted") {
        if let Some(usage) = facts.get("usage") {
            event["usage"] = usage.clone();
        } else if let Some(model) = row["model"]
            .as_str()
            .filter(|s| !s.is_empty() && *s != "Unknown")
        {
            event["usage"] = json!({"model":model});
        }
    }
    if outcome == "limited" && facts["limitedUntil"].is_string() {
        event["limited_until"] = facts["limitedUntil"].clone();
    }
    let content = match outcome {
        "created" => Some(("title", &row["title"])),
        "started" => Some(("prompt", &facts["prompt"])),
        "completed" => Some(("message", &facts["message"])),
        "failed" => Some(("error", &facts["message"])),
        "waiting" => Some(("message", &facts["attention"]["message"])),
        _ => None,
    }
    .and_then(|(field, value)| value.as_str().map(|s| (field, json!(s))));
    sink(StandardEvent {
        metadata: event,
        content,
    });
}

pub(super) fn quota(sink: &Sink, key: &str, row: &Value) {
    let Some(&(_, kind)) = QUOTA_TYPES.iter().find(|(key, _)| row["kind"] == *key) else {
        return;
    };
    let Some(at) = date(&row["at"]) else { return };
    let Some(source) = row["source"].as_str() else {
        return;
    };
    let mut event = envelope(kind, key, at, source);
    event["quota"] = json!({"id":row["quotaId"], "used_percent":row["usedPercent"]});
    if row["resetAt"].is_string() {
        event["quota"]["reset_at"] = row["resetAt"].clone();
    }
    sink(StandardEvent {
        metadata: event,
        content: None,
    });
}

impl Tracker {
    pub(crate) fn record_custom(&mut self, row: Value) {
        if self.subscribed() {
            self.pending.push(row);
        }
    }

    pub(crate) fn archived(&self, source: &str, session: &str) {
        if let Some(sink) = &self.standard {
            sink(StandardEvent::session_action(
                SessionAction::Archived,
                source,
                session,
            ));
        }
    }

    pub(crate) fn subscribed(&self) -> bool {
        self.standard.is_some()
    }

    /// Only fresh, committed reads enter the tracker. Catch-up for a separate
    /// conversation store never replays a command. No second transcript read.
    pub(crate) fn record_turns(
        &mut self,
        log: &Log,
        facts: &[conversation_feed::Fact],
        db: Option<&Connection>,
    ) {
        use conversation_feed::{Fact, Kind, Role};
        if !self.subscribed()
            || log.live.parent_id.is_some()
            || log.live.is_internal
            || log.live.is_subagent
        {
            return;
        }
        if let Some(at) = log.live.started_at.filter(|&at| at > self.started) {
            let mut row = json!({"source":log.source,"id":log.id,"cwd":log.cwd,"title":log.title(),"liveFacts":{"createdAt":iso(at)}});
            crate::client_switches::name_client(&mut row, &log.source, log.client.as_deref());
            self.pending.push(row);
        }
        // A pre-compaction hook announces intent. Only a transcript
        // boundary confirms that the compaction actually happened.
        for mark in &log.meter_marks {
            if mark.kind == agent_hud_agents::transcript::metering::MarkKind::Compaction
                && mark.at > self.started
            {
                let mut row = json!({"source":log.source,"id":log.id,"cwd":log.cwd,"liveFacts":{"compactedAt":iso(mark.at)}});
                crate::client_switches::name_client(&mut row, &log.source, log.client.as_deref());
                self.pending.push(row);
            }
        }
        let mut message = None;
        for fact in facts {
            let (turn, at, start) = match fact {
                Fact::TurnStarted {
                    turn,
                    at_ms: Some(at),
                    ..
                } => {
                    message = None;
                    (turn, *at, true)
                }
                Fact::Item(item) if item.role == Role::Assistant && item.kind == Kind::Text => {
                    message = Some(item);
                    continue;
                }
                Fact::TurnEnded {
                    turn,
                    at_ms: Some(at),
                    ..
                } => (turn, *at, false),
                _ => continue,
            };
            if at <= self.started {
                continue;
            }
            let live = log
                .live
                .turns
                .iter()
                .rev()
                .find(|t| t.id.as_ref() == Some(turn));
            let mut data = json!({"turnId":turn});
            if let Fact::TurnStarted { prompt, .. } = fact {
                data["turnStartedAt"] = iso(at);
                data["prompt"] = json!(prompt);
            } else if let Fact::TurnEnded { outcome, .. } = fact {
                data["endedAt"] = iso(at);
                data["outcome"] = json!(outcome);
                data["message"] =
                    json!(live.and_then(|t| t.message.as_deref()).or_else(|| message
                        .filter(|item| item.turn.as_ref() == Some(turn))
                        .map(|item| item.text.as_str())));
                if let Some(until) = live.and_then(|t| t.limited_until) {
                    data["limitedUntil"] = iso(until);
                }
                if let (Some(db), Some(from)) = (db, live.and_then(|t| t.started)) {
                    let paths = [log.path.to_string_lossy().into_owned()];
                    if let Ok(calls) =
                        metering::query_events_between(db, &paths, from, at.saturating_add(1))
                    {
                        if let Some(last) = calls.last() {
                            let mut usage = Usage::default();
                            for call in &calls {
                                usage.add(call.usage);
                            }
                            data["usage"] = json!({"model":last.model,"input_tokens":usage.input,
                                "output_tokens":usage.output,"cached_tokens":usage.read,"reasoning_tokens":usage.reasoning});
                        }
                    }
                }
            }
            let mut row = json!({"source":log.source,"id":log.id,"cwd":log.cwd,"liveFacts":data});
            if !start
                && log
                    .live
                    .turns
                    .back()
                    .is_some_and(|t| t.id.as_ref() == Some(turn))
            {
                row["model"] = json!(log.model);
            }
            crate::client_switches::name_client(&mut row, &log.source, log.client.as_deref());
            self.pending.push(row);
        }
    }
}
