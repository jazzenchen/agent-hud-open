//! Validate routing before any session is resolved or message is sent.
use super::*;

pub(super) fn destination(name: &str, args: &Value) -> Result<()> {
    match name {
        "send_message" if args.get("reply_to").is_some() => {
            Err("Use reply_message with reply_to to answer a message".into())
        }
        "send_message" if args["to"].as_str().is_none_or(|id| id.trim().is_empty()) => {
            Err("send_message requires to. To reply, use reply_message with reply_to".into())
        }
        "reply_message"
            if args.get("to").is_some()
                || args["reply_to"]
                    .as_str()
                    .is_none_or(|id| id.trim().is_empty()) =>
        {
            Err("reply_message requires reply_to and no to".into())
        }
        _ => Ok(()),
    }
}
