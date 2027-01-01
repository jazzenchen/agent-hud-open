//! Fake agents for the tests: the SDK's own agent builders on in-memory
//! channels, each connection on a thread of its own, as a process would be.
use crate::{link::Connector, wire::AgentCommand};
use agent_client_protocol::{
    on_receive_request, schema::ProtocolVersion, v1, v2, Agent, Channel, Client, ConnectTo,
    DynConnectTo, Error,
};
use futures::{channel::oneshot, future};
use serde_json::json;
use std::{
    pin::pin,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex,
    },
};

/// What a fake agent offers and does.
#[derive(Default)]
pub struct Offers {
    /// Speaks v2; otherwise only v1, answering a v2 `initialize` with v1.
    pub v2: bool,
    pub resume: bool,
    pub load: bool,
    pub close: bool,
    /// Every turn asks permission to run `ls` before it ends.
    pub ask: bool,
    /// What every turn shows when it begins (v1).
    pub shows: Option<fn() -> v1::schema::SessionUpdate>,
    /// It never answers `session/close` (v1).
    pub hangs: bool,
    /// It stalls here.
    pub stalls: Option<Stall>,
    /// The version it names itself by in `initialize` (v1); none, and it
    /// names none.
    pub version: Option<&'static str>,
    /// A prompt into a session whose turn runs ends the earlier prompt at
    /// once, with nothing more said in it, and goes on in its place; each
    /// turn that is not ended so says "answer to <its words>" (v1), as
    /// `agy acp` does.
    pub steers: bool,
}

/// Where a fake agent stalls.
#[derive(Clone, Copy, PartialEq)]
pub enum Stall {
    /// It never answers its first connection's `initialize` (v1).
    Initialize,
    /// It answers opening a session (v1) only once `Fake::go_on` says so.
    Open,
    /// The same, but only for the second opening.
    Reopen,
    /// It never answers a prompt (v2).
    Prompt,
    /// It crashes once it has a prompt.
    Crash,
}

/// A fake agent. `log` is what it saw, in order: "connect", "initialize",
/// "new session_1", "resume session_1", "load session_1", "prompt session_1
/// hello" (a prompt it took), "refused session_1" (one it turned down),
/// "close session_1", "chose allow_once" or "cancelled" (a permission
/// answer), "gone" (a connection ended).
#[derive(Default)]
pub struct Fake {
    offers: Offers,
    hold: Mutex<Option<oneshot::Receiver<()>>>,
    log: Mutex<Vec<String>>,
    sessions: AtomicUsize,
    stalled: Mutex<Vec<oneshot::Sender<()>>>,
    /// Ends the latest connection at once, as a crash would.
    crash: Mutex<Option<oneshot::Sender<()>>>,
    refusals: Mutex<Vec<(&'static str, Option<Error>)>>,
    failure: Mutex<Option<Error>>,
    /// Ends the turn in a session at once, by its id (`Offers::steers`).
    running: Mutex<std::collections::HashMap<String, oneshot::Sender<()>>>,
}

impl Fake {
    pub fn new(offers: Offers) -> Arc<Self> {
        Arc::new(Self {
            offers,
            ..Self::default()
        })
    }

    /// Connects to a new fake agent each time, as starting a process would.
    pub fn connector(self: &Arc<Self>) -> Connector {
        let fake = self.clone();
        Box::new(move |_: &AgentCommand| {
            fake.note("connect");
            let (ours, theirs) = Channel::duplex();
            let agent = fake.clone();
            let (crash, crashed) = oneshot::channel();
            *fake.crash.lock().unwrap() = Some(crash);
            std::thread::spawn(move || {
                let speaking = async {
                    let _ = if agent.offers.v2 {
                        speak_v2(agent.clone()).connect_to(theirs).await
                    } else {
                        speak_v1(agent.clone()).connect_to(theirs).await
                    };
                };
                let crashed = async {
                    if crashed.await.is_err() {
                        future::pending::<()>().await;
                    }
                };
                async_io::block_on(future::select(pin!(speaking), pin!(crashed)));
                agent.note("gone");
            });
            DynConnectTo::new(ours)
        })
    }

