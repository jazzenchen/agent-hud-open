//! Resolve a proof from the installed chat runtime's persisted tool activity.
use super::*;
use chrono::Utc;
use std::time::{Duration, Instant};

#[cfg(test)]
#[path = "context_tests.rs"]
mod tests;

const NO_ORIGIN: &str =
    "Could not prove which MausBot conversation called this tool. No assignment was sent.";

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Route {
    pub reply: String,
    pub folder: Option<PathBuf>,
    pub operation: String,
    pub payload: String,
}

pub(super) fn authenticate(
    frame: &mut serde_json::Map<String, Value>,
    name: &str,
    pairing: Pairing,
    mount: Mount,
) -> Result<Option<Value>> {
    let tag = &mount.tag;
    if tag.len() != 24 || !tag.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f')) {
        return Err(NO_ORIGIN.into());
    }
    let prefix = SHARED_SERVER.replace('-', "_");
    let title = format!("{prefix}_{name}");
    let attach_title = format!("{prefix}_mausbot_context");
    let arguments = frame
        .get_mut("arguments")
        .and_then(Value::as_object_mut)
        .ok_or(NO_ORIGIN)?;
    let wire = Value::Object(arguments.clone());
    let api = pairing.api()?;
    api.check_chat()?;
    let attach_arguments = json!({"call_ref": tag});
    if name == "mausbot_context" {
        if wire != attach_arguments {
            return Err(NO_ORIGIN.into());
        }
        let fleet = api.fleet()?;
        let bots = fleet["bots"].as_array().ok_or(NO_ORIGIN)?;
        let claim = prove_from(
            bots.iter()
                .filter_map(|profile| {
                    let bot = profile["id"].as_str().filter(|bot| id(bot))?;
                    Some(
                        threads(profile)
                            .into_iter()
                            .map(move |thread| (bot, thread)),
                    )
                })
                .flatten(),
            &attach_title,
            &wire,
            |thread| api.messages(thread),
        )?;
        return Ok(Some(json!({"claim":claim})));
    }
    let claim = mount
        .claim
        .filter(|claim| id(&claim.bot) && id(&claim.thread) && id(&claim.message))
        .ok_or("Call the MausBot context tool in this turn before dispatching")?;
    let bot = &claim.bot;
    let profile = api.bot(bot)?;
    if !threads(&profile).contains(&claim.thread) {
        return Err(NO_ORIGIN.into());
    }
    let page = api.message_at(&claim.thread, &claim.message)?;
    let settled = page["messages"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|row| {
            row["id"] == claim.message
                && row["turnId"] == claim.turn
                && row["tool"]["itemId"] == claim.item
                && row["tool"]["ok"] != false
                && activity(row, &attach_title)
                && input_matches(row, &attach_arguments)
        });
    if !settled {
        return Err(NO_ORIGIN.into());
    }
    let current = api.messages(&claim.thread)?;
    let proof = select(
        current["messages"].as_array().ok_or(NO_ORIGIN)?,
        bot,
        &claim.thread,
        &title,
        |row| row["turnId"] == claim.turn,
    )?
    .ok_or(NO_ORIGIN)?;
    let origin = format!("{bot}/{}", proof.thread);
    let operation = match arguments.remove("mausbot_request_id") {
        Some(value) => format!(
            "retry:{}",
            value
                .as_str()
                .filter(|value| id(value) && value.len() <= 80)
                .ok_or("Use a request ID of up to 80 letters, numbers, hyphens or underscores")?
        ),
        None => format!("item:{}:{}", proof.turn, proof.item),
    };
    let operation = transcript::fingerprint(&json!([origin, name, operation]).to_string());
    let payload = transcript::fingerprint(&wire.to_string());
    let reply = match arguments.remove("mausbot_reply") {
        None => origin.clone(),
        Some(value) => {
            if profile["chiefOfStaff"] != true {
                return Err("Only the MausBot chief can delegate a reply".into());
            }
            let target = value["botId"]
                .as_str()
                .filter(|bot| id(bot))
                .ok_or("Choose a MausBot reply bot")?;
            let thread = value["threadId"]
                .as_str()
                .filter(|s| id(s))
                .ok_or("Use the exact MausBot reply thread ID")?;
            let owned = if target == bot.as_str() {
                threads(&profile)
            } else {
                threads(&api.bot(target)?)
            };
            if !owned.contains(thread) {
                return Err(
                    "The specified reply conversation does not belong to that MausBot".into(),
                );
            }
            format!("{target}/{thread}")
        }
    };
    let folder = if name == "start_session" {
        automatic_folder(&profile, &proof.thread, arguments.get("folder"))?
    } else {
        None
    };
    arguments.insert(
        ROUTE.into(),
        json!(Route {
            reply,
            folder,
            operation,
            payload
        }),
    );
    frame.insert("caller".into(), json!({"client":CLIENT,"sessionId":origin}));
    Ok(None)
}

