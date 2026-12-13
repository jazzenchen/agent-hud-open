//! What Claude Code and its desktop app keep beside a session's log says of
//! the session: the running process that has it open, the app's tab, the
//! background job it is, and the Project it works for.
use super::{claude_processes, claude_project};
use crate::{claude_jobs, LogHead};
use agent_hud_agents::claude::{
    processes::ClaudeProcesses, project_origin::ClaudeProjectOrigin, transcript,
    transcript::ClaudeDesktopIndex,
};
use serde_json::{json, Value};

pub(crate) struct ClaudeSessions<'a> {
    pub(crate) app: &'a ClaudeDesktopIndex,
    pub(crate) jobs: &'a claude_jobs::ClaudeJobs,
    pub(crate) processes: &'a ClaudeProcesses,
    pub(crate) projects_supported: bool,
}

impl ClaudeSessions<'_> {
    /// The client a running process has the session open in, else the app
    /// whose tab it is kept in: a log says where its session was moved only
    /// once something is written there.
    pub fn kept_by(&self, id: &str) -> Option<&str> {
        self.processes
            .client(id)
            .or_else(|| match self.app.targets.get(id)?["kind"].as_str()? {
                "claude-desktop" => Some("claude-desktop"),
                "claude-cowork" => Some("local-agent"),
                _ => None,
            })
    }

    /// The app's tab, for a session that runs there (its entrypoint).
    pub fn way_back(&self, id: &str, client: Option<&str>) -> Option<Value> {
        let kind = transcript::desktop_kind(client)?;
        let tab = self.app.targets.get(id)?;
        (tab["kind"] == kind).then(|| tab.clone())
    }

    /// A background job's own hooks name the command line and no
    /// destination, which says nothing of where its session is. Until the
    /// desktop app took it in, returning to it moves it there; after that it
    /// returns to the desktop app's session, even before the desktop app wrote
    /// to its log. None for a session another client runs, which keeps what
    /// hooks decided.
    pub fn job_way_back(&self, id: &str) -> Option<Value> {
        let tab = self.app.targets.get(id).cloned();
        match self.jobs.place(id)? {
            claude_jobs::JobPlace::Elsewhere => None,
            claude_jobs::JobPlace::Desktop => {
                Some(tab.unwrap_or_else(|| json!({"kind":"claude-desktop","id":id})))
            }
            claude_jobs::JobPlace::Job(job) => Some(tab.unwrap_or(job)),
        }
    }

    /// The state its process gives a session, over what its log and hooks
    /// said; None leaves it.
    pub fn state(&self, log: &LogHead, state: &str) -> Option<&'static str> {
        claude_processes::state(self.processes, &log.id, log.live.last_event(), state)
    }

    /// The same on a rendered row, with the question a background job waits
    /// on where no request of it is here: it went to Claude Code's own
    /// prompt (the permission hook found no app, or was told to leave it),
    /// which only `claude attach <job>` shows, so a page can say what it
    /// asks and where to answer it.
    pub fn settle(&self, session: &mut Value) {
        claude_processes::settle(session, self.processes);
        let asked = session["liveFacts"]["requests"]
            .as_array()
            .is_some_and(|requests| !requests.is_empty());
        if session["state"] != "waiting" || asked || !session["liveFacts"].is_object() {
            return;
        }
        let asking = session["id"].as_str().and_then(|id| self.jobs.asking(id));
        if let Some(asking) = asking.cloned() {
            session["liveFacts"]["clientQuestion"] = asking;
        }
    }

    /// Shows a Project's worker as the conversation it works for.
    pub fn overlay_project(&self, session: &mut Value, origin: Option<&ClaudeProjectOrigin>) {
        if self.projects_supported {
            claude_project::overlay_worker(self.app, session, origin);
        }
    }
}
