//! Gemini for Mac's native Chat and Task share a SwiftData cache. Code
//! mode opens Antigravity's own sessions, already read by that client.
pub mod account;
use crate::brand::{Brand, Can, Engine, Kind, Means, Sessions as Sharing, Way};
use crate::sessions::{said, Answer, Sessions};
use crate::transcript::records::{Page, Record};
use crate::{Agent, Discovery, Location, Os, PerOs, Source, Support, Usage};
use rusqlite::Connection;
use serde_json::{json, Map, Value};
use std::path::Path;

pub const WINDOW_ACCESS: &str = "geminiWindowAccess";
pub fn window_access(settings: &Value) -> bool {
    settings[WINDOW_ACCESS] == true
}

pub const BUNDLE: &str = "com.google.GeminiMacOS";
pub const CACHE_PATH: &str = "Library/Caches/com.google.GeminiMacOS/Gemini";
pub const WINDOWS_UIA_CACHE_FILE: &str = "gemini-uia-sessions.json";
const CACHE: Location = Location::home(&[], &[CACHE_PATH], "");
const WINDOWS_CACHE: Location =
    Location::home(&["LOCALAPPDATA"], &["AppData/Local"], "AgentHUD/gemini");
const NAME: &str = "Gemini Desktop";
const ID: &str = "gemini";
static DISCOVERY: Discovery = Discovery {
    storage: &[CACHE, WINDOWS_CACHE],
    bundles: &[BUNDLE],
    session_target: Some(target),
    ..Discovery::NONE
};
static FILES: Way = Way::new(Means::Files, &[Can::Status]).on(&[Os::MacOs, Os::Windows]);
static CHAT: Way = Way::new(Means::Accessibility, &[Can::TurnEnd, Can::Idle, Can::Start])
    .on(&[Os::MacOs, Os::Windows]);
pub static BRAND: Brand = Brand {
    id: ID,
    name: NAME,
    engines: &[Engine {
        kind: Kind::Desktop,
        id: ID,
        name: NAME,
        found: &DISCOVERY,
        ways: &[&FILES, &CHAT],
        fittings: &[],
    }],
    sessions: Sharing::Apart,
    agents: None,
    quota: &[ID],
};
static SESSIONS: Sessions = Sessions {
    archived: said::ARCHIVE_NOT_FOUND,
    deleted: Answer::CannotTell("evicting a cached conversation does not mean it was deleted"),
    parent: said::NO_CHILDREN_FOUND,
    unnamed: None,
    look: None,
    holder: said::HOLDER_NOT_FOUND,
    archive: said::ARCHIVED_IN_ITS_APP,
    take: said::NOT_TAKEN_OVER,
};
pub static AGENT: Agent = Agent {
    id: ID,
    name: NAME,
    sessions: Some(&SESSIONS),
    hooks: None,
    observer: None,
    channel: Some(&crate::Channel {
        name: "Gemini Desktop Usage limits via Accessibility",
        carries: &[crate::Carries::Quota],
        support: PerOs {
            macos: Support::Unverified(()),
            windows: Support::Unverified(()),
            linux: Support::Unsupported("Gemini Desktop"),
        },
    }),
    program: None,
    replies: None,
    acp: None,
    turns: None,
    items: None,
    sources: PerOs {
        macos: Support::Verified(&[Source {
            reads_as: ID,
            location: CACHE,
        }]),
        windows: Support::Unverified(&[Source {
            reads_as: ID,
            location: WINDOWS_CACHE,
        }]),
        linux: Support::Unsupported("Gemini for Mac"),
    },
    discovery: &DISCOVERY,
};

pub fn valid_id(id: &str) -> bool {
    id.strip_prefix("c_")
        .is_some_and(|s| s.len() == 16 && s.bytes().all(|b| b.is_ascii_hexdigit()))
}
fn target(id: &str, _: Option<&str>, _: Option<&str>) -> Option<Value> {
    let id = id.strip_prefix("gemini:")?;
    valid_id(id).then(|| json!({"kind":"gemini-conversation","id":id}))
}

