//! Protocol v1: the response to a `session/prompt` comes when its turn ends.
mod grok;
use crate::{
    agents::Jobs,
    link::{choice_kind, lock, wire_name, Link},
    turns::{self, open_error},
    wire::{AcpError, PermissionAsk, PermissionChoice, SessionOption, TurnEnd},
};
use agent_client_protocol::{
    schema::ProtocolVersion,
    v1::{schema, ConnectionTo, Responder},
    Agent, Client, DynConnectTo, Error,
};
use futures::{
    channel::oneshot,
    future::{self, BoxFuture, Either},
    FutureExt,
};
use std::{
    collections::HashMap,
    future::Future,
    path::Path,
    sync::{Arc, Mutex},
};

/// Who waits for the turn in a session, by its id, to show itself.
type Unshown = Arc<Mutex<HashMap<String, oneshot::Sender<()>>>>;

/// What the agent wrote since its last tool call in each session a turn of
/// Agent HUD's runs in, with how many prompts there have not ended. A second
/// prompt goes on in the turn of the first (`steer`), which ends at once:
/// what was written is kept until the last of them ends.
type Said = Arc<Mutex<HashMap<String, Kept>>>;

#[derive(Default)]
struct Kept {
    prompts: usize,
    words: String,
}

/// How much of what an agent wrote is kept: its end.
const SAID: usize = 2_000;

/// The agent at the other end of a v1 connection.
#[derive(Clone)]
struct Peer {
    link: Link,
    cx: ConnectionTo<Agent>,
    unshown: Unshown,
    said: Said,
    /// It offers `session/resume`.
    resume: bool,
    /// It offers `session/load`.
    load: bool,
    /// It offers `session/close`.
    close: bool,
    images: bool,
}

