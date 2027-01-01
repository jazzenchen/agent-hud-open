use super::{Failure, Result, StartConfig};
use crate::delivery::{StartReceipt, StartRequest};
use std::path::Path;

pub(in crate::delivery) fn available(_: &StartConfig) -> bool {
    false
}

pub(in crate::delivery) fn models(
    _: &StartConfig,
    _: Option<&str>,
) -> Result<crate::delivery::models::Models> {
    Err(Failure::Unsupported("Grok Build requires macOS".into()))
}

pub(in crate::delivery) fn send(
    _: &StartConfig,
    _: &crate::delivery::SendRequest,
) -> Result<String> {
    Err(Failure::Unsupported("Grok Build requires macOS".into()))
}

pub(in crate::delivery) fn start(
    _: &StartConfig,
    _: &Path,
    _: &StartRequest,
) -> Result<StartReceipt> {
    Err(Failure::Unsupported("Grok Build requires macOS".into()))
}