    pub fn note(&self, line: impl Into<String>) {
        self.log.lock().unwrap().push(line.into());
    }

    pub fn log(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }

    pub fn count(&self, line: &str) -> usize {
        self.log().iter().filter(|seen| *seen == line).count()
    }

    /// Keeps the next turn running until the returned sender is used or
    /// dropped.
    pub fn hold(&self) -> oneshot::Sender<()> {
        let (release, held) = oneshot::channel();
        *self.hold.lock().unwrap() = Some(held);
        release
    }

    /// The next "open" or "prompt" (`what`) is answered with the first of
    /// `errors`, the one after it with the second, and so on; one that is
    /// None goes through.
    pub fn refuse<E: Into<Option<Error>>>(
        &self,
        what: &'static str,
        errors: impl IntoIterator<Item = E>,
    ) {
        let errors = errors.into_iter().map(|error| (what, error.into()));
        self.refusals.lock().unwrap().extend(errors);
    }

    fn refusal(&self, what: &str) -> Option<Error> {
        let mut refusals = self.refusals.lock().unwrap();
        let next = refusals.iter().position(|(refused, _)| *refused == what)?;
        refusals.remove(next).1
    }

    /// The next turn it takes ends with `error` (v1).
    pub fn fail_turn(&self, error: Error) {
        *self.failure.lock().unwrap() = Some(error);
    }

    /// Whoever stalls in opening a session goes on.
    pub fn go_on(&self) {
        for stalled in self.stalled.lock().unwrap().drain(..) {
            let _ = stalled.send(());
        }
    }

    fn stalls(&self, at: Stall) -> bool {
        self.offers.stalls == Some(at)
    }

    /// Ends once `go_on` says so.
    fn stalled(&self) -> oneshot::Receiver<()> {
        let (go_on, stalled) = oneshot::channel();
        self.stalled.lock().unwrap().push(go_on);
        stalled
    }

    fn next_session(&self) -> String {
        format!(
            "session_{}",
            self.sessions.fetch_add(1, Ordering::SeqCst) + 1
        )
    }

    fn held_turn(&self) -> Option<oneshot::Receiver<()>> {
        self.hold.lock().unwrap().take()
    }

    /// The text of a prompt, logged with its session.
    fn prompted(&self, session: impl std::fmt::Display, text: impl IntoIterator<Item = String>) {
        self.note(format!(
            "prompt {session} {}",
            text.into_iter().collect::<String>()
        ));
    }

    fn opening(&self, how: &str, session: impl std::fmt::Display) -> Result<(), Error> {
        self.note(format!("{how} {session}"));
        self.refusal("open").map_or(Ok(()), Err)
    }

