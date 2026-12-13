//! What brings a session put away back by itself: a turn or a message since,
//! a question or approval it waits on, or its restoring in its own client.
use super::{Doing, InClient, Key, Put};
use crate::{directory::told, metering, AgentHudCore, LogHead};
use agent_hud_agents::sessions::{OwnLists, There};
use serde_json::Value;
use std::collections::HashMap;

impl AgentHudCore {
    /// Brings back every session something new came into, for this pass's
    /// lists. The projection these are drawn from is prepared on return.
    pub(crate) fn bring_back_news(&mut self) {
        self.ensure_usage_projection();
        if self.archive.away().next().is_none() {
            return;
        }
        let attention = self.requests.session_attention();
        let earlier = self.usage_projection.as_ref().map(|kept| &kept.earlier);
        let mut heads = HashMap::<(&str, &str), &LogHead>::new();
        for head in self.selected() {
            if !head.gone
                && self.archive.is_away(&head.source, &head.id)
                && !earlier.is_some_and(|earlier| earlier.contains_key(&head.path))
            {
                heads.insert((&head.source, &head.id), head);
            }
        }
        let news = |put: &Put, head: Option<&LogHead>| {
            let asks = attention.get(&put.source);
            let asked = asks
                .and_then(|sessions| sessions.get(&put.id))
                .is_some_and(|asks| asks.iter().any(|ask| later(&ask["at"], put.at_ms)));
            asked || head.is_some_and(|head| said_since(head, put))
        };
        let (mut seen, mut restored, mut back) = (Vec::new(), Vec::new(), Vec::new());
        for put in self.archive.away() {
            let key: Key = (put.source.clone(), put.id.clone());
            let head = heads.get(&(put.source.as_str(), put.id.as_str())).copied();
            let there = head.is_some_and(|head| archived_there(&self.own_lists, head));
            if put.client == InClient::Archived && put.seen && head.is_some() && !there {
                restored.push(key);
            } else if news(put, head) {
                back.push(key);
            } else if there {
                seen.push(key);
            }
        }
        self.archive.saw(&seen);
        let mut came = false;
        if !restored.is_empty() {
            came |= self.archive.forget(&restored).is_ok();
        }
        if !back.is_empty() {
            came |= self.archive.bring_back(&back).is_ok();
        }
        if came {
            self.usage_projection = None;
            self.ensure_usage_projection();
        }
    }
}

fn later(time: &Value, at: i64) -> bool {
    time.as_str()
        .and_then(metering::date_ms)
        .is_some_and(|time| time > at)
}

/// Whether the session's own client says it has it archived.
fn archived_there(own: &OwnLists, head: &LogHead) -> bool {
    matches!(told(own, head), There::Archived(_))
}

/// Whether `head`'s log tells something new since `put`.
fn said_since(head: &LogHead, put: &Put) -> bool {
    let at = put.at_ms;
    let since = |time: Option<i64>| time.is_some_and(|time| time > at);
    if since(head.prompted.at) || head.live.asked_since(at) {
        return true;
    }
    let turn = head.live.turns.back();
    if turn.is_some_and(|turn| since(turn.started)) {
        return true;
    }
    match put.doing {
        Doing::Idle => since(head.last_message_at()),
        Doing::Working => turn.is_some_and(|turn| !turn.running && turn.observed > at),
        Doing::Asking => false,
    }
}
