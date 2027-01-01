//! Protocol v2: the agent answers a prompt as soon as it takes it, and a
//! turn ends when the session reports it is idle again.
use crate::{
    agents::Jobs,
    link::{choice_kind, lock, wire_name, Link},
    turns::{self, open_error},
    wire::{AcpError, PermissionAsk, PermissionChoice, SessionOption, TurnEnd},
};
use agent_client_protocol::{
    schema::ProtocolVersion,
    v2::{schema, ConnectionTo, InitializeOutcome, Responder},
    Agent, Client, DynConnectTo, Error,
};
use futures::{channel::oneshot, future::BoxFuture, FutureExt};
use std::{
    collections::HashMap,
    future::Future,
    path::Path,
    sync::{Arc, Mutex},
};

/// The turns Agent HUD sent that have not ended, by session.
type Turns = Arc<Mutex<HashMap<String, Turn>>>;

/// A turn ends when its session goes idle after it was seen active.
struct Turn {
    active: bool,
    idle: oneshot::Sender<()>,
}

/// The agent at the other end of a v2 connection.
#[derive(Clone)]
struct Peer {
    link: Link,
    cx: ConnectionTo<Agent>,
    turns: Turns,
    /// It offers sessions (new, resume, prompt, close) at all.
    sessions: bool,
}

/// Serves `jobs` over a v2 connection until none are left. False, with
/// the jobs left queued, when the agent picked an older version: a v2
/// connection cannot carry it.
pub async fn serve(
    link: &Link,
    transport: DynConnectTo<Client>,
    jobs: &mut Jobs,
) -> Result<bool, Error> {
    let turns = Turns::default();
    let (watching, asking) = (turns.clone(), link.clone());
    Client
        .v2()
        .name("agent-hud")
        .on_receive_notification(
            async move |notification: schema::UpdateSessionNotification,
                        _cx: ConnectionTo<Agent>| {
                let schema::SessionUpdate::StateUpdate(state) = notification.update else {
                    return Ok(());
                };
                let session = notification.session_id.to_string();
                let mut turns = lock(&watching);
                let Some(turn) = turns.get_mut(&session) else {
                    return Ok(());
                };
                // Running, requires-action and any state this version does
                // not know all mean the session is busy.
                if !matches!(state, schema::StateUpdate::Idle(_)) {
                    turn.active = true;
                } else if turn.active {
                    let _ = turns.remove(&session).map(|turn| turn.idle.send(()));
                }
                Ok(())
            },
            agent_client_protocol::on_receive_notification!(),
        )
        .on_receive_request(
            async move |request: schema::RequestPermissionRequest,
                        responder: Responder<schema::RequestPermissionResponse>,
                        cx: ConnectionTo<Agent>| {
                let (kind, input, call) = match request.subject {
                    Some(schema::RequestPermissionSubject::ToolCall(subject)) => {
                        let call = subject.tool_call;
                        (
                            call.kind.value().and_then(wire_name),
                            call.raw_input.take().unwrap_or_default(),
                            Some(call.tool_call_id.to_string()),
                        )
                    }
                    Some(other) => (None, serde_json::to_value(other).unwrap_or_default(), None),
                    None => (None, serde_json::Value::Null, None),
                };
                let options = request.options.iter().map(|option| PermissionChoice {
                    id: option.option_id.to_string(),
                    name: option.name.clone(),
                    kind: choice_kind(&option.kind),
                });
                let ask = PermissionAsk {
                    interaction: None,
                    client: asking.client.to_string(),
                    session: request.session_id.to_string(),
                    title: request.title,
                    kind,
                    input,
                    options: options.collect(),
                    call,
                };
                // The person can take minutes, and the connection must keep
                // reading meanwhile.
                let chosen = asking.ask(ask, responder.cancellation());
                cx.spawn(async move {
                    let outcome = match chosen.await {
                        Some(id) => schema::RequestPermissionOutcome::Selected(
                            schema::SelectedPermissionOutcome::new(id),
                        ),
                        None => schema::CancelledPermissionOutcome::new().into(),
                    };
                    let _ = responder.respond(schema::RequestPermissionResponse::new(outcome));
                    Ok(())
                })
            },
            agent_client_protocol::on_receive_request!(),
        )
        .connect_with(transport, async |cx: ConnectionTo<Agent>| {
            let info = schema::Implementation::new("agent-hud", env!("CARGO_PKG_VERSION"));
            let initialize = schema::InitializeRequest::new(ProtocolVersion::V2, info);
            let agent = match cx.send_initialize(initialize).block_task().await? {
                InitializeOutcome::Initialized(response) => {
                    let version = response.info.version.as_str();
                    if let Some(error) = turns::too_old(link.command(), Some(version)) {
                        turns::refuse(link, jobs, error).await;
                        return Ok(true);
                    }
                    response.capabilities
                }
                _ => return Ok(false),
            };
            let peer = Peer {
                link: link.clone(),
                cx,
                turns,
                sessions: agent.session.is_some(),
            };
            turns::serve(peer, jobs).await?;
            Ok(true)
        })
        .await
}

