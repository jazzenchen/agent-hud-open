//! The client against a server that answers as Antigravity's skill says it
//! does. No Antigravity, token or conversation of the person's is touched.
use super::*;
use reqwest::header::HeaderValue;
use std::{
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    sync::{Arc, Mutex},
};

const ID: &str = "11111111-2222-4333-8444-555555555555";
const TOKEN: &str = "stand-in-token";

/// What the server does with a write.
#[derive(Clone, Copy, PartialEq)]
enum Writes {
    Answered,
    /// It does it, and its answer is lost.
    Lost,
    /// It does nothing, and its answer is lost.
    Dropped,
    /// It answers with what is no conversation, having done it.
    Unreadable,
    Refused,
}

struct Kept {
    archived: bool,
    run_state: &'static str,
    writes: Writes,
    /// Each request: its method and body.
    asked: Vec<(String, Value)>,
}

/// A server with one conversation, and the address it answers at.
#[derive(Clone)]
struct Server {
    kept: Arc<Mutex<Kept>>,
    port: u16,
}

impl Server {
    fn start(run_state: &'static str, writes: Writes) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let kept = Arc::new(Mutex::new(Kept {
            archived: false,
            run_state,
            writes,
            asked: Vec::new(),
        }));
        let server = Self { kept, port };
        let serving = server.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                serving.serve(stream);
            }
        });
        server
    }

    fn door(&self, token: &'static str) -> Endpoint {
        Endpoint {
            scheme: "http",
            port: self.port,
            pid: 1,
            csrf: HeaderValue::from_static(token),
            client: "antigravity",
        }
    }

    fn client(&self) -> Conversations {
        Conversations::over(vec![self.door(TOKEN)], true)
    }

    fn asked(&self) -> Vec<String> {
        let kept = self.kept.lock().unwrap();
        kept.asked
            .iter()
            .map(|(method, _)| method.clone())
            .collect()
    }

    fn serve(&self, mut stream: TcpStream) {
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let (mut path, mut length, mut headers) = (String::new(), 0, Vec::new());
        reader.read_line(&mut path).unwrap();
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let line = line.trim().to_ascii_lowercase();
            if line.is_empty() {
                break;
            }
            if let Some(value) = line.strip_prefix("content-length:") {
                length = value.trim().parse().unwrap();
            }
            headers.push(line);
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body).unwrap();
        let body: Value = serde_json::from_slice(&body).unwrap();
        let told = |wanted: &str| headers.iter().any(|header| header == wanted);
        let service = path.strip_prefix("POST /product.v1.ConversationService/");
        let method = service.and_then(|rest| rest.split(' ').next());
        let (status, answer) = if !told(&format!("x-antigravity-csrf-token: {TOKEN}")) {
            (
                401,
                json!({"code":"unauthenticated","message":"bad token"}).to_string(),
            )
        } else if !told("connect-protocol-version: 1") {
            (
                400,
                json!({"code":"invalid_argument","message":"version"}).to_string(),
            )
        } else if let Some(method) = method {
            match self.answer(method, &body) {
                Some(answer) => answer,
                // The connection closes with no answer.
                None => return,
            }
        } else {
            (404, "404 page not found".to_owned())
        };
        let _ = write!(
            stream,
            "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}",
            answer.len()
        );
    }

    fn answer(&self, method: &str, body: &Value) -> Option<(u16, String)> {
        let mut kept = self.kept.lock().unwrap();
        kept.asked.push((method.to_owned(), body.clone()));
        if body["conversationId"] != ID {
            let error = json!({"code":"not_found","message":"no such conversation"});
            return Some((404, error.to_string()));
        }
        if method == "UpdateConversation" {
            let archived = body["annotations"]["archived"].as_bool().unwrap();
            if kept.writes == Writes::Refused {
                let error = json!({"code":"failed_precondition","message":"not while syncing"});
                return Some((400, error.to_string()));
            }
            if kept.writes != Writes::Dropped {
                kept.archived = archived;
            }
            match kept.writes {
                Writes::Lost | Writes::Dropped => return None,
                Writes::Unreadable => return Some((200, "<html>".into())),
                _ => {}
            }
        }
        // As protobuf writes JSON: what is false is left out.
        let mut annotations = json!({"title":"A title"});
        if kept.archived {
            annotations["archived"] = json!(true);
        }
        let state = json!({"runState":kept.run_state,"summary":"s"});
        let conversation = json!({"id":ID,"metadata":{},"annotations":annotations,"state":state});
        Some((200, conversation.to_string()))
    }
}

