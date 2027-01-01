//! Orders into a turn that runs: a second prompt, which is how Agent HUD
//! puts a message into a turn in progress of an agent that takes one, and
//! the halt of a turn an earlier run left behind.
use crate::agents::Job;
use crate::events::Reply;
use crate::turns::{close, prompt_error, Peer};
use crate::wire::{AcpError, AgentCommand};
use agent_client_protocol::Error;
use async_io::Timer;
use std::sync::Arc;
use std::{path::PathBuf, time::Duration};

/// Sends `text` as a second prompt into the turn that runs in the open
/// `session`. An agent that takes one ends the first prompt at once and
/// goes on with this one (`agy acp`, macOS, 2026-12-06), so the order that
/// sent the first leaves the session to this one (`say`), which reports
/// the turn's end and closes the session, unless yet another came after.
/// `agy acp` 1.5.25 holds the words until the model's answer it is writing
/// is done, then puts them in the conversation as the next step: a long
/// answer keeps them a minute or more, and a turn stopped meanwhile, as
/// when the app quits, drops them.
pub async fn steer<P: Peer>(
    peer: P,
    session: String,
    text: String,
    reply: Reply,
) -> Result<(), Error> {
    if interjects(&peer.link().client) {
        reply.send(peer.interject(session, text).await.map(|()| None));
        return Ok(());
    }
    let end = match peer.prompt(&session, &text.as_str().into()).await {
        Ok(turn) => {
            reply.send(Ok(None));
            turn.await
        }
        Err(error) => {
            // Turned down: the first prompt's turn runs on, and is its own.
            peer.link().steer_over(&session);
            reply.send(Err(prompt_error(peer.link().command(), error)));
            return Ok(());
        }
    };
    if peer.link().steer_over(&session) {
        return Ok(());
    }
    peer.link().ended(&session, end);
    close(&peer, &session).await;
    peer.link().over(&session);
    peer.link().rest().await;
    Ok(())
}

/// How long an agent has to begin a turn it goes on with by itself, once
/// the session is open, before the turn is cancelled a second time.
const RESUMED: Duration = Duration::from_millis(500);

/// Opens `session`, cancels the turn in it and closes it. The agent is
/// asked twice: one that goes on with the turn by itself may not have begun
/// to when the session opened.
pub async fn halt<P: Peer>(
    peer: P,
    session: String,
    folder: PathBuf,
    reply: Reply,
) -> Result<(), Error> {
    match peer.open(&session, &folder).await {
        Ok(()) => {
            peer.cancel(&session).await;
            Timer::after(RESUMED).await;
            peer.cancel(&session).await;
            close(&peer, &session).await;
            reply.send(Ok(None));
        }
        Err(error) => reply.send(Err(error)),
    }
    peer.link().over(&session);
    peer.link().rest().await;
    Ok(())
}

fn interjects(client: &str) -> bool {
    client == "grok-cli"
}

impl crate::agents::Agents {
    /// A second prompt into the turn that runs in `session`.
    pub fn steer(
        self: &Arc<Self>,
        command: AgentCommand,
        session: String,
        text: String,
        reply: Reply,
    ) {
        let mut state = self.lock();
        let process = state.active(&command.client, &session);
        // Not into a turn that ended, while its session is closed.
        let runs = |process: &&mut crate::agents::Process| {
            process.turns.get(&session) == Some(&true) && !process.closing.contains(&session)
        };
        let Some(process) = process.filter(runs) else {
            return reply.send(Err(AcpError::Failed("no turn runs in this session".into())));
        };
        if !interjects(&command.client) {
            *process.steers.entry(session.clone()).or_default() += 1;
        }
        let job = Job::Steer {
            session,
            text,
            reply,
        };
        let _ = process.jobs.unbounded_send(job);
    }
}
