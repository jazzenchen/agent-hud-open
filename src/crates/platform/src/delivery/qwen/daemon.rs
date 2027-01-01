//! Qwen Code's own daemon, `qwen serve`, as its protocol document describes
//! it for other programs (docs/developers/qwen-serve-protocol.md), started
//! for one errand in one folder and ended with it.
//!
//! It listens on loopback and takes a key made up for this one process
//! (`--require-auth`): without one any program here could have it run
//! commands. It starts in Qwen's safe mode, so none of the person's MCP
//! servers, hooks or extensions start with it.
//!
//! Tried on 2026-12-13 with 0.24.3 and 0.28.6 in a home of its own: it
//! listens after about a second, and ends within two once told to, its own
//! child too.
use super::super::{
    driver::{Came, Cannot},
    process::{CommandPlan, Errand},
    starts::{plan, StartConfig},
};
use reqwest::blocking::{Client, RequestBuilder};
use serde_json::{json, Value};
use std::{
    path::Path,
    time::{Duration, Instant},
};

/// How long it has to listen, and then to do what it is asked.
const LISTENS_WITHIN: Duration = Duration::from_secs(20);
const ANSWERS_WITHIN: Duration = crate::delivery::DELIVERY_TIMEOUT;
/// The first version whose daemon archives.
const SINCE: &str = "0.20.0";
/// The most sessions it takes at once.
const TOGETHER: usize = 100;

pub(super) struct Daemon {
    origin: String,
    key: String,
    http: Client,
    /// Whether it takes `requireIdle` (`session_archive_idle_guard`).
    guards: bool,
    /// Ends the daemon as this is dropped; none where a test plays it.
    _errand: Option<Errand>,
}

/// How the daemon is started in `folder`, with `key` as its key.
pub(super) fn serve(config: &StartConfig, program: &Path, folder: &Path, key: &str) -> CommandPlan {
    let arguments = ["serve", "--hostname", "127.0.0.1", "--port", "0"].into_iter();
    let arguments = arguments
        .chain(["--no-web", "--require-auth", "--workspace"])
        .map(str::to_owned)
        .chain([folder.to_string_lossy().into_owned()]);
    let mut plan = plan(config, program, arguments.collect(), Some(folder), 0);
    plan.environment
        .insert("QWEN_SERVER_TOKEN".into(), key.into());
    plan.environment
        .insert("QWEN_CODE_SAFE_MODE".into(), "1".into());
    plan
}

/// The address in the line it prints once it listens.
pub(super) fn listens_at(line: &str) -> Option<String> {
    let (_, rest) = line.split_once("http://127.0.0.1:")?;
    let digits = rest.find(|c: char| !c.is_ascii_digit());
    let port: u16 = rest[..digits.unwrap_or(rest.len())].parse().ok()?;
    Some(format!("http://127.0.0.1:{port}"))
}

impl Daemon {
    /// Starts `program`'s daemon for the sessions of `folder`; else what
    /// came of the sessions it was to be asked about.
    pub fn start(config: &StartConfig, program: &Path, folder: &Path) -> Result<Self, Came> {
        let key = uuid::Uuid::new_v4().simple().to_string();
        let errand = Errand::start(&serve(config, program, folder, &key));
        let errand = errand.map_err(|_| Came::NO_ANSWER)?;
        let origin = errand.says(LISTENS_WITHIN, listens_at);
        let origin = origin.map_err(|silent| Came::not_started(program, SINCE, silent))?;
        Self::over(origin, key, Some(errand))
    }

    pub(super) fn over(origin: String, key: String, errand: Option<Errand>) -> Result<Self, Came> {
        let http = Client::builder()
            // Loopback only: no proxy the system names may see the key.
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(ANSWERS_WITHIN)
            .build()
            .map_err(|_| Came::NO_ANSWER)?;
        let mut daemon = Self {
            origin,
            key,
            http,
            guards: false,
            _errand: errand,
        };
        let asked = daemon.http.get(format!("{}/capabilities", daemon.origin));
        let (_, about) = daemon.ask(asked).ok_or(Came::NO_ANSWER)?;
        let features = about["features"].as_array().ok_or(Came::NO_ANSWER)?;
        let has = |feature: &str| features.iter().any(|one| one == feature);
        if !has("session_archive") {
            return Err(Came::cannot(Cannot::NeedsUpdate));
        }
        daemon.guards = has("session_archive_idle_guard");
        Ok(daemon)
    }

    /// Archives `ids`, or restores them: what came of each, in their order.
    /// Both can be asked twice, so an answer that got lost is asked for
    /// again later.
    pub fn pass(&self, ids: &[&str], archived: bool) -> Vec<Came> {
        let chunks = ids.chunks(TOGETHER);
        chunks
            .flat_map(|ids| match self.answer(ids, archived) {
                Some(answer) => ids.iter().map(|id| came(&answer, id)).collect(),
                None => vec![Came::NO_ANSWER; ids.len()],
            })
            .collect()
    }

    fn answer(&self, ids: &[&str], archived: bool) -> Option<Value> {
        let action = if archived { "archive" } else { "unarchive" };
        let mut body = json!({ "sessionIds": ids });
        if archived && self.guards {
            body["requireIdle"] = json!(true);
        }
        let deadline = Instant::now() + ANSWERS_WITHIN;
        loop {
            let post = self.http.post(format!("{}/sessions/{action}", self.origin));
            let (status, answer) = self.ask(post.json(&body))?;
            match status {
                200 => return Some(answer),
                // It listens a moment before it is ready, and then does
                // nothing.
                503 if answer["code"] == "daemon_runtime_starting" && Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(200));
                }
                _ => return None,
            }
        }
    }

    fn ask(&self, request: RequestBuilder) -> Option<(u16, Value)> {
        let response = request.bearer_auth(&self.key).send().ok()?;
        let status = response.status().as_u16();
        Some((status, response.json().unwrap_or(Value::Null)))
    }
}

/// What the daemon's `answer` says came of `id`. It is always a success as a
/// whole; what it could not do is in `errors`, in words alone.
pub(super) fn came(answer: &Value, id: &str) -> Came {
    let names = |key: &str| {
        let ids = answer[key].as_array();
        ids.is_some_and(|ids| ids.iter().any(|one| one == id))
    };
    let done = ["archived", "alreadyArchived", "unarchived", "alreadyActive"];
    if done.into_iter().any(names) {
        return Came::Done;
    }
    if names("notFound") {
        return Came::REFUSED;
    }
    let mut errors = answer["errors"].as_array().into_iter().flatten();
    let Some(error) = errors.find(|error| error["sessionId"] == id) else {
        return Came::NO_ANSWER;
    };
    let words = error["error"].as_str().unwrap_or_default();
    if words.contains("already open in another") || words.contains("active or unconfirmed work") {
        Came::IN_USE
    } else if words.contains("could not be verified") || words.contains("still being released") {
        Came::NO_ANSWER
    } else {
        let words = words.chars().take(300).collect::<String>();
        Came::Refused {
            said: (!words.is_empty()).then_some(words),
        }
    }
}
