//! Stopping turns, and what the app is told beside its orders' replies.
use super::{Agents, Job};
use crate::{
    events::Reply,
    wire::{AcpError, AgentAbout, AgentCommand, Event, TurnEnd},
};
use std::{path::PathBuf, sync::Arc};

impl Agents {
    /// Tells the app what an agent's server said of itself.
    pub fn tell_about(&self, client: &str, about: AgentAbout) {
        self.events.tell(&Event::Agent {
            client: client.to_owned(),
            about,
        });
    }

    /// Tells the app how a turn Agent HUD sent ended.
    pub fn tell_end(&self, client: &str, session: &str, end: TurnEnd) {
        self.events.tell(&Event::Ended {
            client: client.to_owned(),
            session: session.to_owned(),
            end,
        });
    }

    /// Stops the turn a run that is over left in `session`. Refused while
    /// an order of this run is under way there.
    pub fn halt(
        self: &Arc<Self>,
        command: AgentCommand,
        session: String,
        folder: PathBuf,
        reply: Reply,
    ) {
        let mut state = self.lock();
        let process = self.process(&mut state, command.client.clone(), command);
        if process.turns.contains_key(&session) {
            return reply.send(Err(AcpError::Failed("a turn is running".into())));
        }
        process.turns.insert(session.clone(), false);
        let job = Job::Halt {
            session,
            folder,
            reply,
        };
        let _ = process.jobs.unbounded_send(job);
    }

    /// Stops the turn Agent HUD sent that runs in `client`'s `session`.
    pub fn cancel(&self, client: &str, session: String) {
        let mut state = self.lock();
        let process = state.active(client, &session);
        if let Some(process) = process.filter(|p| p.turns.get(&session) == Some(&true)) {
            let _ = process.jobs.unbounded_send(Job::Cancel(session));
        }
    }
}
