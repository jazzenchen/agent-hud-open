//! The existing v1/v2 store stays plain JSON for normal histories. Only
//! histories too large for the original reader need the compressed wrapper.
use super::Store;
use crate::account::{Answer, Host};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use std::io::Read;

pub(super) const CACHE_FILE: &str = "trae-cn-session-usage.json";
pub(super) const CACHE_BACKUP_FILE: &str = "trae-cn-session-usage.backup.json";
pub(super) const MAX_CACHE_BYTES: u64 = 4 * 1024 * 1024;
// Never let a truncated read or a decompression bomb replace a larger store.
const MAX_BYTES: u64 = 64 * 1024 * 1024;
const PLAIN: u64 = 2;
const PACKED: u64 = 3;

#[derive(Deserialize, Serialize)]
struct Wrapper<'a> {
    version: u64,
    #[serde(default, borrow)]
    zstd: Option<&'a str>,
}

pub(super) enum Loaded {
    Missing,
    Ready(Store),
    Unreadable,
}

enum Fault {
    Damaged,
    Unsupported,
}

fn decode(bytes: &[u8]) -> Result<Store, Fault> {
    if bytes.len() as u64 > MAX_BYTES {
        return Err(Fault::Unsupported);
    }
    // A normal cache has a required records map. Missing it is not a valid
    // empty history. Do not repair an unknown future version from old data.
    if let Ok(store) = serde_json::from_slice::<Store>(bytes) {
        return match store.version {
            1 | PLAIN => Ok(store),
            _ => Err(Fault::Unsupported),
        };
    }
    let wrapper: Wrapper = serde_json::from_slice(bytes).map_err(|_| Fault::Damaged)?;
    match wrapper.version {
        PACKED => {}
        1 | PLAIN => return Err(Fault::Damaged),
        _ => return Err(Fault::Unsupported),
    }
    let compressed = STANDARD
        .decode(wrapper.zstd.ok_or(Fault::Damaged)?)
        .map_err(|_| Fault::Damaged)?;
    let mut reader =
        zstd::stream::read::Decoder::new(&compressed[..]).map_err(|_| Fault::Damaged)?;
    reader.window_log_max(26).map_err(|_| Fault::Unsupported)?;
    let mut plain = Vec::new();
    reader
        .take(MAX_BYTES + 1)
        .read_to_end(&mut plain)
        .map_err(|_| Fault::Damaged)?;
    if plain.len() as u64 > MAX_BYTES {
        return Err(Fault::Unsupported);
    }
    let store: Store = serde_json::from_slice(&plain).map_err(|_| Fault::Damaged)?;
    if store.version != PLAIN {
        return Err(Fault::Unsupported);
    }
    Ok(store)
}

pub(super) fn load_store(host: &dyn Host) -> Loaded {
    let missing = match host.read_own(CACHE_FILE, MAX_BYTES) {
        Answer::Missing => true,
        Answer::Found(bytes) => match decode(&bytes) {
            Ok(store) => {
                // Seed the backup once on upgrade even if no turn changes.
                if matches!(host.read_own(CACHE_BACKUP_FILE, 0), Answer::Missing) {
                    let _ = host.write_own(CACHE_BACKUP_FILE, &bytes);
                }
                return Loaded::Ready(store);
            }
            Err(Fault::Damaged) => false,
            Err(Fault::Unsupported) => return Loaded::Unreadable,
        },
        _ => return Loaded::Unreadable,
    };
    match host.read_own(CACHE_BACKUP_FILE, MAX_BYTES) {
        Answer::Found(bytes) => match decode(&bytes) {
            Ok(store) => {
                let _ = host.write_own(CACHE_FILE, &bytes);
                Loaded::Ready(store)
            }
            Err(_) => Loaded::Unreadable,
        },
        Answer::Missing if missing => Loaded::Missing,
        _ => Loaded::Unreadable,
    }
}

fn encode(store: &Store) -> Option<Vec<u8>> {
    let plain = serde_json::to_vec(store).ok()?;
    if plain.len() as u64 > MAX_BYTES {
        return None;
    }
    if plain.len() as u64 <= MAX_CACHE_BYTES {
        return Some(plain);
    }
    let compressed = zstd::stream::encode_all(&plain[..], 1).ok()?;
    let packed = STANDARD.encode(compressed);
    let bytes = serde_json::to_vec(&Wrapper {
        version: PACKED,
        zstd: Some(&packed),
    })
    .ok()?;
    Some(if bytes.len() < plain.len() {
        bytes
    } else {
        plain
    })
}

pub(super) fn save_store(host: &dyn Host, store: &mut Store) {
    store.version = PLAIN;
    // Do not clone the whole ledger just to discard obsolete cooldowns.
    let pending = |key: &String, _: &mut _| {
        !store
            .records
            .get(key)
            .is_some_and(|row| row.state == "final" && row.confirmed)
    };
    store.read_at.retain(pending);
    store.final_tries.retain(pending);
    store.retry_at.retain(pending);
    store
        .retry_count
        .retain(|key, _| store.retry_at.contains_key(key));
    if let Some(bytes) = encode(store) {
        // The platform replaces each file atomically. Never copy an invalid
        // primary over the backup or promote an unsuccessful save.
        if host.write_own(CACHE_FILE, &bytes).is_ok() {
            let _ = host.write_own(CACHE_BACKUP_FILE, &bytes);
        }
    }
}
