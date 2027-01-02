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
const CACHE: Location = Location::home(&[], &[CACHE_PATH], "");
const NAME: &str = "Gemini Desktop";
const ID: &str = "gemini";
static DISCOVERY: Discovery = Discovery {
    storage: &[CACHE],
    bundles: &[BUNDLE],
    session_target: Some(target),
    ..Discovery::NONE
};
static FILES: Way = Way::new(Means::Files, &[Can::Status]).on(&[Os::MacOs]);
static CHAT: Way = Way::new(Means::Accessibility, &[Can::TurnEnd, Can::Idle, Can::Start])
    .options(&[
        crate::brand::OptionKind::Enqueue,
        crate::brand::OptionKind::WithoutFolderOnly,
    ])
    .on(&[Os::MacOs]);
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
        name: "Gemini Desktop Usage limits via macOS Accessibility",
        carries: &[crate::Carries::Quota],
        support: PerOs {
            macos: Support::Unverified(()),
            windows: Support::Unsupported("Gemini for Mac"),
            linux: Support::Unsupported("Gemini for Mac"),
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
        windows: Support::Unsupported("Gemini for Mac"),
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