// The local UUID, not the cloud conversation ID, opens the conversation.
// Message creation times reflect prefetch on this Mac. Only the header
// carries the conversation's time, in seconds since Apple's 2001 epoch.
pub fn read(db: &Connection, path: &Path, cursor: &Value) -> rusqlite::Result<Page> {
    let mut query = db.prepare(
        "SELECT ZCHATUUID,ZLASTUPDATEDTIME FROM ZCHATINFOSTOREDMODEL
        WHERE ZCHATUUID IS NOT NULL AND ZROBINCONVERSATIONID <> '' AND ZLASTUPDATEDTIME > 0",
    )?;
    let mut rows = query.query([])?;
    let mut records = vec![];
    let mut seen = Map::new();
    let tasks = path.parent().and_then(|profile| {
        let cache = profile.parent()?;
        let home = cache
            .ancestors()
            .find(|ancestor| cache.strip_prefix(ancestor) == Ok(Path::new(CACHE_PATH)))?;
        Some(home.join(".gemini/tasks/users").join(profile.file_name()?))
    });
    while let Some(row) = rows.next()? {
        let raw: String = row.get(0)?;
        if !valid_id(&raw) {
            continue;
        }
        let at = ((row.get::<_, f64>(1)? + 978307200.) * 1000.).round() as i64;
        let task = tasks.as_ref().is_some_and(|root| root.join(&raw).is_dir());
        let stamp = json!([at, task]);
        let changed = cursor["seen"].get(&raw) != Some(&stamp);
        seen.insert(raw.clone(), stamp);
        if !changed {
            continue;
        }
        let kind = if task { "Task" } else { "Chat" };
        records.push(Record {
            id: format!("gemini:{raw}"),
            title: None,
            title_fallback: Some(format!("Gemini {kind} · {}", &raw[10..])),
            at,
            updated: None,
            key: "header".into(),
            model: "Unknown".into(),
            cwd: None,
            parent: None,
            there: None,
            duration_ms: None,
            usage: Usage::default(),
        });
    }
    Ok(Page {
        records,
        cursor: None,
        watermark: Some(json!({"seen":seen})),
    })
}

/// Reads the JSON session snapshot written by the Windows UIA probe.
pub fn read_uia_snapshot(path: &Path, cursor: &Value) -> rusqlite::Result<Page> {
    let text = std::fs::read_to_string(path).map_err(|_| rusqlite::Error::InvalidQuery)?;
    let doc: Value = serde_json::from_str(&text).map_err(|_| rusqlite::Error::InvalidQuery)?;
    let rows = doc["sessions"]
        .as_array()
        .ok_or(rusqlite::Error::InvalidQuery)?;
    let mut records = Vec::new();
    let mut seen = Map::new();
    for item in rows {
        let Some(raw) = item["id"].as_str() else {
            continue;
        };
        if !valid_id(raw) {
            continue;
        }
        let at = item["at"].as_i64().unwrap_or(0);
        if at <= 0 {
            continue;
        }
        let title = item["title"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        let stamp = json!([at, title]);
        let changed = cursor["seen"].get(raw) != Some(&stamp);
        seen.insert(raw.to_string(), stamp);
        if !changed {
            continue;
        }
        records.push(Record {
            id: format!("gemini:{raw}"),
            title,
            title_fallback: Some(format!("Gemini Chat · {}", &raw[10..])),
            at,
            updated: Some(at),
            key: "header".into(),
            model: "Gemini Desktop".into(),
            cwd: None,
            parent: None,
            there: None,
            duration_ms: None,
            usage: Usage::default(),
        });
    }
    Ok(Page {
        records,
        cursor: None,
        watermark: Some(json!({"seen": seen})),
    })
}

#[test]
fn windows_uia_snapshot_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(WINDOWS_UIA_CACHE_FILE);
    std::fs::write(
        &file,
        serde_json::to_string(&json!({
            "updated_at_ms": 1766640000000i64,
            "active_id": "c_cd564e4fa6cd6143",
            "running": false,
            "sessions": [
                {"id": "c_cd564e4fa6cd6143", "title": "Windows Gemini UIA", "at": 1766640000000i64},
                {"id": "invalid_id", "title": "Ignored", "at": 1766639000000i64}
            ]
        }))
        .unwrap(),
    )
    .unwrap();
    let page = read_uia_snapshot(&file, &Value::Null).unwrap();
    assert_eq!(page.records.len(), 1);
    assert_eq!(page.records[0].id, "gemini:c_cd564e4fa6cd6143");
    assert_eq!(page.records[0].title.as_deref(), Some("Windows Gemini UIA"));
    let again = read_uia_snapshot(&file, &page.watermark.unwrap()).unwrap();
    assert!(again.records.is_empty());
}

#[test]
#[ignore = "Set GEMINI_TEST_STORE to a local Gemini ChatInfo2.store with saved conversations"]
fn gemini_local_cache_roundtrip() {
    let path = std::path::PathBuf::from(std::env::var_os("GEMINI_TEST_STORE").unwrap());
    let db =
        Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let page = read(&db, &path, &Value::Null).unwrap();
    assert!(!page.records.is_empty());
    assert!(page
        .records
        .iter()
        .all(|r| r.usage.total() == 0 && target(&r.id, None, None).is_some()));
    let tasks = page
        .records
        .iter()
        .filter(|r| {
            r.title_fallback
                .as_ref()
                .is_some_and(|t| t.starts_with("Gemini Task"))
        })
        .count();
    println!(
        "{} cached sessions, {tasks} with local task directories",
        page.records.len()
    );
    let again = read(&db, &path, &page.watermark.unwrap()).unwrap();
    assert!(again.records.is_empty());
}
