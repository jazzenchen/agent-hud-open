//! Record transitions in queue order. Invoke the host outside the request
//! lock, including when a subscriber reads the cards during notification.
use super::*;
use crate::StandardEvent;
use std::sync::Weak;

type Sink = dyn Fn(StandardEvent) + Send + Sync;

#[derive(Default)]
pub(super) struct Events {
    sink: Option<Weak<Sink>>,
    queue: VecDeque<StandardEvent>,
    dispatching: bool,
}

pub(crate) enum End<'a> {
    Answered { by: &'static str, decision: &'a str },
    Timeout,
    Cancelled,
    Settled,
    Disconnected,
    Cleared,
}

impl Requests {
    pub(crate) fn observe(&self, sink: Option<&Arc<Sink>>) {
        let mut state = self.0.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.events.queue.clear();
        state.events.sink = sink.map(Arc::downgrade);
    }

    pub(super) fn dispatch_events(&self) {
        let mut state = self.0.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.events.dispatching || state.events.queue.is_empty() {
            return;
        }
        state.events.dispatching = true;
        while let Some(event) = state.events.queue.pop_front() {
            if let Some(sink) = state.events.sink.as_ref().and_then(Weak::upgrade) {
                drop(state);
                sink(event);
                state = self.0.state.lock().unwrap_or_else(PoisonError::into_inner);
            }
        }
        state.events.dispatching = false;
    }
}

impl State {
    pub(super) fn open(&mut self, item: Pending) {
        self.events.record(&item, item.created_ms, None);
        self.pending.push_back(item);
        self.revision = self.revision.wrapping_add(1);
    }
}

impl Events {
    pub(super) fn record(&mut self, item: &Pending, at: i64, end: Option<End<'_>>) {
        if self.sink.is_none()
            || matches!(&item.content,Content::Native(v) if v["answered"] == true)
        {
            return;
        }
        let mut view = item.view();
        if let Content::Hook(req) = &item.content {
            view["turnId"] = serde_json::json!(req.turn_id);
        }
        if let Some(event) = StandardEvent::request(&view, item.created_ms, at, end) {
            self.queue.push_back(event);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn observe(requests: &Requests) -> (Arc<Sink>, mpsc::Receiver<StandardEvent>) {
        let (tx, rx) = mpsc::channel();
        let reader = requests.clone();
        let sink: Arc<Sink> = Arc::new(move |event| {
            // Reading the request queue from a notification must not deadlock.
            let _ = reader.revision();
            tx.send(event).unwrap();
        });
        requests.observe(Some(&sink));
        (sink, rx)
    }

    #[test]
    fn hook_closes_only_after_a_valid_decision_and_keeps_words_private() {
        let requests = Requests::default();
        let (_sink, rx) = observe(&requests);
        let req = agent_hud_agents::parse_request(
            "claude",
            &json!({
                "session_id":"s","cwd":"/w","hook_event_name":"PermissionRequest",
                "tool_name":"Bash","tool_input":{"command":"echo secret"}
            }),
        )
        .unwrap()
        .unwrap();
        let ticket = requests.register(req, 10);
        let opened = rx.try_recv().unwrap();
        let data = opened.metadata();
        assert_eq!(data["type"], "session.request.opened");
        assert_eq!(data["session_id"], "claude:s");
        assert_eq!(data["kind"], "permission");
        assert_eq!(data["tool"], "Bash");
        assert_eq!(data["request_id"], ticket.id);
        assert!(data.get("request").is_none());
        assert!(!data.to_string().contains("secret"));
        assert!(opened.with_content()["request"]
            .to_string()
            .contains("secret"));
        assert!(requests
            .answer(&ticket.id, &json!({"kind":"approve_plan"}), 11)
            .is_err());
        assert!(rx.try_recv().is_err());
        requests
            .answer(
                &ticket.id,
                &json!({"kind":"deny","message":"private reply"}),
                12,
            )
            .unwrap();
        assert!(ticket.response.try_recv().unwrap().is_some());
        requests.cancel(&ticket.id);
        let closed = rx.try_recv().unwrap().with_content();
        assert_eq!(closed["type"], "session.request.closed");
        assert_eq!(closed["request_id"], ticket.id);
        assert_ne!(closed["event_id"], data["event_id"]);
        assert_eq!(closed["answered_by"], "hud");
        assert_eq!(closed["decision"], "deny");
        assert!(!closed.to_string().contains("private reply"));
        assert!(closed.get("request").is_none());
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn refreshing_or_removing_a_retained_card_does_not_repeat_events() {
        let requests = Requests::default();
        let (_sink, rx) = observe(&requests);
        let mut card = json!({"source":"claude","sessionId":"s","kind":"plan","stays":true,"plan":"secret","internal":"routing"});
        let ticket = requests
            .register_native("n".into(), card.clone(), 1)
            .unwrap();
        assert!(requests
            .register_native("n".into(), card.clone(), 2)
            .is_none());
        card["plan"] = json!("changed");
        requests.refresh_native("n", card);
        requests
            .answer("n", &json!({"kind":"approve_plan"}), 3)
            .unwrap();
        assert!(ticket.response.try_recv().unwrap().is_some());
        requests.settle_native("n");
        let open = rx.try_recv().unwrap().with_content();
        assert_eq!(open["request"]["plan"], "secret");
        assert!(open["request"].get("internal").is_none());
        assert_eq!(
            rx.try_recv().unwrap().metadata()["decision"],
            "approve_plan"
        );
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn waiting_ends_without_inventing_a_decision() {
        let requests = Requests::default();
        let (_sink, rx) = observe(&requests);
        requests.set_hold_ms(10);
        for (i, reason) in ["timeout", "settled", "cancelled", "cleared", "disconnected"]
            .into_iter()
            .enumerate()
        {
            let id = i.to_string();
            let ticket = requests
                .register_native_held(
                    id.clone(),
                    json!({"source":"claude","sessionId":"s","kind":"question"}),
                    1,
                )
                .unwrap();
            assert_eq!(rx.try_recv().unwrap().metadata()["kind"], "question");
            match reason {
                "timeout" => requests.expire(11),
                "settled" => requests.settle_native(&id),
                "cancelled" => requests.cancel(&id),
                "cleared" => requests.clear(),
                _ => {
                    drop(ticket);
                    assert!(requests.answer(&id, &json!({"kind":"leave"}), 2).is_err());
                }
            }
            requests.clear();
            let closed = rx.try_recv().unwrap();
            assert_eq!(closed.metadata()["reason"], reason);
            assert!(closed.metadata().get("decision").is_none());
            assert!(rx.try_recv().is_err());
        }
    }

    #[test]
    fn automatic_approval_never_opens_a_waiting_request() {
        let requests = Requests::default();
        let (_sink, rx) = observe(&requests);
        requests.apply_settings(&json!({"autoApprove":true}));
        let ticket = requests
            .register_native(
                "a".into(),
                json!({"source":"claude","kind":"permission"}),
                1,
            )
            .unwrap();
        assert_eq!(
            ticket.response.try_recv().unwrap().unwrap()["kind"],
            "allow"
        );
        assert!(rx.try_recv().is_err());
    }
}
