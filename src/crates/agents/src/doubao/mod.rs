//! Doubao: reads personal subscription and activity gift quotas via Agent HUD's
//! own web sign-in window (`WebSignIn`).
pub mod account;
pub mod brand;

use crate::{Agent, Discovery};

pub(super) static DISCOVERY: Discovery = Discovery {
    apps: &["Doubao"],
    bundles: &["com.bot.pc.doubao"],
    ..Discovery::NONE
};

pub static AGENT: Agent = Agent {
    id: "doubao",
    name: "豆包",
    sessions: false,
    hooks: None,
    observer: None,
    channel: None,
    program: None,
    replies: None,
    acp: None,
    turns: None,
    items: None,
    sources: crate::everywhere(&[]),
    discovery: &DISCOVERY,
};
