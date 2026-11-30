//! MausBot desktop, reached through its paired local service.
use crate::{Agent, Channel, Discovery, PerOs, Support};
use serde_json::{json, Value};

pub mod usage;
pub use usage::Turn;

pub const ID: &str = "mausbot";
pub const NAME: &str = "MausBot";

const DESKTOP: Channel = Channel {
    name: "paired local MausBot service",
    carries: &[crate::Carries::Sessions, crate::Carries::Messages],
    support: PerOs {
        windows: Support::Verified(()),
        macos: Support::Unverified(()),
        linux: Support::Unverified(()),
    },
};

pub fn id_part(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_-".contains(&byte))
}

fn session_target(id: &str, _: Option<&str>, _: Option<&str>) -> Option<Value> {
    let (bot, thread) = id.strip_prefix("mausbot:")?.split_once('/')?;
    (id_part(bot) && id_part(thread))
        .then(|| json!({"kind":"mausbot-thread","id":thread,"botId":bot}))
}

static DISCOVERY: Discovery = Discovery {
    apps: &["MausBot", "OpenMausBot"],
    session_target: Some(session_target),
    ..Discovery::NONE
};

pub static AGENT: Agent = Agent {
    id: ID,
    name: NAME,
    sessions: true,
    hooks: None,
    observer: None,
    channel: Some(&DESKTOP),
    program: None,
    replies: None,
    turns: None,
    items: None,
    // Session activity comes from the local service, not the transcript walker.
    sources: crate::everywhere(&[]),
    discovery: &DISCOVERY,
};
