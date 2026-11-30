//! Session activity and recent terminal events from the paired local service.
use super::{api::LocalApi, *};
use agent_hud_core::mausbot::Data;
use chrono::{SecondsFormat, Utc};
use reqwest::Method;
use std::time::Duration;

pub fn read_presence(data: &Path, started_at: i64, ledger: &mut super::Ledger) -> Option<Data> {
    let pairing = Pairing::read(&pairing_path(data)).ok()??;
    if !pairing.shared_tools {
        return None;
    }
    let fleet = (!pairing.paused).then(|| read_fleet(&pairing)).flatten();
    let mut status = from_fleet(&pairing, fleet.as_ref());
    if status.detected {
        enrich_completions(&pairing, &mut status.sessions, started_at);
        status.turns = ledger.read(&pairing);
        status.apply_usage();
    }
    Some(status)
}

fn from_fleet(pairing: &Pairing, fleet: Option<&Value>) -> Data {
    let bots = fleet.and_then(|fleet| fleet["bots"].as_array());
    let mut sessions = Vec::new();
    for bot in bots.into_iter().flatten() {
        let Some(bot_id) = bot["id"].as_str().filter(|value| id(value)) else {
            continue;
        };
        let active = bot["threadId"].as_str();
        let tasks = bot["tasks"].as_array().into_iter().flatten();
        let top = active.filter(|active| !tasks.clone().any(|task| task["threadId"] == *active));
        for task in tasks.chain(top.map(|_| bot)) {
            let Some(thread) = task["threadId"].as_str().filter(|value| id(value)) else {
                continue;
            };
            let Some(at) = at(task) else { continue };
            let state = match task["activity"].as_str() {
                Some("waiting-on-you") => "waiting",
                Some("working") => "running",
                _ if task["busy"] == true => "running",
                _ => "idle",
            };
            let id = format!("mausbot:{bot_id}/{thread}");
            sessions.push(json!({
                "id":id, "source":CLIENT, "clientId":CLIENT,
                "title":task["title"].as_str().or(bot["name"].as_str()).unwrap_or("MausBot"),
                "client":bot["name"].as_str().unwrap_or("MausBot"),
                "model":task["modelSelection"]["model"].as_str().unwrap_or_default(),
                "cwd":task["cwd"], "updatedAt":at, "state":state,
                "tokens":0,"cost":null,"contextPercent":null,"logPath":null,"parentId":null,
                "usageStatus":"unavailable",
                "navigationTarget":agent_hud_agents::session_target(CLIENT, &id, None, None),
            }));
        }
    }
    Data {
        enabled: !pairing.paused,
        detected: bots.is_some(),
        sessions,
        turns: None,
    }
}

fn enrich_completions(pairing: &Pairing, sessions: &mut [Value], started_at: i64) {
    let Ok(api) = LocalApi::with_timeout(&pairing.url, Duration::from_millis(250)) else {
        return;
    };
    let since = started_at.max(Utc::now().timestamp_millis() - 30_000);
    let mut recent = sessions
        .iter_mut()
        .filter(|session| {
            session["state"] == "idle"
                && session["updatedAt"]
                    .as_str()
                    .and_then(|at| chrono::DateTime::parse_from_rfc3339(at).ok())
                    .is_some_and(|at| at.timestamp_millis() >= since)
        })
        .collect::<Vec<_>>();
    recent.sort_by(|a, b| b["updatedAt"].as_str().cmp(&a["updatedAt"].as_str()));
    for session in recent.into_iter().take(6) {
        let facts = (|| {
            let thread = session["navigationTarget"]["id"].as_str()?;
            let path = format!("api/threads/{thread}/messages?limit=8");
            let page: Value = api
                .request(Method::GET, &path)
                .bearer_auth(&pairing.session_token)
                .send()
                .ok()?
                .error_for_status()
                .ok()?
                .json()
                .ok()?;
            completion(&page, since)
        })();
        if let Some(facts) = facts {
            session["liveFacts"] = facts;
        }
    }
}

fn completion(page: &Value, since: i64) -> Option<Value> {
    let row = page["messages"].as_array()?.iter().rev().find(|row| {
        row["role"] == "bot" && row["turnTerminal"] == true && row["turnSucceeded"].is_boolean()
    })?;
    let turn = row["turnId"].as_str()?;
    let ended = row["turnCompletedAt"].as_i64().filter(|at| *at >= since)?;
    let at = chrono::DateTime::<Utc>::from_timestamp_millis(ended)?
        .to_rfc3339_opts(SecondsFormat::Millis, true);
    Some(json!({
        "turnId":turn, "endedAt":at,
        "outcome":if row["turnSucceeded"] == true {"completed"} else {"failed"},
    }))
}

fn read_fleet(pairing: &Pairing) -> Option<Value> {
    let api = LocalApi::with_timeout(&pairing.url, Duration::from_millis(750)).ok()?;
    api.request(Method::GET, "api/bots?messages=0")
        .bearer_auth(&pairing.session_token)
        .send()
        .ok()?
        .error_for_status()
        .ok()?
        .json()
        .ok()
}

fn at(task: &Value) -> Option<String> {
    ["updatedAt", "turnStartedAt", "createdAt"]
        .iter()
        .find_map(|field| chrono::DateTime::<Utc>::from_timestamp_millis(task[*field].as_i64()?))
        .map(|at| at.to_rfc3339_opts(SecondsFormat::Millis, true))
}
