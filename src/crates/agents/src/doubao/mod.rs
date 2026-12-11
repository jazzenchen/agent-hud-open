//! 豆包：通过 Agent HUD 独立窗口网页登录读取订阅额度与活动赠送额度。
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
