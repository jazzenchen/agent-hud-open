//! A new conversation starts on the selected GUI's language server.
use super::*;

pub(crate) const OPERATIONS: &[Operation] = &[
    Operation::Automatic,
    Operation::Start,
    Operation::Steer,
    Operation::Enqueue,
    Operation::Interrupt,
];
pub(crate) const NOTICE: &str = "Connects to the running Antigravity local language server.";

pub(super) fn start(body: Value, request: &StartRequest) -> Result<StartReceipt> {
    use crate::clients::antigravity::service::app_start_endpoint;
    // Nothing has been sent while no service is chosen.
    let endpoint = app_start_endpoint()
        .map_err(Failure::Unavailable)?
        .ok_or_else(|| {
            Failure::Unavailable("No running Antigravity service is available".into())
        })?;
    start_with_endpoint(body, request, |method, params| endpoint.ask(method, params))
}
