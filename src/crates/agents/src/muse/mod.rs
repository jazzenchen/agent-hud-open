//! Personal Muse: the person's own agent, which runs in the cloud and has
//! no process or session store on this computer. A bridge the agent itself
//! maintains writes `~/.local/share/muse-hud-bridge/status.json` (its
//! heartbeat, title and quota) and claims messages from the `inbox/` folder
//! beside it; Agent HUD only reads the status file. There is one session,
//! `muse:xixi`, and nobody starts another.
pub mod account;
pub mod brand;

use crate::Agent;
use crate::Discovery;
use crate::Location;

static DISCOVERY: Discovery = Discovery {
    storage: &[Location::data_home(&["muse-hud-bridge"], "")],
    settings: &[Location::data_home(&["muse-hud-bridge"], "status.json")],
    ..Discovery::NONE
};

pub static AGENT: Agent = Agent {
    id: "muse",
    name: "Muse",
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
