//! Muse Code, Meta's terminal coding agent (the `muse` command line):
//! its sessions and tokens from the logs it keeps, its quota from its own
//! sign-in, messages through its Claude-shaped hooks. Nothing is verified
//! on a real machine yet, so every OS fact is `Unverified`.
pub mod account;
pub mod brand;
pub mod hooks;
pub mod transcript;

use crate::Agent;
use crate::Discovery;
use crate::{Location, PerOs, Source, Support};

static SOURCES: [Source; 1] = [Source {
    reads_as: "muse-code",
    location: Location::data_home(&["muse"], "sessions"),
}];
static DISCOVERY: Discovery = Discovery {
    storage: &[
        Location::data_home(&["muse"], ""),
        Location::config_home(&["muse"], ""),
    ],
    settings: &[
        Location::config_home(&["muse"], "settings.json"),
        Location::config_home(&["muse"], "auth.json"),
    ],
    sessions: &[Location::data_home(&["muse"], "sessions")],
    commands: &["muse"],
    credentials_env: &["META_API_KEY"],
    ..Discovery::NONE
};

pub static AGENT: Agent = Agent {
    id: "muse-code",
    name: "Muse Code",
    sessions: true,
    hooks: Some(&hooks::HOOKS),
    observer: None,
    channel: None,
    program: Some("muse"),
    replies: None,
    acp: None,
    turns: Some(&transcript::TURNS),
    items: Some(&transcript::ITEMS),
    sources: PerOs {
        macos: Support::Unverified(&SOURCES),
        windows: Support::Unverified(&SOURCES),
        linux: Support::Unverified(&SOURCES),
    },
    discovery: &DISCOVERY,
};
