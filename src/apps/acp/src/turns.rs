//! What an order does, whichever protocol version its agent speaks: the
//! session is opened, or made, the words are sent, the order is replied to
//! once the agent took them, and the session is closed when their turn
//! ends. None stays open between turns: another client may use the session
//! meanwhile, and the agent then turns down what comes on the one opened
//! before ("stale"). How an agent says that, and that another client has the
//! session, is its own, and comes with its command.
use crate::{
    agents::{Job, Jobs},
    events::Reply,
    link::Link,
    wire::{AcpError, AgentCommand, ErrorMark, SessionOption, TurnEnd},
};
use agent_client_protocol::{Error, ErrorCode};
use async_io::Timer;
use futures::{
    future::{self, BoxFuture, Either},
    StreamExt,
};
use std::{
    future::Future,
    path::{Path, PathBuf},
    pin::pin,
    time::Duration,
};

/// How long an agent has to close a session before its next turn is let in.
const CLOSE_WAIT: Duration = Duration::from_secs(5);

/// The agent at the other end of a connection.
pub trait Peer: Clone + Send + Sync + 'static {
    fn link(&self) -> &Link;

    /// Runs `task` beside the connection's others.
    fn spawn(
        &self,
        task: impl Future<Output = Result<(), Error>> + Send + 'static,
    ) -> Result<(), Error>;

    /// Ends once the agent closed its end of the connection.
    fn gone(&self) -> impl Future<Output = ()> + Send;

    /// Makes a session in `folder`: its id.
    fn make(&self, folder: &Path) -> impl Future<Output = Result<String, AcpError>> + Send;

    /// Sets `options` on the open `session`, in order.
    fn configure(
        &self,
        session: &str,
        options: &[SessionOption],
    ) -> impl Future<Output = Result<(), AcpError>> + Send;

    /// Opens the existing session `session`.
    fn open(
        &self,
        session: &str,
        folder: &Path,
    ) -> impl Future<Output = Result<(), AcpError>> + Send;

    /// Sends `text` into the open `session` and waits until the agent took
    /// it; what it returns then ends with the turn, and says how that
    /// ended. An error came before the agent was seen to take it.
    fn prompt(
        &self,
        session: &str,
        prompt: &crate::wire::Prompt,
    ) -> impl Future<Output = Result<BoxFuture<'static, TurnEnd>, Error>> + Send;

    /// Additional context accepted without a second prompt.
    fn interject(
        &self,
        _session: String,
        _text: String,
    ) -> impl Future<Output = Result<(), AcpError>> + Send {
        future::ready(Err(AcpError::Unsupported("No interjection support".into())))
    }

    /// Asks the agent to stop the turn in `session`.
    fn cancel(&self, session: &str) -> impl Future<Output = ()> + Send;

    /// Closes `session`, where the agent offers that.
    fn close(&self, session: &str) -> impl Future<Output = ()> + Send;
}

/// Serves `jobs` until none are left or the agent is gone.
pub async fn serve<P: Peer>(peer: P, jobs: &mut Jobs) -> Result<(), Error> {
    while let Either::Left((Some(job), _)) = future::select(jobs.next(), pin!(peer.gone())).await {
        match job {
            Job::Start {
                folder,
                prompt,
                options,
                reply,
            } => peer.spawn(start(peer.clone(), folder, prompt, options, reply))?,
            Job::Send {
                session,
                folder,
                prompt,
                options,
                reply,
            } => peer.spawn(send(peer.clone(), session, folder, prompt, options, reply))?,
            Job::Halt {
                session,
                folder,
                reply,
            } => peer.spawn(crate::steer::halt(peer.clone(), session, folder, reply))?,
            Job::Steer {
                session,
                text,
                reply,
            } => peer.spawn(crate::steer::steer(peer.clone(), session, text, reply))?,
            Job::Cancel(session) => peer.cancel(&session).await,
            Job::Stop(sessions) => {
                future::join_all(sessions.iter().map(|session| peer.close(session))).await;
                break;
            }
        }
    }
    Ok(())
}

async fn start<P: Peer>(
    peer: P,
    folder: PathBuf,
    prompt: crate::wire::Prompt,
    options: Vec<SessionOption>,
    reply: Reply,
) -> Result<(), Error> {
    let made = peer.make(&folder).await;
    peer.link().made(made.as_deref().ok());
    match made {
        Ok(session) => {
            // An option the agent turned down: its words never go, rather
            // than go in a model or mode the person did not pick.
            match peer.configure(&session, &options).await {
                Ok(()) => {
                    if say(&peer, &session, &folder, &prompt, reply, Some(&session)).await {
                        return Ok(());
                    }
                }
                Err(error) => reply.send(Err(error)),
            }
            close(&peer, &session).await;
            peer.link().over(&session);
        }
        Err(error) => reply.send(Err(error)),
    }
    peer.link().rest().await;
    Ok(())
}

async fn send<P: Peer>(
    peer: P,
    session: String,
    folder: PathBuf,
    prompt: crate::wire::Prompt,
    options: Vec<SessionOption>,
    reply: Reply,
) -> Result<(), Error> {
    match peer.open(&session, &folder).await {
        // A mode the person changed the session to goes on before the words;
        // one the agent turns down keeps the words from going in another.
        Ok(()) => match peer.configure(&session, &options).await {
            Ok(()) => {
                if say(&peer, &session, &folder, &prompt, reply, None).await {
                    return Ok(());
                }
                close(&peer, &session).await;
            }
            Err(error) => {
                reply.send(Err(error));
                close(&peer, &session).await;
            }
        },
        Err(error) => reply.send(Err(error)),
    }
    peer.link().over(&session);
    peer.link().rest().await;
    Ok(())
}

