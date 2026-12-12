//! Where a session stands in its family: the session that started it, from
//! within the Claude desktop app or through Agent HUD, and the session it is
//! a side chat of.
use super::*;

impl Presentation<'_> {
    pub(super) fn family(&self, session: &mut Value) {
        let source = session["source"].as_str().unwrap_or("").to_owned();
        let id = session["id"].as_str().unwrap_or("").to_owned();
        let claude = source == "claude";
        // The session that started this one from within the desktop app.
        if let Some(starter) = claude
            .then(|| self.claude_desktop.started_by.get(&id))
            .flatten()
        {
            session["startedBy"] = json!(starter);
        } else if let Some((starter_source, starter)) = crate::starters::of(&source, &id) {
            // Started by an agent through Agent HUD, which may be another
            // client's session than this one's.
            session["startedBy"] = json!(starter);
            session["startedBySource"] = json!(starter_source);
        }
        // The session this one is its owner's side chat of.
        if let Some(beside) = claude
            .then(|| self.claude_desktop.side_chats.get(&id))
            .flatten()
        {
            session["sideChatOf"] = json!(beside);
        }
    }
}