const IDLE: &str = "RUN_STATE_IDLE";
const GET: &str = "GetConversation";
const UPDATE: &str = "UpdateConversation";

#[test]
fn a_conversation_is_looked_at_then_archived_and_restored_once() {
    let server = Server::start(IDLE, Writes::Answered);
    let client = server.client();
    assert_eq!(client.archive(ID, true), Outcome::Done);
    assert_eq!(client.archive(ID, true), Outcome::Done, "it is already");
    assert_eq!(client.archive(ID, false), Outcome::Done);
    assert!(!server.kept.lock().unwrap().archived);
    assert_eq!(server.asked(), [GET, UPDATE, GET, GET, UPDATE]);
    let kept = server.kept.lock().unwrap();
    // Nothing else of the conversation is written.
    assert_eq!(
        kept.asked[1].1,
        json!({"conversationId":ID,"annotations":{"archived":true}})
    );
}

#[test]
fn one_whose_turn_runs_is_left_for_later_and_still_restored() {
    for running in ["RUN_STATE_RUNNING", "RUN_STATE_CANCELLING"] {
        let server = Server::start(running, Writes::Answered);
        assert_eq!(server.client().archive(ID, true), Outcome::Running);
        assert_eq!(server.asked(), [GET]);
        server.kept.lock().unwrap().archived = true;
        assert_eq!(server.client().archive(ID, false), Outcome::Done);
    }
}

#[test]
fn a_lost_answer_is_settled_by_looking_and_never_by_writing_again() {
    for (writes, came) in [
        (Writes::Lost, Outcome::Done),
        (Writes::Unreadable, Outcome::Done),
        (Writes::Dropped, Outcome::NoAnswer),
    ] {
        let server = Server::start(IDLE, writes);
        assert_eq!(server.client().archive(ID, true), came);
        assert_eq!(server.asked(), [GET, UPDATE, GET]);
    }
}

#[test]
fn its_refusals_and_what_it_does_not_have_are_told_apart() {
    let server = Server::start(IDLE, Writes::Refused);
    assert_eq!(
        server.client().archive(ID, true),
        Outcome::Refused("not while syncing".into())
    );
    let other = ID.replace('5', "6");
    assert_eq!(server.client().archive(&other, true), Outcome::Unknown);
    assert_eq!(server.client().archive("../x", true), Outcome::Unknown);
    assert_eq!(server.asked(), [GET, UPDATE, GET]);
    // A wrong token, or nothing there: the app runs, and did not answer.
    let wrong = Conversations::over(vec![server.door("other")], true);
    assert_eq!(wrong.archive(ID, true), Outcome::NoAnswer);
    let none = Conversations::over(Vec::new(), true);
    assert_eq!(none.archive(ID, true), Outcome::NoAnswer);
    let off = Conversations::over(Vec::new(), false);
    assert_eq!(off.archive(ID, true), Outcome::NotRunning);
}

/// An Antigravity from before the service answers its documented address with
/// a page that is not there.
#[test]
fn an_antigravity_without_the_service_is_too_old() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut request = [0; 4096];
            let _ = stream.read(&mut request);
            let _ = stream.write_all(
                b"HTTP/1.1 404 X\r\nContent-Length: 18\r\nConnection: close\r\n\r\n404 page not found",
            );
        }
    });
    let server = Server::start(IDLE, Writes::Answered);
    let door = Endpoint {
        port,
        ..server.door(TOKEN)
    };
    let old = Conversations::over(vec![door], true);
    assert_eq!(old.archive(ID, true), Outcome::TooOld);
}

/// The token goes only to ports the server itself listens on, the one its
/// file names first.
#[test]
fn only_the_servers_own_ports_are_asked() {
    let server = running::Server::of(7, "token", Some(57399));
    let at = |ports: &[u16]| {
        let doors = doors(&server, ports);
        let doors = doors.into_iter().map(|door| (door.scheme, door.port));
        doors.collect::<Vec<_>>()
    };
    assert_eq!(at(&[57398, 57399]), [("http", 57399), ("https", 57398)]);
    assert_eq!(at(&[57398]), [("https", 57398)], "not a port it left");
    assert!(at(&[]).is_empty());
}
