//! The Bot's own sign-in for the personal weekly meter, when explicitly allowed.
//! Only the active account's access token is opened. Leave renewal to the Bot.
use super::{
    account::{CONSENT, PROVIDER},
    cache, weekly,
};
use crate::account::{jwt_claims, locate, read_json_bounded, Host, QuotaReading, Unread};
use crate::{l10n::tr, Location, PerOs, Support};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::Path;

const BOT: &str = "Grok Bot";
const LIMIT: u64 = 1024 * 1024;
const SECRETS: PerOs<Location> = PerOs {
    macos: Support::Verified(Location::app_data(&[BOT], "sand-secrets.json")),
    windows: Support::Unsupported("Grok Bot's Windows sign-in has not been verified"),
    linux: Support::Unsupported("Grok Bot's Linux sign-in has not been verified"),
};

fn allowed(host: &dyn Host) -> bool {
    host.consented(CONSENT)
        && host.quota_reading(PROVIDER.id).allows(QuotaReading::Full)
        && !host.cancelled()
}

// Grok Bot 1.1.0 stores a JSON string keyed by the hash of each account slot.
// Check the active slot and encrypted envelope before asking for Keychain access.
fn sealed(host: &dyn Host, slot: &str) -> Option<Vec<u8>> {
    let path = locate(host, &SECRETS).ok()?;
    let info = host.file_info(&path).found()?;
    if info.symlink || info.len > LIMIT {
        return None;
    }
    let doc = read_json_bounded(host, &path, LIMIT).found()?;
    if doc["version"] != 1 {
        return None;
    }
    let record: Value = serde_json::from_str(doc["cursor-accounts"].as_str()?).ok()?;
    let active = record["active"].as_str()?;
    if active != format!("{:x}", Sha256::digest(slot.as_bytes())) {
        return None;
    }
    let account = &record["accounts"][active];
    if !account["cursor-selected-team-id"].is_null() {
        return None;
    }
    let blob = STANDARD
        .decode(account["cursor-access-token"].as_str()?)
        .ok()?;
    let payload = blob.strip_prefix(b"v10")?;
    (!payload.is_empty() && payload.len().is_multiple_of(16)).then_some(blob)
}

fn access(host: &dyn Host, slot: &str, blob: &[u8]) -> Option<String> {
    let token = host.unseal_safe_storage(BOT, blob).found()?;
    let claims = jwt_claims(&token)?;
    if claims["sub"].as_str()? != slot
        || claims["exp"].as_i64()? <= chrono::Utc::now().timestamp() + 60
        || token.chars().any(char::is_whitespace)
    {
        return None;
    }
    Some(token)
}

pub(super) fn read(
    host: &dyn Host,
    directory: &Path,
    slot: &str,
    now: i64,
) -> Result<Option<Value>, Unread> {
    if !allowed(host) {
        return Ok(None);
    }
    let Some(blob) = sealed(host, slot) else {
        return Ok(None);
    };
    let Some(token) = access(host, slot, &blob) else {
        return Ok(None);
    };
    // Both the Keychain prompt and the request can outlive a change of account.
    let check = || {
        if allowed(host)
            && cache::account_through(host, directory).as_deref() == Some(slot)
            && sealed(host, slot).as_ref() == Some(&blob)
        {
            Ok(())
        } else {
            Err(Unread::transient(tr!(
                "Grok Bot account changed while reading its cache"
            )))
        }
    };
    check()?;
    let result = weekly::personal(host, &token, now);
    check()?;
    result
}
