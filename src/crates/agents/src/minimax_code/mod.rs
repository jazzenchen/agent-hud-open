//! MiniMax Code (`id: "minimax-code"`), MiniMax's standalone desktop coding
//! client. Kept separate from the API-key MiniMax Coding Plan (`minimax`).
pub mod account;
pub mod acp;
pub mod brand;
pub mod transcript;

use crate::{Agent, Discovery, Location, Source};

pub const HISTORY: Location = Location::home(
    &["MINIMAX_DATA_DIR", "MAVIS_DATA_DIR"],
    &[".minimax"],
    "v2/sqlite/runtime-state.sqlite",
);
static SOURCES: [Source; 1] = [Source {
    reads_as: "minimax-code",
    location: HISTORY,
}];

static DISCOVERY: Discovery = Discovery {
    storage: &[
        Location::home(
            &["MINIMAX_DATA_DIR", "MAVIS_DATA_DIR"],
            &[".minimax"],
            "auth/prod/cn/mcode-public/auth.json",
        ),
        Location::home(
            &["MINIMAX_DATA_DIR", "MAVIS_DATA_DIR"],
            &[".minimax"],
            "auth/prod/en/mcode-public/auth.json",
        ),
        Location::home(
            &["MINIMAX_DATA_DIR", "MAVIS_DATA_DIR"],
            &[".minimax"],
            "auth",
        ),
    ],
    sessions: &[HISTORY],
    commands: &["minimax-code", "mcode"],
    apps: &["MiniMax Code", "MCode"],
    ..Discovery::NONE
};

pub static AGENT: Agent = Agent {
    id: "minimax-code",
    name: "MiniMax Code",
    sessions: None,
    hooks: None,
    observer: None,
    channel: None,
    program: Some("mcode"),
    replies: None,
    acp: Some(&acp::ACP),
    turns: None,
    items: None,
    sources: crate::everywhere(&SOURCES),
    discovery: &DISCOVERY,
};
