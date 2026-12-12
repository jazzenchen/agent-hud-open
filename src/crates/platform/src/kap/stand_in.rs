//! A stand-in for Kimi Code's KAP server, for tests: it registers itself in
//! a Kimi folder of the test's own, as the desktop app does, with a key of
//! its own, and answers each request with what the test says. No real Kimi
//! data, key or program is touched.
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

/// The key a stand-in takes.
pub const TOKEN: &str = "stand-in-token";

/// One request a stand-in was sent.
#[derive(Clone, Debug)]
pub struct Request {
    pub method: String,
    pub path: String,
    /// Whether it carried the stand-in's key.
    pub keyed: bool,
    /// Any header that names a client kind or client of Kimi's own.
    pub client_headers: Vec<String>,
    pub body: Value,
}

type Answer = dyn Fn(&Request) -> (u16, Value) + Send + Sync;

pub struct StandIn {
    pub kimi_home: PathBuf,
    port: u16,
    requests: Arc<Mutex<Vec<Request>>>,
}

/// Kimi's envelope for `data`.
pub fn ok(data: Value) -> (u16, Value) {
    (200, json!({"code": 0, "msg": "success", "data": data}))
}

/// Kimi's envelope for a refusal with `code`.
pub fn refused(code: i64, msg: &str) -> (u16, Value) {
    (200, json!({"code": code, "msg": msg, "data": null}))
}

/// What a running desktop app answers: its guide, no workspaces, a new
/// session `session_new`, and every prompt run at once.
pub fn desktop(request: &Request) -> (u16, Value) {
    match (request.method.as_str(), request.path.as_str()) {
        ("GET", "/api/v1/kap.md") => (200, json!("# KAP")),
        ("GET", "/api/v1/workspaces") => ok(json!({"items": []})),
        ("POST", "/api/v1/sessions") => ok(json!({"id": "session_new", "activity": "idle"})),
        ("POST", path) if path.ends_with("/prompts") => ok(json!({
            "prompt_id": request.body["prompt_id"],
            "user_message_id": "m1",
            "status": "running",
            "content": request.body["content"],
            "created_at": "2026-12-03T00:00:00Z",
        })),
        ("POST", path) if path.ends_with(":archive") || path.ends_with(":restore") => {
            ok(json!({"archived": path.ends_with(":archive")}))
        }
        _ => refused(40401, "not found"),
    }
}

impl StandIn {
    /// Registers a server in `kimi_home` as `product`, answering with `answer`.
    pub fn start(
        kimi_home: &Path,
        product: &str,
        answer: impl Fn(&Request) -> (u16, Value) + Send + Sync + 'static,
    ) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let answer: Arc<Answer> = Arc::new(answer);
        let kept = requests.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                serve(stream, &*answer, &kept);
            }
        });
        let instances = kimi_home.join("server").join("instances");
        std::fs::create_dir_all(&instances).unwrap(); // plain directory
        std::fs::write(kimi_home.join("server.token"), format!("{TOKEN}\n")).unwrap();
        let file = json!({
            "server_id": format!("stand-in-{port}"),
            "pid": std::process::id(),
            "host": "127.0.0.1",
            "port": port,
            "started_at": 1,
            "heartbeat_at": 1,
            "product": product,
        });
        std::fs::write(instances.join(format!("{port}.json")), file.to_string()).unwrap();
        Self {
            kimi_home: kimi_home.to_owned(),
            port,
            requests,
        }
    }

    pub fn origin(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    /// The requests sent so far, but the guide's.
    pub fn requests(&self) -> Vec<Request> {
        let all = self.requests.lock().unwrap_or_else(PoisonError::into_inner);
        all.iter()
            .filter(|request| request.path != "/api/v1/kap.md")
            .cloned()
            .collect()
    }

    /// The prompts sent so far: session and text.
    pub fn prompts(&self) -> Vec<(String, String)> {
        self.requests()
            .into_iter()
            .filter(|request| request.path.ends_with("/prompts"))
            .map(|request| {
                let session = request.path.split('/').nth(4).unwrap_or_default();
                let text = request.body["content"][0]["text"]
                    .as_str()
                    .unwrap_or_default();
                (session.to_owned(), text.to_owned())
            })
            .collect()
    }
}

fn serve(stream: TcpStream, answer: &Answer, kept: &Mutex<Vec<Request>>) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut line = String::new();
    if reader.read_line(&mut line).unwrap_or(0) == 0 {
        return;
    }
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_owned();
    let path = parts.next().unwrap_or_default().to_owned();
    let (mut length, mut keyed, mut client_headers) = (0, false, Vec::new());
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header).unwrap_or(0) == 0 || header.trim().is_empty() {
            break;
        }
        let (name, value) = header.split_once(':').unwrap_or((&header, ""));
        let (name, value) = (name.trim().to_ascii_lowercase(), value.trim());
        match name.as_str() {
            "content-length" => length = value.parse().unwrap_or(0),
            "authorization" => keyed = value == format!("Bearer {TOKEN}"),
            name if name.starts_with("x-kimi") => client_headers.push(name.to_owned()),
            _ => {}
        }
    }
    let mut body = vec![0; length];
    let _ = reader.read_exact(&mut body);
    let request = Request {
        method,
        path,
        keyed,
        client_headers,
        body: serde_json::from_slice(&body).unwrap_or(Value::Null),
    };
    kept.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(request.clone());
    let (status, value) = if keyed {
        answer(&request)
    } else {
        (401, json!({"code": 40101, "msg": "Unauthorized"}))
    };
    let body = value.to_string();
    let mut stream = stream;
    let _ = write!(
        stream,
        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}