/// Serves `jobs` over a v1 connection until none are left.
pub async fn serve(
    link: &Link,
    transport: DynConnectTo<Client>,
    jobs: &mut Jobs,
) -> Result<(), Error> {
    let unshown = Unshown::default();
    let said = Said::default();
    let (updated, asked, asking) = (unshown.clone(), unshown.clone(), link.clone());
    let saying = said.clone();
    let question = grok::Prompts::new(link, &unshown);
    let plan = question.clone();
    Client
        .v1()
        .name("agent-hud")
        .on_receive_notification(
            async move |notification: schema::SessionNotification, _cx: ConnectionTo<Agent>| {
                let session = notification.session_id.to_string();
                if in_turn(&notification.update) {
                    shown(&updated, &session);
                    note(&saying, &session, &notification.update);
                }
                Ok(())
            },
            agent_client_protocol::on_receive_notification!(),
        )
        .on_receive_request(
            async move |request: schema::RequestPermissionRequest,
                        responder: Responder<schema::RequestPermissionResponse>,
                        cx: ConnectionTo<Agent>| {
                let id = request.tool_call.tool_call_id.to_string();
                let call = request.tool_call.fields;
                let options = request.options.iter().map(|option| PermissionChoice {
                    id: option.option_id.to_string(),
                    name: option.name.clone(),
                    kind: choice_kind(&option.kind),
                });
                let ask = PermissionAsk {
                    interaction: None,
                    client: asking.client.to_string(),
                    session: request.session_id.to_string(),
                    title: call.title.unwrap_or_default(),
                    kind: call.kind.as_ref().and_then(wire_name),
                    input: call.raw_input.unwrap_or_default(),
                    options: options.collect(),
                    call: Some(id),
                };
                shown(&asked, &ask.session);
                // The person can take minutes, and the connection must keep
                // reading meanwhile.
                let chosen = asking.ask(ask, responder.cancellation());
                cx.spawn(async move {
                    let outcome = match chosen.await {
                        Some(id) => schema::RequestPermissionOutcome::Selected(
                            schema::SelectedPermissionOutcome::new(id),
                        ),
                        None => schema::RequestPermissionOutcome::Cancelled,
                    };
                    let _ = responder.respond(schema::RequestPermissionResponse::new(outcome));
                    Ok(())
                })
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            async move |request: grok::Question,
                        responder: Responder<grok::Reply>,
                        cx: ConnectionTo<Agent>| {
                question.forward(request.0, crate::wire::Interaction::Question, responder, cx)
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            async move |request: grok::Plan,
                        responder: Responder<grok::Reply>,
                        cx: ConnectionTo<Agent>| {
                plan.forward(request.0, crate::wire::Interaction::Plan, responder, cx)
            },
            agent_client_protocol::on_receive_request!(),
        )
        .connect_with(transport, async |cx: ConnectionTo<Agent>| {
            let info = schema::Implementation::new("agent-hud", env!("CARGO_PKG_VERSION"));
            let initialize = schema::InitializeRequest::new(ProtocolVersion::V1).client_info(info);
            let hello = cx.send_request(initialize).block_task().await?;
            let version = hello.agent_info.as_ref().map(|info| info.version.as_str());
            if let Some(error) = turns::too_old(link.command(), version) {
                turns::refuse(link, jobs, error).await;
                return Ok(());
            }
            link.about(crate::about::v1(&hello));
            let agent = hello.agent_capabilities;
            let peer = Peer {
                link: link.clone(),
                cx,
                unshown,
                said,
                resume: agent.session_capabilities.resume.is_some(),
                load: agent.load_session,
                images: agent.prompt_capabilities.image,
                close: agent.session_capabilities.close.is_some(),
            };
            turns::serve(peer, jobs).await
        })
        .await
}

/// The turn in `session` showed itself, so the agent took its prompt.
fn shown(unshown: &Unshown, session: &str) {
    let shown = lock(unshown).remove(session);
    let _ = shown.map(|shown| shown.send(()));
}

/// Keeps what the agent writes in `session` while a turn of Agent HUD's
/// runs there: its words are added, and anything else it does begins anew.
fn note(said: &Said, session: &str, update: &schema::SessionUpdate) {
    let mut said = lock(said);
    let Some(Kept { words: kept, .. }) = said.get_mut(session) else {
        return;
    };
    match update {
        schema::SessionUpdate::AgentMessageChunk(chunk) => {
            if let schema::ContentBlock::Text(text) = &chunk.content {
                kept.push_str(&text.text);
                let over = kept.len().saturating_sub(SAID);
                let cut = (over..=kept.len()).find(|at| kept.is_char_boundary(*at));
                kept.drain(..cut.unwrap_or(0));
            }
        }
        schema::SessionUpdate::UserMessageChunk(_) => {}
        _ => kept.clear(),
    }
}

/// How a turn ended, by the answer to its prompt and what the agent wrote.
fn end(answer: Result<schema::PromptResponse, Error>, said: &Said, session: &str) -> TurnEnd {
    let words = said_last(said, session).filter(|words| !words.trim().is_empty());
    match answer {
        Ok(answer) => TurnEnd {
            stop: wire_name(&answer.stop_reason),
            error: None,
            words,
        },
        Err(error) => TurnEnd {
            stop: None,
            error: Some(error.to_string()),
            words,
        },
    }
}

/// What the agent wrote in `session`, as a prompt there ends; it is
/// forgotten once none is left.
fn said_last(said: &Said, session: &str) -> Option<String> {
    let mut said = lock(said);
    let kept = said.get_mut(session)?;
    kept.prompts = kept.prompts.saturating_sub(1);
    match kept.prompts {
        0 => said.remove(session).map(|kept| kept.words),
        _ => Some(kept.words.clone()),
    }
}

/// Whether `update` is part of a turn. An agent sends the others at any
/// time, as when it opens a session.
fn in_turn(update: &schema::SessionUpdate) -> bool {
    use schema::SessionUpdate::*;
    matches!(
        update,
        UserMessageChunk(_)
            | AgentMessageChunk(_)
            | AgentThoughtChunk(_)
            | ToolCall(_)
            | ToolCallUpdate(_)
            | Plan(_)
    )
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
            if &*self.link.client == "grok-cli" && option.id == "mode" {
                let set =
                    schema::SetSessionModeRequest::new(session.to_owned(), option.value.clone());
                self.cx
                    .send_request(set)
                    .block_task()
                    .await
                    .map_err(turns::refusal)?;
                continue;
            }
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
        let make = schema::NewSessionRequest::new(folder);
        match self.cx.send_request(make).block_task().await {
            Ok(made) => Ok(made.session_id.to_string()),
            Err(error) => Err(turns::refusal(error)),
        }
    }

    /// With resume, else load, which replays the session's history before
    /// it answers.
    async fn open(&self, session: &str, folder: &Path) -> Result<(), AcpError> {
        let session = session.to_owned();
        let opened = if self.resume {
            let resume = schema::ResumeSessionRequest::new(session, folder);
            self.cx.send_request(resume).block_task().await.map(drop)
        } else if self.load {
            let load = schema::LoadSessionRequest::new(session, folder);
            self.cx.send_request(load).block_task().await.map(drop)
        } else {
            let client = &self.link.client;
            return Err(AcpError::Unsupported(format!(
                "{client} cannot open an existing session"
            )));
        };
        opened.map_err(|error| open_error(self.link.command(), error))
    }

    /// The agent answers a prompt only when its turn ends. It took one once
    /// the turn shows itself, or when it has not turned it down after
    /// `Link::quiet`.
    async fn prompt(
        &self,
        session: &str,
        input: &crate::wire::Prompt,
    ) -> Result<BoxFuture<'static, TurnEnd>, Error> {
        if !self.images && !input.images.is_empty() {
            return Err(Error::invalid_params().data("This agent does not accept image prompts"));
        }
        // Waited for from before it is sent, so nothing shown is missed, and
        // not from before that: a history replayed meanwhile is no turn.
        let (show, shown) = oneshot::channel();
        lock(&self.unshown).insert(session.to_owned(), show);
        lock(&self.said)
            .entry(session.to_owned())
            .or_default()
            .prompts += 1;
        let (said, name) = (self.said.clone(), session.to_owned());
        let mut blocks = vec![input.text.as_str().into()];
        blocks.extend(input.images.iter().map(|image| {
            schema::ContentBlock::Image(schema::ImageContent::new(&image.data, &image.mime_type))
        }));
        let mut prompt = schema::PromptRequest::new(session.to_owned(), blocks);
        if self.link.client.as_ref() == "grok-cli" {
            if let Some(id) = &input.turn_id {
                prompt.meta = Some(
                    [("promptId".to_owned(), serde_json::json!(id))]
                        .into_iter()
                        .collect(),
                );
            }
        }
        // Kept until it ends: dropped, it would cancel the prompt.
        let turn = self.cx.send_request(prompt).block_task().boxed();
        let quiet = async_io::Timer::after(self.link.quiet());
        let answer = future::select(turn, future::select(shown, quiet)).await;
        // What the turn showed was handled before its answer came.
        let unshown = lock(&self.unshown).remove(session).is_some();
        match answer {
            Either::Left((Err(error), _)) if unshown => {
                said_last(&said, &name);
                Err(error)
            }
            Either::Left((answer, _)) => Ok(future::ready(end(answer, &said, &name)).boxed()),
            Either::Right((_, turn)) => {
                Ok(turn.map(move |answer| end(answer, &said, &name)).boxed())
            }
        }
    }

    async fn interject(&self, session: String, text: String) -> Result<(), AcpError> {
        let request = grok::Interject {
            session_id: session,
            text,
        };
        let reply = self
            .cx
            .send_request(request)
            .block_task()
            .await
            .map_err(|error| turns::prompt_error(self.link.command(), error))?;
        if reply.queued() {
            Ok(())
        } else {
            Err(AcpError::Uncertain(
                "Grok did not confirm the interjection".into(),
            ))
        }
    }

    async fn cancel(&self, session: &str) {
        let cancel = schema::CancelNotification::new(session.to_owned());
        let _ = self.cx.send_notification(cancel);
    }

    async fn close(&self, session: &str) {
        if self.close {
            let close = schema::CloseSessionRequest::new(session.to_owned());
            let _ = self.cx.send_request(close).block_task().await;
        }
    }
}