impl Peer {
    fn unsupported(&self) -> AcpError {
        AcpError::Unsupported(format!(
            "{} offers no sessions over ACP v2",
            self.link.client
        ))
    }
}

impl turns::Peer for Peer {
    fn link(&self) -> &Link {
        &self.link
    }

    fn spawn(
        &self,
        task: impl Future<Output = Result<(), Error>> + Send + 'static,
    ) -> Result<(), Error> {
        self.cx.spawn(task)
    }

    async fn gone(&self) {
        self.cx.incoming_closed().await;
    }

    async fn configure(&self, session: &str, options: &[SessionOption]) -> Result<(), AcpError> {
        for option in options {
            let set = schema::SetSessionConfigOptionRequest::new(
                session.to_owned(),
                option.id.clone(),
                option.value.as_str(),
            );
            if let Err(error) = self.cx.send_request(set).block_task().await {
                return Err(AcpError::Failed(format!(
                    "{} turned down {} {}: {error}",
                    self.link.client, option.id, option.value
                )));
            }
        }
        Ok(())
    }

    async fn make(&self, folder: &Path) -> Result<String, AcpError> {
        if !self.sessions {
            return Err(self.unsupported());
        }
        let make = schema::NewSessionRequest::new(folder);
        match self.cx.send_request(make).block_task().await {
            Ok(made) => Ok(made.session_id.to_string()),
            Err(error) => Err(turns::refusal(error)),
        }
    }

    async fn open(&self, session: &str, folder: &Path) -> Result<(), AcpError> {
        if !self.sessions {
            return Err(self.unsupported());
        }
        let resume = schema::ResumeSessionRequest::new(session.to_owned(), folder);
        let opened = self.cx.send_request(resume).block_task().await;
        opened
            .map(drop)
            .map_err(|error| open_error(self.link.command(), error))
    }

    /// The response says the prompt is in the conversation, not merely
    /// received.
    /// A v2 turn's end is its session going idle, which says nothing of how
    /// it ended.
    async fn prompt(
        &self,
        session: &str,
        input: &crate::wire::Prompt,
    ) -> Result<BoxFuture<'static, TurnEnd>, Error> {
        if !input.images.is_empty() {
            return Err(Error::invalid_params().data("The v2 helper takes only text"));
        }
        let (idle, went_idle) = oneshot::channel();
        let turn = Turn {
            active: false,
            idle,
        };
        lock(&self.turns).insert(session.to_owned(), turn);
        let prompt =
            schema::PromptRequest::new(session.to_owned(), vec![input.text.as_str().into()]);
        match self.cx.send_request(prompt).block_task().await {
            Ok(_) => Ok(went_idle.map(|_| TurnEnd::default()).boxed()),
            Err(error) => {
                lock(&self.turns).remove(session);
                Err(error)
            }
        }
    }

    async fn cancel(&self, session: &str) {
        let cancel = schema::CancelSessionNotification::new(session.to_owned());
        let _ = self.cx.send_notification(cancel);
    }

    /// Closing is part of every v2 agent's sessions.
    async fn close(&self, session: &str) {
        let close = schema::CloseSessionRequest::new(session.to_owned());
        let _ = self.cx.send_request(close).block_task().await;
    }
}