/// Sends `text` into the open `session`, unless the app gave the order up,
/// replies `made` once the agent took it, and waits for the turn's end. One
/// turned down as stale was not taken: the session is closed and opened
/// again, and the words sent once more. True when the turn went on under a
/// second prompt (`steer`): the session is then that one's to close.
async fn say(
    peer: &impl Peer,
    session: &str,
    folder: &Path,
    prompt: &crate::wire::Prompt,
    reply: Reply,
    made: Option<&str>,
) -> bool {
    let mut reopened = false;
    while reply.leave() {
        peer.link()
            .running(session, true, prompt.turn_id.as_deref());
        let error = match peer.prompt(session, prompt).await {
            Ok(turn) => {
                reply.send(Ok(made.map(str::to_owned)));
                let end = turn.await;
                if peer.link().steered(session) {
                    return true;
                }
                peer.link().ended(session, end);
                return false;
            }
            Err(error) => error,
        };
        peer.link().running(session, false, None);
        let command = peer.link().command();
        if reopened || !says(&error, &command.stale) {
            reply.send(Err(prompt_error(command, error)));
            return false;
        }
        reply.came_back();
        close(peer, session).await;
        if let Err(error) = peer.open(session, folder).await {
            reply.send(Err(error));
            return false;
        }
        reopened = true;
    }
    false
}

/// Why the agent's server is not driven, when it names itself `version` and
/// its command asks for a newer one: nothing more is said to it.
pub fn too_old(command: &AgentCommand, version: Option<&str>) -> Option<AcpError> {
    let oldest = command.oldest.as_deref()?;
    let numbers = |version: &str| -> Option<Vec<u64>> {
        let parts = version.trim().trim_start_matches('v').split('.');
        parts
            .map(|part| {
                let digits = part.bytes().take_while(u8::is_ascii_digit).count();
                part[..digits].parse().ok()
            })
            .collect()
    };
    let wanted = numbers(oldest)?;
    match version {
        Some(version) if numbers(version).is_some_and(|found| found >= wanted) => None,
        Some(version) => Some(AcpError::Old(version.to_owned())),
        None => Some(AcpError::Old(String::new())),
    }
}

/// Turns down every job there is with `error`, the one that started the
/// agent first: no session is made or opened, and no words leave.
pub async fn refuse(link: &Link, jobs: &mut Jobs, error: AcpError) {
    let mut next = jobs.next().await;
    while let Some(job) = next {
        match job {
            Job::Start { reply, .. } => {
                link.made(None);
                reply.send(Err(error.clone()));
            }
            Job::Send { session, reply, .. } | Job::Halt { session, reply, .. } => {
                reply.send(Err(error.clone()));
                link.over(&session);
            }
            Job::Steer { reply, .. } => reply.send(Err(error.clone())),
            Job::Cancel(_) => {}
            Job::Stop(_) => break,
        }
        next = jobs.try_recv().ok();
    }
}

/// Closes `session`; one the agent does not close in time counts as closed.
pub(crate) async fn close(peer: &impl Peer, session: &str) {
    let closing = pin!(peer.close(session));
    future::select(closing, Timer::after(CLOSE_WAIT)).await;
}

/// Whether `error` is the one of the agent's own that `mark` tells. Only its
/// message and what its data calls details, or its data when that is text,
/// are the agent's words: the SDK puts in the rest what it could not read.
fn says(error: &Error, mark: &ErrorMark) -> bool {
    let data = error.data.as_ref();
    let field = |name| data.and_then(|data| data.get(name)?.as_str());
    let text = data.and_then(|data| data.as_str());
    let texts = [Some(error.message.as_str()), text, field("details")];
    let told = |text: &str| {
        let text = text.to_lowercase();
        // None would be in every text.
        !mark.words.is_empty() && mark.words.iter().all(|word| text.contains(word))
    };
    field("code").is_some_and(|code| mark.codes.iter().any(|known| known == code))
        || texts.into_iter().flatten().any(told)
}

/// What the protocol's own error for an agent with no sign-in says, in
/// lower case: an agent may say it with another code.
const SIGN_IN_ASKED: &str = "authentication required";

/// An error of an agent that took nothing: that it asks for a sign-in, by
/// the protocol's code for it or by its words, or that it failed.
pub fn refusal(error: Error) -> AcpError {
    let asked = error.code == ErrorCode::AUTH_REQUIRED
        || error.message.to_lowercase().contains(SIGN_IN_ASKED);
    match asked {
        true => AcpError::SignedOut(error.to_string()),
        false => AcpError::Failed(error.to_string()),
    }
}

/// An error opening a session, before any words were sent.
pub fn open_error(command: &AgentCommand, error: Error) -> AcpError {
    if says(&error, &command.in_use) {
        AcpError::InUse(error.to_string())
    } else {
        refusal(error)
    }
}

/// An error for a prompt the agent was not seen to take. Only the agent's
/// own two, and the protocol's that say it was turned down before any work
/// on it, mean it was not taken; after any other, as when the connection
/// ended, it may have been.
pub(crate) fn prompt_error(command: &AgentCommand, error: Error) -> AcpError {
    let words = error.to_string();
    let refused = [
        ErrorCode::INVALID_REQUEST,
        ErrorCode::METHOD_NOT_FOUND,
        ErrorCode::INVALID_PARAMS,
        ErrorCode::AUTH_REQUIRED,
    ];
    if says(&error, &command.in_use) {
        AcpError::InUse(words)
    } else if error.code == ErrorCode::AUTH_REQUIRED {
        refusal(error)
    } else if says(&error, &command.stale) || refused.contains(&error.code) {
        AcpError::Failed(words)
    } else {
        AcpError::Uncertain(words)
    }
}
