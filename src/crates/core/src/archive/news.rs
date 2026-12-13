//! What ends Agent HUD's own keeping of an archived session: its agent has it
//! archived by now, or something new came into it, a turn or a message since
//! or a question or approval it waits on.
use super::{Doing, Key, Put, ANSWERED_MS};
use crate::{directory::told, metering, AgentHudCore, LogHead};
use agent_hud_agents::sessions::There;
use serde_json::Value;
use std::collections::HashMap;

impl AgentHudCore {
    /// Looks over what is kept, for this pass's lists. The projection these
    /// are drawn from is prepared on return.
    pub(crate) fn review_archive(&mut self, now: i64) {
        self.ensure_usage_projection();
        if self.archive.rows.is_empty() && self.archive.answered.is_empty() {
            return;
        }
        let attention = self.requests.session_attention();
        let earlier = self.usage_projection.as_ref().map(|kept| &kept.earlier);
        let mut heads = HashMap::<(&str, &str), &LogHead>::new();
        for head in self.selected() {
            if !head.gone
                && (self.archive.kept(head).is_some() || self.archive.answer(head).is_some())
                && !earlier.is_some_and(|earlier| earlier.contains_key(&head.path))
            {
                heads.insert((&head.source, &head.id), head);
            }
        }
        let there = |head: &LogHead| matches!(told(&self.own_lists, head), There::Archived(_));
        // An agent's answer stands until the agent's own word is the same.
        let answered = &self.archive.answered;
        let said = answered.iter().filter(|((source, id), (archived, at))| {
            let head = heads.get(&(source.as_str(), id.as_str()));
            head.is_some_and(|head| there(head) == *archived) || now - at >= ANSWERED_MS
        });
        let said = said.map(|(key, _)| key.clone()).collect::<Vec<Key>>();
        let over = |put: &Put| {
            let asks = attention.get(&put.source);
            let asked = asks
                .and_then(|sessions| sessions.get(&put.id))
                .is_some_and(|asks| asks.iter().any(|ask| later(&ask["at"], put.at_ms)));
            let head = heads.get(&(put.source.as_str(), put.id.as_str()));
            asked || head.is_some_and(|head| there(head) || said_since(head, put))
        };
        let over = self.archive.rows.values().filter(|put| over(put));
        let over = over.map(Put::key).collect::<Vec<Key>>();
        if said.is_empty() && over.is_empty() {
            return;
        }
        self.archive.answered.retain(|key, _| !said.contains(key));
        // Those that cannot be saved stay kept, and are looked at again.
        if over.is_empty() || self.archive.forget(&over).is_ok() {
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