    /// Ends the connection as a crash would.
    fn crash(&self) {
        let crash = self.crash.lock().unwrap().take();
        let _ = crash.map(|crash| crash.send(()));
    }
}

/// What an agent may send at any time, which is no part of a turn.
fn chatter() -> Vec<v1::schema::SessionUpdate> {
    use v1::schema::*;
    vec![
        SessionUpdate::AvailableCommandsUpdate(AvailableCommandsUpdate::new(vec![])),
        SessionUpdate::SessionInfoUpdate(SessionInfoUpdate::new()),
        SessionUpdate::ConfigOptionUpdate(ConfigOptionUpdate::new(vec![])),
        SessionUpdate::CurrentModeUpdate(CurrentModeUpdate::new("default")),
        SessionUpdate::UsageUpdate(UsageUpdate::new(1, 2)),
    ]
}

fn speak_v1(fake: Arc<Fake>) -> impl ConnectTo<Client> {
    use v1::schema as s;
    let (a, b, c, d, e, f, g) = (
        fake.clone(),
        fake.clone(),
        fake.clone(),
        fake.clone(),
        fake.clone(),
        fake.clone(),
        fake,
    );
    let cancelled = g.clone();
    let interjected = g.clone();
    Agent
        .v1()
        .on_receive_request(
            async move |request: super::grok::Interject,
                        responder: v1::Responder<super::grok::Reply>,
                        _cx| {
                let input = &request.0;
                interjected.note(format!(
                    "interject {} {}",
                    input["sessionId"].as_str().unwrap(),
                    input["text"].as_str().unwrap()
                ));
                let status = if input["text"] == "too late" {
                    "idle"
                } else {
                    "queued"
                };
                responder.respond(super::grok::Reply(json!({"result":{"status":status}})))
            },
            on_receive_request!(),
        )
        .on_receive_notification(
            async move |cancel: s::CancelNotification, _cx| {
                cancelled.note(format!("cancel {}", cancel.session_id));
                Ok(())
            },
            agent_client_protocol::on_receive_notification!(),
        )
        .on_receive_request(
            async move |request: s::SetSessionConfigOptionRequest,
                        responder: v1::Responder<s::SetSessionConfigOptionResponse>,
                        _cx| {
                let value = match &request.value {
                    s::SessionConfigOptionValue::ValueId { value } => value.to_string(),
                    _ => String::new(),
                };
                if value == "refused" {
                    g.note(format!("refused {} {}", request.config_id, value));
                    return responder.respond_with_error(Error::invalid_params());
                }
                g.note(format!(
                    "set {} {} {value}",
                    request.session_id, request.config_id
                ));
                responder.respond(s::SetSessionConfigOptionResponse::new(vec![]))
            },
            on_receive_request!(),
        )
        .on_receive_request(
            async move |request: s::InitializeRequest,
                        responder: v1::Responder<s::InitializeResponse>,
                        _cx| {
                a.note("initialize");
                if a.stalls(Stall::Initialize) && a.count("initialize") == 1 {
                    std::mem::forget(responder);
                    return Ok(());
                }
                let mut sessions = s::SessionCapabilities::new();
                if a.offers.resume {
                    sessions = sessions.resume(s::SessionResumeCapabilities::new());
                }
                if a.offers.close {
                    sessions = sessions.close(s::SessionCloseCapabilities::new());
                }
                let can = s::AgentCapabilities::new()
                    .load_session(a.offers.load)
                    .session_capabilities(sessions);
                let info = a.offers.version.map(|v| s::Implementation::new("fake", v));
                responder.respond(
                    s::InitializeResponse::new(request.protocol_version)
                        .agent_capabilities(can)
                        .agent_info(info),
                )
            },
            on_receive_request!(),
        )
        .on_receive_request(
            async move |_: s::NewSessionRequest,
                        responder: v1::Responder<s::NewSessionResponse>,
                        _cx| {
                let session = b.next_session();
                b.note(format!("new {session}"));
                responder.respond(s::NewSessionResponse::new(session))
            },
            on_receive_request!(),
        )
        .on_receive_request(
            async move |request: s::ResumeSessionRequest,
                        responder: v1::Responder<s::ResumeSessionResponse>,
                        cx: v1::ConnectionTo<Client>| {
                let resumes = format!("resume {}", request.session_id);
                let opened = c.opening("resume", &request.session_id);
                let reopens = c.stalls(Stall::Reopen) && c.count(&resumes) == 2;
                let stalled = (c.stalls(Stall::Open) || reopens).then(|| c.stalled());
                cx.spawn(async move {
                    if let Some(stalled) = stalled {
                        let _ = stalled.await;
                    }
                    let opened = opened.map(|()| s::ResumeSessionResponse::new());
                    responder.respond_with_result(opened)
                })
            },
            on_receive_request!(),
        )
        .on_receive_request(
            async move |request: s::LoadSessionRequest,
                        responder: v1::Responder<s::LoadSessionResponse>,
                        cx: v1::ConnectionTo<Client>| {
                let opened = d.opening("load", &request.session_id);
                // Its history, replayed before the answer.
                for said in [
                    s::SessionUpdate::UserMessageChunk,
                    s::SessionUpdate::AgentMessageChunk,
                ] {
                    let update = said(s::ContentChunk::new("earlier".into()));
                    let session = request.session_id.clone();
                    cx.send_notification(s::SessionNotification::new(session, update))?;
                }
                responder.respond_with_result(opened.map(|()| s::LoadSessionResponse::new()))
            },
            on_receive_request!(),
        )
        .on_receive_request(
            async move |request: s::CloseSessionRequest,
                        responder: v1::Responder<s::CloseSessionResponse>,
                        _cx| {
                e.note(format!("close {}", request.session_id));
                if e.offers.hangs {
                    std::mem::forget(responder);
                    return Ok(());
                }
                responder.respond(s::CloseSessionResponse::new())
            },
            on_receive_request!(),
        )
        .on_receive_request(
            async move |request: s::PromptRequest,
                        responder: v1::Responder<s::PromptResponse>,
                        cx: v1::ConnectionTo<Client>| {
                let grok = request
                    .meta
                    .as_ref()
                    .and_then(|m| m.get("promptId"))
                    .cloned();
                let text: String = request
                    .prompt
                    .into_iter()
                    .filter_map(|block| match block {
                        s::ContentBlock::Text(text) => Some(text.text),
                        _ => None,
                    })
                    .collect();
                let session = request.session_id;
                let tell = |update| {
                    let update = s::SessionNotification::new(session.clone(), update);
                    cx.send_notification(update)
                };
                chatter().into_iter().try_for_each(tell)?;
                if let Some(error) = f.refusal("prompt") {
                    f.note(format!("refused {session}"));
                    return responder.respond_with_error(error);
                }
                f.prompted(&session, [text.clone()]);
                if f.stalls(Stall::Crash) {
                    std::mem::forget(responder);
                    f.crash();
                    return Ok(());
                }
                f.offers.shows.map_or(Ok(()), |shows| tell(shows()))?;
                let (fake, held) = (f.clone(), f.held_turn());
                let steered = f.offers.steers.then(|| {
                    let (end, ended) = oneshot::channel();
                    let mut running = f.running.lock().unwrap();
                    if let Some(earlier) = running.insert(session.to_string(), end) {
                        let _ = earlier.send(());
                    }
                    ended
                });
                let (answering, answers) = (session.clone(), cx.clone());
                cx.clone().spawn(async move {
                    if let Some(prompt_id) = grok {
                        super::grok::decide(&fake, &cx, &session.to_string(), &text, prompt_id)
                            .await?;
                    }
                    if fake.offers.ask {
                        let call = s::ToolCallUpdateFields::new()
                            .title("Run ls")
                            .kind(s::ToolKind::Execute)
                            .raw_input(json!({ "command": "ls" }));
                        let options = vec![
                            s::PermissionOption::new(
                                "allow_once",
                                "Allow",
                                s::PermissionOptionKind::AllowOnce,
                            ),
                            s::PermissionOption::new(
                                "reject_once",
                                "Reject",
                                s::PermissionOptionKind::RejectOnce,
                            ),
                        ];
                        let ask = s::RequestPermissionRequest::new(
                            session,
                            s::ToolCallUpdate::new("call_1", call),
                            options,
                        );
                        fake.note(match cx.send_request(ask).block_task().await?.outcome {
                            s::RequestPermissionOutcome::Selected(chosen) => {
                                format!("chose {}", chosen.option_id)
                            }
                            _ => "cancelled".into(),
                        });
                    }
                    let ended_early = match (held, steered) {
                        (Some(held), Some(steered)) => matches!(
                            future::select(held, steered).await,
                            future::Either::Right((Ok(()), _))
                        ),
                        (Some(held), None) => {
                            let _ = held.await;
                            false
                        }
                        (None, _) => false,
                    };
                    if fake.offers.steers && !ended_early {
                        let words = format!("answer to {text}");
                        let said =
                            s::SessionUpdate::AgentMessageChunk(s::ContentChunk::new(words.into()));
                        answers.send_notification(s::SessionNotification::new(answering, said))?;
                    }
                    let failure = fake.failure.lock().unwrap().take();
                    responder.respond_with_result(match failure {
                        Some(error) => Err(error),
                        None => Ok(s::PromptResponse::new(s::StopReason::EndTurn)),
                    })
                })
            },
            on_receive_request!(),
        )
}

fn speak_v2(fake: Arc<Fake>) -> impl ConnectTo<Client> {
    use v2::schema as s;
    let (a, b, c, d, f) = (fake.clone(), fake.clone(), fake.clone(), fake.clone(), fake);
    Agent
        .v2()
        .on_receive_request(
            async move |_: s::InitializeRequest,
                        responder: v2::Responder<s::InitializeResponse>,
                        _cx| {
                a.note("initialize");
                let can = s::AgentCapabilities::new().session(s::SessionCapabilities::new());
                let info = s::Implementation::new("fake", "1");
                responder.respond(
                    s::InitializeResponse::new(ProtocolVersion::V2, info).capabilities(can),
                )
            },
            on_receive_request!(),
        )
        .on_receive_request(
            async move |_: s::NewSessionRequest,
                        responder: v2::Responder<s::NewSessionResponse>,
                        _cx| {
                let session = b.next_session();
                b.note(format!("new {session}"));
                responder.respond(s::NewSessionResponse::new(session))
            },
            on_receive_request!(),
        )
        .on_receive_request(
            async move |request: s::ResumeSessionRequest,
                        responder: v2::Responder<s::ResumeSessionResponse>,
                        _cx| {
                let opened = c.opening("resume", &request.session_id);
                responder.respond_with_result(opened.map(|()| s::ResumeSessionResponse::new()))
            },
            on_receive_request!(),
        )
        .on_receive_request(
            async move |request: s::CloseSessionRequest,
                        responder: v2::Responder<s::CloseSessionResponse>,
                        _cx| {
                d.note(format!("close {}", request.session_id));
                responder.respond(s::CloseSessionResponse::new())
            },
            on_receive_request!(),
        )
        .on_receive_request(
            async move |request: s::PromptRequest,
                        responder: v2::Responder<s::PromptResponse>,
                        cx: v2::ConnectionTo<Client>| {
                let text = request.prompt.into_iter().filter_map(|block| match block {
                    s::ContentBlock::Text(text) => Some(text.text),
                    _ => None,
                });
                if let Some(error) = f.refusal("prompt") {
                    f.note(format!("refused {}", request.session_id));
                    return responder.respond_with_error(error);
                }
                f.prompted(&request.session_id, text);
                if f.stalls(Stall::Prompt) {
                    std::mem::forget(responder);
                    return Ok(());
                }
                if f.stalls(Stall::Crash) {
                    std::mem::forget(responder);
                    f.crash();
                    return Ok(());
                }
                let (fake, held, session) = (f.clone(), f.held_turn(), request.session_id);
                let asked = session.clone();
                let state = move |state| {
                    s::UpdateSessionNotification::new(
                        session.clone(),
                        s::SessionUpdate::StateUpdate(state),
                    )
                };
                cx.send_notification(state(s::StateUpdate::Running(s::RunningStateUpdate::new())))?;
                responder.respond(s::PromptResponse::new("message_1"))?;
                cx.clone().spawn(async move {
                    if fake.offers.ask {
                        let call = s::ToolCallUpdate::new("call_1")
                            .kind(s::ToolKind::Execute)
                            .raw_input(json!({ "command": "ls" }));
                        let options = vec![
                            s::PermissionOption::new(
                                "allow_once",
                                "Allow",
                                s::PermissionOptionKind::AllowOnce,
                            ),
                            s::PermissionOption::new(
                                "reject_once",
                                "Reject",
                                s::PermissionOptionKind::RejectOnce,
                            ),
                        ];
                        let ask = s::RequestPermissionRequest::new(asked, "Run ls", options)
                            .subject(s::RequestPermissionSubject::from(call));
                        fake.note(match cx.send_request(ask).block_task().await?.outcome {
                            s::RequestPermissionOutcome::Selected(chosen) => {
                                format!("chose {}", chosen.option_id)
                            }
                            _ => "cancelled".into(),
                        });
                    }
                    if let Some(held) = held {
                        let _ = held.await;
                    }
                    let idle = s::IdleStateUpdate::new().stop_reason(s::StopReason::EndTurn);
                    cx.send_notification(state(s::StateUpdate::Idle(idle)))
                })
            },
            on_receive_request!(),
        )
}
