//! Find the service for a new conversation, which has no owner yet.
use super::{service, Endpoint};

/// The first running service that could be verified; none when none runs.
pub(crate) fn start_endpoint() -> Result<Option<Endpoint>, String> {
    Ok(service()?.discover(true, false)?.into_iter().next())
}
