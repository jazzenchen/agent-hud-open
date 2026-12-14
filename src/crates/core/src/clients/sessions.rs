//! What the clients keep beside a session's log says of it, by the
//! session's agent: the one place in the session rows that goes by an
//! agent's name. Each answer is its own client's (`claude_session`); a
//! session of another agent has none, and its log and hooks stand.
use super::claude_session::ClaudeSessions;
use crate::{naming::surfaces, AgentHudCore, LogHead};
use agent_hud_agents::{
    antigravity::{self, acp},
    claude::{project_origin::ClaudeProjectOrigin, transcript},
    codex,
    naming::clients,
};
use serde_json::{json, Value};
use std::path::Path;

pub(crate) struct ClientSessions<'a> {
    claude: ClaudeSessions<'a>,
}

impl AgentHudCore {
    pub(crate) fn client_sessions(&self) -> ClientSessions<'_> {
        ClientSessions {
            claude: ClaudeSessions {
                app: &self.own_lists.claude,
                jobs: &self.claude_desktop.jobs,
                processes: &self.claude_desktop.processes,
                projects_supported: self.claude_projects_supported,
            },
        }
    }
}

const CLAUDE: &str = agent_hud_agents::claude::AGENT.id;

impl ClientSessions<'_> {
    /// Who has the session, where its client says: the program that has it
    /// open now, else where it is kept for the person to go on with it.
    /// Antigravity's conversations in Agent HUD's own folder, at `log`, are
    /// run by Agent HUD alone.
    pub fn kept_by(&self, source: &str, id: &str, log: Option<&Path>) -> Option<surfaces::Surface> {
        if source == CLAUDE {
            let client = self.claude.kept_by(id)?;
            return Some(surfaces::from_log(source, Some(client), None));
        }
        (source == antigravity::AGENT.id && log.is_some_and(acp::keeps))
            .then(|| surfaces::Surface::new(surfaces::Category::Desktop, surfaces::AGENT_HUD))
    }

    /// The way back the log itself gives, before a hook's origin is laid
    /// over it: the Claude app's tab, or Codex Desktop's thread, which opens
    /// there without hooks (agent-hud-native-open
    /// ClaudeCodeProvider.navigationTarget, CodexTranscript).
    pub fn way_back(&self, session: &Value) -> Option<Value> {
        let id = session["id"].as_str()?;
        let client = session["client"].as_str();
        if session["source"] == CLAUDE {
            return self.claude.way_back(id, client);
        }
        (session["source"] == codex::AGENT.id && client == Some("Codex Desktop"))
            .then(|| thread(id))
            .flatten()
    }

    /// The way back once hooks have had their word and left none: a Claude
    /// Code background job's, or the Codex app for another app-server
    /// client's thread (a wrapper's own originator), which the app lists
    /// too. Its app-server runs outside Codex Desktop, so a hook origin has
    /// cleared the way back.
    pub fn way_back_after_hooks(&self, session: &Value) -> Option<Value> {
        let id = session["id"].as_str()?;
        if session["source"] == CLAUDE {
            return self.claude.job_way_back(id);
        }
        (session["source"] == codex::AGENT.id
            && clients::codex_other_client(session["client"].as_str()))
        .then(|| thread(id))
        .flatten()
    }

    /// The state the client's own processes give the session whose log and
    /// hooks said `state`; None leaves it.
    pub fn state(&self, log: &LogHead, state: &str) -> Option<&'static str> {
        (log.source == CLAUDE)
            .then(|| self.claude.state(log, state))
            .flatten()
    }

    /// Settles a rendered row last, over whatever the evidence said.
    pub fn settle(&self, session: &mut Value) {
        if session["source"] == CLAUDE {
            self.claude.settle(session);
        }
    }

    pub fn overlay_project(&self, session: &mut Value, origin: Option<&ClaudeProjectOrigin>) {
        self.claude.overlay_project(session, origin);
    }
}

fn thread(id: &str) -> Option<Value> {
    transcript::uuid(id).then(|| json!({"kind":"codex-thread","id":id}))
}
