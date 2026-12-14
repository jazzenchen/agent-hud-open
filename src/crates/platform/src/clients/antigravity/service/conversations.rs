//! Antigravity's `ConversationService`, as its own `conversations` skill
//! documents it for "scripts, plugins, and automations": archiving a
//! conversation and restoring it, in the desktop app's language server.
//!
//! It is asked only as a person archives or restores a conversation, having
//! read there which way it goes: that is their choice for this one request,
//! so the language server's switch, which is for messages
//! (`agents::access`, `Use::LocalService`), does not decide it. Nothing else
//! comes in here, and nothing found here is kept for anyone else.
//!
//! Read in the server of Antigravity 2.39 on 2026-12-13 and not tried on one
//! that runs: the tests play it as its skill describes it.
use super::{running, Endpoint, Unanswered};
use reqwest::{
    blocking::{Client, Response},
    header::HeaderValue,
};
use serde_json::{json, Value};
use std::{io::Read, time::Duration};

/// The service, under the name its skill gives.
const SERVICE: &str = "product.v1.ConversationService";
/// The most of an answer that is read: a conversation's title and state.
const MOST: u64 = 1024 * 1024;

/// What came of archiving or restoring one conversation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Done,
    /// A turn of it runs, so it was left as it is.
    Running,
    /// The desktop app does not run.
    NotRunning,
    /// The app runs, and nothing says what became of it.
    NoAnswer,
    /// The app has no such conversation.
    Unknown,
    /// This Antigravity has no such service.
    TooOld,
    /// The app would not, in its own words.
    Refused(String),
}

/// The desktop app's server as it runs now, looked for once.
pub(crate) struct Conversations {
    http: Option<Client>,
    /// The addresses it may answer at, the documented one first.
    doors: Vec<Endpoint>,
    runs: bool,
}

/// A conversation, as far as it matters here.
struct Found {
    archived: bool,
    running: bool,
}

/// What asking one address for a conversation came to.
enum Looked {
    Found(Found),
    /// The service answered: it has none by this id.
    Unknown,
    TooOld,
    /// Not the service, or no answer.
    Nothing,
}

impl Conversations {
    /// Whether the desktop app runs, by its process alone.
    pub(crate) fn app_runs() -> bool {
        running::app_runs()
    }

    /// Finds the desktop app's server. Its command line's and its IDE's have
    /// conversations of their own.
    pub(crate) fn find() -> Self {
        let mut servers = running::look().unwrap_or_default();
        servers.retain(|server| server.client == agent_hud_agents::antigravity::AGENT.id);
        let doors = servers.iter().flat_map(|server| {
            let ports = crate::os::listening_ports(server.pid).unwrap_or_default();
            doors(server, &ports)
        });
        Self::over(doors.collect(), !servers.is_empty())
    }

    fn over(doors: Vec<Endpoint>, runs: bool) -> Self {
        let http = Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            // Its certificate is its own, for this computer alone.
            .danger_accept_invalid_certs(true)
            .connect_timeout(Duration::from_secs(1))
            .timeout(Duration::from_secs(5))
            .build();
        Self {
            http: http.ok(),
            doors,
            runs,
        }
    }

    /// Archives the conversation `id`, or restores it. It is looked at
    /// first, and the one write goes once to the address that has it: an
    /// answer that cannot be read is settled by looking again.
    pub(crate) fn archive(&self, id: &str, archived: bool) -> Outcome {
        if !self.runs {
            return Outcome::NotRunning;
        }
        if !crate::hooks::origins::is_uuid(id) {
            return Outcome::Unknown;
        }
        let mut without = Outcome::NoAnswer;
        for door in &self.doors {
            match self.look(door, id) {
                Looked::Found(now) if now.archived == archived => return Outcome::Done,
                Looked::Found(now) if archived && now.running => return Outcome::Running,
                Looked::Found(_) => return self.write(door, id, archived),
                Looked::Unknown => return Outcome::Unknown,
                Looked::TooOld => without = Outcome::TooOld,
                Looked::Nothing => {}
            }
        }
        without
    }

    fn look(&self, door: &Endpoint, id: &str) -> Looked {
        let asked = json!({ "conversationId": id });
        match self.ask(door, "GetConversation", &asked) {
            Ok(Ok(found)) if found["id"] == id => Looked::Found(Found::read(&found)),
            Ok(Err(refused)) if refused.code == "not_found" => Looked::Unknown,
            Ok(Err(refused)) if refused.code == "unimplemented" => Looked::TooOld,
            // An address of the server's that has this service nowhere.
            Ok(Err(refused)) if refused.code.is_empty() && refused.status == 404 => {
                match door.scheme {
                    "http" => Looked::TooOld,
                    _ => Looked::Nothing,
                }
            }
            _ => Looked::Nothing,
        }
    }

