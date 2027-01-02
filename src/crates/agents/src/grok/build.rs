//! The Agents Window moved composer headers to the local agent host.
//! The same conversation id still arrives in the Cursor hooks and old
//! state database, including on machines that migrated in place.
use crate::sessions::There;
use crate::transcript::{
    items::{self, Items},
    native,
    records::{Page, Record},
    turns::{TurnStart, Turns},
};
use crate::{text, Discovery, Location, Source, Usage};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
};

mod history;

pub const CLIENT: &str = "grok-build";
const SESSIONS: &str = "agent-host-daemon/sessions";
pub const SOURCE: Source = Source {
    reads_as: "cursor",
    location: Location::home(&["GROK_HOME"], &[".grok"], SESSIONS),
};

pub static FOUND: Discovery = Discovery {
    storage: &[Location::home(
        &["GROK_HOME"],
        &[".grok"],
        "agent-host-daemon",
    )],
    sessions: &[SOURCE.location],
    apps: &["Grok Build"],
    commands: &["grok-build"],
    ..Discovery::NONE
};

fn identity(path: &Path) -> Option<(&Path, &str)> {
    if path.file_name()? != "meta.json" {
        return None;
    }
    let folder = path.parent()?;
    let id = folder.file_name()?.to_str()?;
    let sessions = folder.parent()?;
    let root = sessions.parent()?;
    (sessions.file_name()? == "sessions"
        && root.file_name()? == "agent-host-daemon"
        && crate::claude::transcript::uuid(id))
    .then_some((root, id))
}

/// Cursor and Build call the same hooks and use the same macOS bundle id.
pub fn hook_client(home: &Path, session: &str) -> &'static str {
    if crate::claude::transcript::uuid(session)
        && home
            .join(SESSIONS)
            .join(session)
            .join("meta.json")
            .is_file()
    {
        CLIENT
    } else {
        SOURCE.reads_as
    }
}

pub fn accepts(path: &Path) -> bool {
    identity(path).is_some()
}

pub fn read(path: &Path) -> rusqlite::Result<Page> {
    let err = || rusqlite::Error::InvalidQuery;
    let (_, id) = identity(path).ok_or_else(err)?;
    let meta = path.symlink_metadata().map_err(|_| err())?;
    if !meta.is_file() || meta.len() > 4 * 1024 * 1024 {
        return Err(err());
    }
    let row: Value =
        serde_json::from_slice(&fs::read(path).map_err(|_| err())?).map_err(|_| err())?;
    if row["schemaVersion"] != 1 || row["sessionId"] != id {
        return Err(err());
    }
    let at = row["updatedAtMs"]
        .as_i64()
        .or_else(|| row["createdAtMs"].as_i64())
        .filter(|n| *n > 0)
        .ok_or_else(err)?;
    let cwd = text(&row["workspacePaths"][0]).filter(|s| Path::new(s).is_absolute());
    let record = Record {
        id: format!("cursor:{id}"),
        title: text(&row["title"]).map(str::to_owned),
        title_fallback: None,
        cwd: cwd.map(str::to_owned),
        model: "Unknown".into(),
        key: "header".into(),
        at,
        usage: Usage::default(),
        parent: None,
        there: Some(There::archived_if(row["isArchived"] == true)),
        updated: None,
        duration_ms: None,
    };
    Ok(Page {
        records: vec![record],
        cursor: None,
        watermark: None,
    })
}

/// The Agents Window uses the ASCII words of the workspace path as
/// a single directory component, including the drive letter on Windows.
pub fn project_directory(cwd: &str) -> Option<String> {
    let mut parts = cwd
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty());
    let mut dir = parts.next()?.to_owned();
    for part in parts {
        dir.push('-');
        dir.push_str(part);
    }
    Some(dir)
}

/// Build's export can lag the daemon and omits turn identities and clocks.
/// Older migrations may have only that export.
pub fn conversation(path: &Path, cwd: Option<&str>) -> Option<PathBuf> {
    identity(path)?;
    let db = path.with_file_name("session.sqlite");
    db.symlink_metadata()
        .is_ok_and(|m| m.is_file() && m.len() != 0)
        .then_some(db)
        .or_else(|| transcript(path, cwd))
}

pub(crate) fn database(path: &Path) -> Option<&'static Items> {
    (path.file_name()? == "session.sqlite" && identity(&path.with_file_name("meta.json")).is_some())
        .then_some(&history::ITEMS)
}

/// The matching main transcript only. No search by title or directory
/// prefix: a project can have many sessions with similar names.
pub fn transcript(path: &Path, cwd: Option<&str>) -> Option<PathBuf> {
    let (root, id) = identity(path)?;
    let dir = project_directory(cwd?)?;
    let mut file = root.to_path_buf();
    for part in ["projects", &dir, "agent-transcripts", id] {
        file.push(part);
        if file.is_symlink() {
            return None;
        }
    }
    file.push(format!("{id}.jsonl"));
    file.symlink_metadata()
        .is_ok_and(|m| m.is_file() && m.len() != 0)
        .then_some(file)
}

fn prompt(v: &Value) -> bool {
    v["role"] == "user"
        && v["message"]["content"].as_array().is_some_and(|parts| {
            parts.iter().any(|part| part["type"] == "text")
                && !parts.iter().any(|part| part["type"] == "tool_result")
        })
}
pub static TURNS: Turns = Turns {
    start: |v| {
        let turn = text(&v["turnId"]);
        (turn.is_some() || prompt(v))
            .then(|| TurnStart::whole(turn.map(str::to_owned), v.get("timestamp")))
    },
    may_name: |line| crate::transcript::turns::has(line, b"user"),
};
pub static ITEMS: Items = Items {
    native: native::Provider {
        ended: |v| {
            Some(native::End {
                turn: Some(text(&v["turnId"])?),
                outcome: text(&v["outcome"])?,
                at_ms: v["finishedAtMs"].as_i64(),
            })
        },
        ..native::LINES
    },
    read: |v, offset| {
        if let Some(messages) = v["turnMessages"].as_array() {
            return messages
                .iter()
                .flat_map(|m| items::message(m, m, offset, m["role"] == "user"))
                .collect();
        }
        items::message(v, &v["message"], offset, prompt(v))
    },
};

#[test]
fn agent_host_project_directories_collapse_punctuation_on_every_platform() {
    assert_eq!(
        project_directory("/Users/me/.cache/my_project  v2.1/").as_deref(),
        Some("Users-me-cache-my-project-v2-1")
    );
    assert_eq!(
        project_directory(r"C:\Work\user.name\a_b").as_deref(),
        Some("C-Work-user-name-a-b")
    );
    assert_eq!(project_directory("/.../"), None);
}
