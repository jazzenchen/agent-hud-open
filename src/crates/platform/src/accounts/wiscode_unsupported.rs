use super::AccountContext;
use serde_json::Value;

pub(super) fn read(_: &AccountContext) -> Result<Value, String> {
    Err("WisCode quota is unavailable on this host".into())
}

pub(crate) fn open_exact_session(_: &str) -> bool {
    false
}
