//! A registered agent has no transcript. Keep its latest observation in
//! the same index as other hook-only sessions, and pass each transition
//! to the island tracker before a later report can replace it.
use super::*;
use crate::{AgentHudCore, StandardEvent};
use std::collections::BTreeMap;

fn text<'a>(value: &'a Value, field: &str) -> Option<&'a str> {
    value[field]
        .as_str()
        .filter(|s| !s.trim().is_empty() && !s.contains('\0'))
}

impl StandardEvent {
    pub fn custom_session(source: &str, input: &Value) -> Option<String> {
        let native = text(input, "session_id")?;
        if !source.starts_with("custom-")
            || native.len() > 256
            || native.chars().any(char::is_control)
            || !input["parent_id"].is_null()
            || !input["agent_id"].is_null()
        {
            return None;
        }
        Some(format!("{source}:{native}"))
    }

    /// Called by the local hook listener after resolving a registration.
    /// Never accept a caller's envelope, navigation target or transcript path.
    pub fn custom_report(source: &str, name: &str, input: &Value, at_ms: i64) -> Option<HookEvent> {
        let session_id = Self::custom_session(source, input)?;
        let outcome = Self::upstream_outcome(text(input, "type")?)?;
        let mut data = json!({"agentName":name,"outcome":outcome});
        for field in [
            "cwd",
            "turn_id",
            "title",
            "prompt",
            "message",
            "error",
            "trigger",
            "limited_until",
            "reason",
        ] {
            if let Some(s) = text(input, field) {
                data[field] = json!(s);
            }
        }
        if let Some(usage) = input["usage"].as_object() {
            let mut kept = json!({});
            if let Some(model) = usage.get("model").and_then(Value::as_str) {
                kept["model"] = json!(model);
            }
            for field in [
                "input_tokens",
                "output_tokens",
                "cached_tokens",
                "reasoning_tokens",
            ] {
                if let Some(n) = usage.get(field).and_then(Value::as_u64) {
                    kept[field] = json!(n);
                }
            }
            data["usage"] = kept;
        }
        Some(HookEvent {
            source: source.into(),
            session_id,
            at_ms,
            kind: "standard".into(),
            data,
        })
    }
}

impl HookEvidence {
    /// Use all retained observations, even when their sessions are outside
    /// the panel's current scope. Only accepted reports carry a timestamp.
    pub(crate) fn custom_report_times(&self) -> BTreeMap<&str, i64> {
        self.sessions
            .iter()
            .filter(|(source, _)| source.starts_with("custom-"))
            .filter_map(|(source, sessions)| {
                sessions
                    .values()
                    .filter_map(|session| session.observation.as_ref())
                    .map(|report| report.at_ms)
                    .max()
                    .map(|at| (source.as_str(), at))
            })
            .collect()
    }
}

