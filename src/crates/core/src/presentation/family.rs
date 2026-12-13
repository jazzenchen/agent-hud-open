//! Where a session stands in its family: the session that started it, from
//! within its agent's app or through Agent HUD, and the session it is a side
//! chat of (`directory::came_from`).
use super::*;
use agent_hud_agents::sessions::Link;

impl Presentation<'_> {
    pub(super) fn family(&self, session: &mut Value) {
        let source = session["source"].as_str().unwrap_or("");
        let id = session["id"].as_str().unwrap_or("");
        let Some(above) = crate::directory::came_from(self.own_lists, source, id) else {
            return;
        };
        if above.link == Link::SideChat {
            session["sideChatOf"] = json!(above.id);
            return;
        }
        // Started by an agent through Agent HUD, which may be another
        // agent's session than this one's.
        if self.own_lists.above(source, id).is_none() {
            session["startedBySource"] = json!(above.source);
        }
        session["startedBy"] = json!(above.id);
    }
}
