//! What an agent's server says of itself when it is started, in the app's
//! words (`wire::AgentAbout`).
use agent_client_protocol::v1::schema;

/// What the server's `initialize` says of it, in the app's words.
pub fn v1(hello: &schema::InitializeResponse) -> crate::wire::AgentAbout {
    let can = &hello.agent_capabilities;
    let (prompt, sessions) = (&can.prompt_capabilities, &can.session_capabilities);
    let offers = [
        ("image", prompt.image),
        ("audio", prompt.audio),
        ("embeddedContext", prompt.embedded_context),
        ("load", can.load_session),
        ("resume", sessions.resume.is_some()),
        ("close", sessions.close.is_some()),
        ("list", sessions.list.is_some()),
    ];
    crate::wire::AgentAbout {
        version: hello.agent_info.as_ref().map(|info| info.version.clone()),
        offers: offers
            .into_iter()
            .filter(|(_, offered)| *offered)
            .map(|(name, _)| name.to_owned())
            .collect(),
        sign_ins: hello
            .auth_methods
            .iter()
            .filter_map(wire_name_of_id)
            .collect(),
    }
}

/// A sign-in method's id, as it is written.
fn wire_name_of_id(method: &schema::AuthMethod) -> Option<String> {
    let written = serde_json::to_value(method).ok()?;
    written["id"].as_str().map(str::to_owned)
}
