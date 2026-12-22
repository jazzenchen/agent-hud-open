//! The messages that wait for the person, as the HUD's bubble asks for them,
//! clicks on them and hears of them.
use super::{deliver, AgentMessages};
use crate::activity;
use agent_hud_messaging::{not_taken, HeldStep, Host, Messaging};
use agent_hud_runtime::delivery::SessionTarget;
use serde_json::Value;
use std::sync::{atomic::Ordering, PoisonError};

impl AgentMessages {
    /// What waits for the person, after their click (a message's id and what
    /// to do with it), if any. Words that go are handed over with the
    /// messages' lock let go, as a call's are, and so is a session taken over
    /// (`take`).
    pub(crate) fn held(
        &self,
        click: Option<(&str, &str)>,
        take: &dyn Fn(&SessionTarget) -> bool,
    ) -> Result<Value, String> {
        let snapshot = self.snapshot()?;
        let query = self.query();
        let host = Host {
            snapshot: &snapshot,
            query: &query,
            conversations: self.conversations.as_deref(),
        };
        let now = chrono::Utc::now().timestamp_millis();
        let mut messaging = self.lock();
        if let Some((id, action)) = click {
            loop {
                match messaging.held_act(id, action, &host, now) {
                    Ok(HeldStep::Done) => break,
                    Ok(HeldStep::Wait) => {
                        messaging = self
                            .delivered
                            .wait(messaging)
                            .unwrap_or_else(PoisonError::into_inner);
                    }
                    Ok(HeldStep::Take(session)) => {
                        drop(messaging);
                        let taken = take(&session);
                        messaging = self.lock();
                        if !taken {
                            self.tell_held(&mut messaging, &host);
                            return Err(not_taken(&snapshot));
                        }
                        break;
                    }
                    Ok(HeldStep::Deliver(pending)) => {
                        drop(messaging);
                        let delivered = deliver(&pending, now);
                        messaging = self.lock();
                        let result = messaging.finish(*pending, delivered);
                        self.delivered.notify_all();
                        if let Err(reason) = result {
                            self.tell_held(&mut messaging, &host);
                            return Err(reason);
                        }
                        break;
                    }
                    Err(reason) => {
                        self.tell_held(&mut messaging, &host);
                        return Err(reason);
                    }
                }
            }
        }
        self.tell_held(&mut messaging, &host);
        Ok(messaging.held_view(&host))
    }

    /// Tells every HUD what waits for the person, when that changed.
    pub(super) fn tell_held(&self, messaging: &mut Messaging, host: &Host<'_>) {
        let now = messaging.held_revision();
        if self.held_heard.swap(now, Ordering::SeqCst) != now {
            let view = messaging.held_view(host);
            activity::publish(&self.app, "hud:held", &view);
        }
    }
}