pub(super) fn threads(bot: &Value) -> BTreeSet<String> {
    std::iter::once(&bot["threadId"])
        .chain(
            bot["tasks"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|task| &task["threadId"]),
        )
        .filter_map(Value::as_str)
        .filter(|value| id(value))
        .map(str::to_owned)
        .collect()
}

#[derive(Debug, PartialEq, Eq, Deserialize, serde::Serialize)]
pub(super) struct Proof {
    bot: String,
    thread: String,
    turn: String,
    item: String,
    message: String,
}

fn prove_from<'a>(
    threads: impl IntoIterator<Item = (&'a str, String)>,
    title: &str,
    arguments: &Value,
    mut messages: impl FnMut(&str) -> Result<Value>,
) -> Result<Proof> {
    let deadline = Instant::now() + Duration::from_secs(6);
    let since = Utc::now().timestamp_millis() - 120_000;
    let mut matched = None;
    for (bot, thread) in threads {
        if Instant::now() >= deadline {
            return Err(NO_ORIGIN.into());
        }
        let page = messages(&thread)?;
        let rows = page["messages"].as_array().ok_or(NO_ORIGIN)?;
        if let Some(proof) = select(rows, bot, &thread, title, |row| {
            input_matches(row, arguments)
        })? {
            if matched.replace(proof).is_some() {
                return Err(NO_ORIGIN.into());
            }
        }
        // A full page can hide another recent match. Never guess from an incomplete read.
        if page["hasMore"] == true
            && rows
                .iter()
                .all(|row| row["at"].as_i64().is_none_or(|at| at >= since))
        {
            return Err(NO_ORIGIN.into());
        }
    }
    matched.ok_or_else(|| NO_ORIGIN.into())
}

fn activity(row: &Value, title: &str) -> bool {
    row["kind"] == "activity" && row["role"] == "bot" && row["tool"]["name"] == title
}

fn input_matches(row: &Value, arguments: &Value) -> bool {
    row["tool"]["input"]
        .as_str()
        .and_then(|input| serde_json::from_str::<Value>(input).ok())
        .is_some_and(|input| &input == arguments)
}

fn select(
    rows: &[Value],
    bot: &str,
    thread: &str,
    title: &str,
    matches: impl Fn(&Value) -> bool,
) -> Result<Option<Proof>> {
    let now = Utc::now().timestamp_millis();
    let mut found = None;
    for row in rows.iter().filter(|row| {
        activity(row, title)
            && row["tool"]["ok"].is_null()
            && row["tool"]["output"].is_null()
            && row["at"]
                .as_i64()
                .is_some_and(|at| ((now - 120_000)..=(now + 2_000)).contains(&at))
            && matches(row)
    }) {
        let message = row["id"]
            .as_str()
            .filter(|value| id(value))
            .ok_or(NO_ORIGIN)?;
        let turn = row["turnId"]
            .as_str()
            .filter(|value| !value.is_empty())
            .ok_or(NO_ORIGIN)?;
        let item = row["tool"]["itemId"]
            .as_str()
            .filter(|value| !value.is_empty())
            .ok_or(NO_ORIGIN)?;
        let proof = Proof {
            bot: bot.into(),
            thread: thread.into(),
            turn: turn.into(),
            item: item.into(),
            message: message.into(),
        };
        if found.replace(proof).is_some() {
            return Err(NO_ORIGIN.into());
        }
    }
    Ok(found)
}