impl AgentHudCore {
    pub(crate) fn observe_custom(&mut self, event: &HookEvent, now: i64) {
        if !event.source.starts_with("custom-") || !valid(event, now, DAY) {
            return;
        }
        let Some(outcome) = event.data["outcome"].as_str() else {
            return;
        };
        let slot = &mut self
            .hook_events
            .sessions
            .entry(event.source.clone())
            .or_default()
            .entry(event.session_id.clone())
            .or_default()
            .observation;
        if slot.as_ref().is_some_and(|old| old.at_ms > event.at_ms) {
            return;
        }
        let at = iso(event.at_ms);
        let data = &event.data;
        let mut row = slot.as_ref().map(|old| old.data.clone()).unwrap_or_else(|| json!({
            "id":event.session_id,"source":event.source,"title":data["agentName"],"state":"idle","model":"Unknown",
            "tokens":0,"cost":null,"contextPercent":null,"logPath":null,"parentId":null,
            "usageStatus":"unavailable","evidence":"completion-hook","liveFacts":{"requests":[]}
        }));
        row["agentName"] = data["agentName"].clone();
        row["updatedAt"] = at.clone();
        row["lastMessageAt"] = at.clone();
        for field in ["title", "cwd"] {
            if data[field].is_string() {
                row[field] = data[field].clone();
            }
        }
        if data["usage"]["model"].is_string() {
            row["model"] = data["usage"]["model"].clone();
        }
        let mut facts = row["liveFacts"].take();
        // An agent can report an outcome without first reporting a start.
        // Never carry a finished turn or a different turn's start into it.
        if outcome != "compacted"
            && (facts["endedAt"].is_string()
                || (data["turn_id"].is_string() && data["turn_id"] != facts["turnId"]))
        {
            facts = json!({"requests":[]});
        }
        facts["lastEventAt"] = at.clone();
        facts["observedAt"] = at.clone();
        match outcome {
            "created" => facts["createdAt"] = at,
            "compacted" => {
                facts["compactedAt"] = at;
                facts["trigger"] = data["trigger"].clone();
            }
            "waiting" => {
                row["state"] = json!("waiting");
                facts["attention"] = json!({"at":at,"message":data["message"]});
                if data["turn_id"].is_string() {
                    facts["turnId"] = data["turn_id"].clone();
                }
            }
            "started" => {
                row["state"] = json!("running");
                facts = json!({"turnId":data["turn_id"],"turnStartedAt":at,"prompt":data["prompt"],"observedAt":at,"lastEventAt":at,"requests":[]});
            }
            "completed" | "failed" | "limited" | "interrupted" | "closed" => {
                row["state"] = json!("idle");
                let turn = data
                    .get("turn_id")
                    .or_else(|| facts.get("turnId"))
                    .cloned()
                    .unwrap_or_default();
                let start = facts["turnStartedAt"].clone();
                let message = if outcome == "failed" {
                    &data["error"]
                } else {
                    &data["message"]
                };
                facts = json!({"turnId":turn,"turnStartedAt":start,"outcome":outcome,"endedAt":at,
                    "observedAt":at,"lastEventAt":at,"message":message,
                    "limitedUntil":data["limited_until"],"reason":data["reason"],"requests":[]});
                if let Some(usage) = data.get("usage") {
                    facts["usage"] = usage.clone();
                }
            }
            _ => return,
        }
        row["liveFacts"] = facts;
        *slot = Some(HookEvent {
            data: row.clone(),
            ..event.clone()
        });
        self.hook_events.revision = self.hook_events.revision.wrapping_add(1);
        self.island_events.record_custom(row);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn latest_custom_report_spans_sessions_and_expires_with_the_observation() {
        let dir = tempfile::tempdir().unwrap();
        let mut core = AgentHudCore::new(vec![], dir.path().into());
        let now = chrono::Utc::now().timestamp_millis();
        for (session, at) in [("a", now), ("b", now - 100), ("a", now - 200)] {
            let report = StandardEvent::custom_report(
                "custom-demo",
                "Demo",
                &json!({"type":"session.created","session_id":session}),
                at,
            )
            .unwrap();
            core.observe_custom(&report, now);
        }
        let snapshot = core.request("snapshot", json!({})).unwrap();
        assert_eq!(snapshot["customAgentReports"], json!({"custom-demo": now}));
        core.hook_events.ingest(&[], now + 30 * DAY);
        assert!(core.hook_events.custom_report_times().is_empty());
    }

    #[test]
    fn live_reports_keep_short_turns_and_use_the_registered_identity() {
        let dir = tempfile::tempdir().unwrap();
        let mut core = AgentHudCore::new(vec![], dir.path().into());
        let (tx, rx) = std::sync::mpsc::channel();
        core.on_standard_event(move |e| tx.send(e).unwrap());
        std::thread::sleep(std::time::Duration::from_millis(15));
        let now = chrono::Utc::now().timestamp_millis();
        let report = |v| StandardEvent::custom_report("custom-demo", "Demo", &v, now);
        for kind in [
            "quota.low",
            "session.taken_over",
            "session.message.delivered",
            "session.request.closed",
            "unknown",
        ] {
            assert!(report(json!({"type":kind,"session_id":"s"})).is_none());
        }
        let reports = [
            json!({"type":"session.created","session_id":"s","cwd":"/work","title":"Secret"}),
            json!({"type":"session.turn.started","session_id":"s","turn_id":"t","prompt":"secret"}),
            json!({"type":"session.waiting","session_id":"s","message":"hello"}),
            json!({"type":"session.context.compacted","session_id":"s","trigger":"manual"}),
            json!({"type":"session.turn.completed","session_id":"s","message":"answer","agent":{"id":"codex"},"usage":{"input_tokens":3,"private":"hidden"}}),
            json!({"type":"session.turn.failed","session_id":"s","turn_id":"t2","error":"private error"}),
            json!({"type":"session.turn.limited","session_id":"s","limited_until":"2027-01-02T03:04:05Z"}),
            json!({"type":"session.turn.interrupted","session_id":"s","turn_id":"t4"}),
            json!({"type":"session.ended","session_id":"s","reason":"agent"}),
        ];
        core.ingest_hook_events(reports.iter().map(|p| report(p.clone()).unwrap()).collect());
        let snapshot = core.request("snapshot", json!({})).unwrap();
        assert_eq!(snapshot["sessions"][0]["id"], "custom-demo:s");
        assert_eq!(snapshot["sessions"][0]["state"], "idle");
        core.request("snapshot", json!({})).unwrap();
        let events = rx.try_iter().collect::<Vec<_>>();
        let data = events.iter().map(|e| e.with_content()).collect::<Vec<_>>();
        assert_eq!(
            data.iter().map(|e| &e["type"]).collect::<Vec<_>>(),
            reports.iter().map(|e| &e["type"]).collect::<Vec<_>>(),
            "{data:#?}"
        );
        for event in &events {
            let row = event.metadata();
            assert_eq!(row["agent"], json!({"id":"custom-demo","name":"Demo"}));
            assert_eq!(row["native_session_id"], "s");
            assert_eq!(row["cwd"], "/work");
            assert!(
                row.get("prompt").is_none()
                    && row.get("message").is_none()
                    && row.get("title").is_none()
                    && row.get("error").is_none()
            );
        }
        assert_eq!(data[3]["trigger"], "manual");
        assert_eq!(data[4]["usage"], json!({"input_tokens":3}));
        assert_eq!(data[4]["message"], "answer");
        assert_eq!(data[5]["error"], "private error");
        assert_eq!(data[5]["turn_id"], "t2");
        assert!(data[6].get("turn_id").is_none());
        assert_eq!(data[6]["limited_until"], "2027-01-02T03:04:05Z");
        assert_eq!(data[8]["reason"], "agent");
    }
}
