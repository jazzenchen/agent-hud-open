//! What a message must be before anything is recorded for it: a session
//! and request identity, words, and nothing its client never takes.
use super::*;

/// `taken`: a Codex thread Agent HUD took over, which takes a model,
/// thinking level and permission level with each message.
pub(super) fn validate(request: &SendRequest, taken: bool) -> Result<()> {
    if !valid_session_id(request.provider, &request.session_id)
        || !valid_name(&request.request_id)
        || (request.operation != Operation::Interrupt && request.text.trim().is_empty())
        || request.text.len() > 1024 * 1024
    {
        return Err(Failure::InvalidInput("session/request/text".into()));
    }
    // Codex says itself what it never takes, before anything is recorded.
    if let Some(why) = (request.provider == Provider::Codex && !taken)
        .then(|| codex::refusal(request))
        .flatten()
    {
        return Err(why);
    }
    // A steer names the turn it expects, or none: then it goes into the turn
    // in progress when the client is asked, and is refused when there is none.
    // Only a client that finds that turn itself takes one naming none.
    if request.operation == Operation::Steer {
        match request.expected_turn_id.as_deref() {
            Some(id) if id.trim().is_empty() => {
                return Err(Failure::InvalidInput("expectedTurnId".into()))
            }
            None if !request.provider.takes_steer() => {
                return Err(Failure::Unsupported(format!(
                    "{} sessions take no message into a turn in progress",
                    request.provider.as_str()
                )))
            }
            _ => {}
        }
    }
    Ok(())
}
