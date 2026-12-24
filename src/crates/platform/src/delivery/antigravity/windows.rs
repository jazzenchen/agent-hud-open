//! Antigravity on Windows: a new GUI conversation starts on the selected app's
//! language server.
use super::*;

pub(crate) const OPERATIONS: &[Operation] = &[
    Operation::Automatic,
    Operation::Start,
    Operation::Steer,
    Operation::Enqueue,
    Operation::Interrupt,
];
pub(crate) const NOTICE: &str = "Connects to the running Antigravity local language server for existing sessions and new-session starts.";

pub(super) fn start(body: Value, request: &StartRequest) -> Result<StartReceipt> {
    use crate::clients::antigravity::service::app_start_endpoint;
    let endpoint = app_start_endpoint()
        .map_err(Failure::Rejected)?
        .ok_or_else(|| without_app(&body))?;
    start_with_endpoint(body, request, |method, params| endpoint.ask(method, params))
}

fn without_app(body: &Value) -> Failure {
    let reason =
        "Open and sign in to the selected Antigravity Desktop or IDE app to start a conversation"
            .into();
    if body.get("projectEnvConfig").is_some() {
        // A CLI start would lose the requested project's sidebar placement.
        Failure::Rejected(reason)
    } else {
        Failure::Unavailable(reason)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_project_start_never_falls_back_to_the_cli() {
        let project = json!({"projectEnvConfig":{"projectId":"example"}});
        assert!(matches!(without_app(&project), Failure::Rejected(_)));
        assert!(matches!(
            without_app(&json!({"workspaceUris":["file:///D:/example"]})),
            Failure::Unavailable(_)
        ));
    }
}