    fn write(&self, door: &Endpoint, id: &str, archived: bool) -> Outcome {
        let asked = json!({ "conversationId": id, "annotations": { "archived": archived } });
        match self.ask(door, "UpdateConversation", &asked) {
            Ok(Ok(now)) if now["id"] == id && Found::read(&now).archived == archived => {
                Outcome::Done
            }
            Ok(Err(refused)) if refused.code == "not_found" => Outcome::Unknown,
            Ok(Err(refused)) if refused.certain() => Outcome::Refused(refused.message),
            Err(Unanswered::NotSent(_)) => Outcome::NoAnswer,
            // It may have been done all the same: the conversation says.
            _ => match self.look(door, id) {
                Looked::Found(now) if now.archived == archived => Outcome::Done,
                _ => Outcome::NoAnswer,
            },
        }
    }

    /// One request to one address: its answer, or its refusal.
    fn ask(
        &self,
        door: &Endpoint,
        method: &str,
        params: &Value,
    ) -> Result<Result<Value, Refusal>, Unanswered> {
        let Endpoint { scheme, port, .. } = door;
        let Some(http) = &self.http else {
            return Err(Unanswered::NotSent("no client".into()));
        };
        let sent = http
            .post(format!("{scheme}://127.0.0.1:{port}/{SERVICE}/{method}"))
            .header("Connect-Protocol-Version", "1")
            .header("x-antigravity-csrf-token", door.csrf.clone())
            .json(params)
            .send();
        let response = sent.map_err(|error| match error.is_connect() {
            true => Unanswered::NotSent("no connection".into()),
            false => Unanswered::Unconfirmed("no answer".into()),
        })?;
        let status = response.status();
        let body = read(response);
        Ok(match status.is_success() {
            true => Ok(body),
            false => Err(Refusal::read(status.as_u16(), &body)),
        })
    }
}

/// The addresses of one server among the `ports` it listens on: first the
/// plain HTTP one its skill documents, which the server's own file names.
/// Its token goes to no other.
fn doors(server: &running::Server, ports: &[u16]) -> Vec<Endpoint> {
    let Ok(mut csrf) = HeaderValue::from_str(&server.token) else {
        return Vec::new();
    };
    csrf.set_sensitive(true);
    let door = |scheme, port| Endpoint {
        scheme,
        port,
        pid: server.pid,
        csrf: csrf.clone(),
        client: server.client,
    };
    let (plain, others): (Vec<u16>, Vec<u16>) =
        ports.iter().partition(|port| server.http == Some(**port));
    let plain = plain.into_iter().map(|port| door("http", port));
    let others = others.into_iter().map(|port| door("https", port));
    plain.chain(others).collect()
}

impl Found {
    fn read(conversation: &Value) -> Self {
        Self {
            // A protobuf field left out is false.
            archived: conversation["annotations"]["archived"] == true,
            running: matches!(
                conversation["state"]["runState"].as_str(),
                Some("RUN_STATE_RUNNING" | "RUN_STATE_CANCELLING")
            ),
        }
    }
}

/// A Connect error: its code, empty where the answer was none of the
/// service's, and what it says.
struct Refusal {
    status: u16,
    code: String,
    message: String,
}

impl Refusal {
    fn read(status: u16, body: &Value) -> Self {
        let text = |key: &str| body[key].as_str().unwrap_or_default();
        Self {
            status,
            code: text("code").into(),
            message: text("message").chars().take(300).collect(),
        }
    }
    /// Whether it says that nothing was done.
    fn certain(&self) -> bool {
        matches!(
            self.code.as_str(),
            "invalid_argument"
                | "failed_precondition"
                | "permission_denied"
                | "unauthenticated"
                | "resource_exhausted"
                | "unimplemented"
        )
    }
}

/// An answer's JSON; null where it is none.
fn read(response: Response) -> Value {
    let mut bytes = Vec::new();
    let read = response.take(MOST).read_to_end(&mut bytes);
    read.ok()
        .and_then(|_| serde_json::from_slice(&bytes).ok())
        .unwrap_or(Value::Null)
}

#[cfg(test)]
mod tests;
