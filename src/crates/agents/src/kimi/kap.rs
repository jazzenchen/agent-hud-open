//! Kimi Code's own local server, which speaks KAP (Kimi Agent Protocol), the
//! way Kimi documents for other agents to work with it. On by default (the
//! owner's choice, 2026-12-04) until the person turns it off in Settings
//! (`access::Route`): while it is on, agents may wake an idle Kimi Code
//! session and start a new one through it (`access`'s Kimi rule).
//!
//! When the notice changes in substance, raise its version: the person is
//! asked again. `access::route`'s tests hold each version's English text.
//! What it says of Kimi was last read on 2026-12-03.
use crate::access::{Part, Point, Route};
use crate::l10n::{tr, tr_in};

/// Kimi's guide for other agents, which names KAP for working across agents.
pub const GUIDE: &str = "https://www.kimi.com/code/docs/en/kimi-code-cli/guides/other-agents.html";
/// Kimi Code's community guidelines, on what a subscription is for.
pub const GUIDELINES: &str =
    "https://www.kimi.com/code/docs/en/kimi-code/community-guidelines.html";

/// The KAP server of the Kimi Code desktop app or `kimi web` the person runs.
pub static KAP: Route = Route {
    agent: super::AGENT.id,
    id: "kap",
    name: |language| tr_in(language, "Kimi Code's KAP server"),
    recommended: true,
    // The owner's choice, 2026-12-04.
    on_by_default: true,
    version: 1,
    summary: || {
        tr!("Agents can message idle Kimi Code sessions and start new ones, through the Kimi Code app or kimi web you have open.")
    },
    notice,
};

fn notice() -> Vec<Part> {
    vec![
        Part {
            heading: tr!("What Kimi says"),
            points: vec![
                Point::from(
                    tr!("Kimi documents KAP as the way for other agents, such as Claude Code and Codex, to work with your local Kimi Code."),
                    tr!("Kimi Code: working with other agents"),
                    GUIDE,
                ),
                Point::from(
                    tr!("Kimi Code subscriptions are for personal interactive use. Kimi does not say whether turns another of your agents starts count as that."),
                    tr!("Kimi Code community guidelines"),
                    GUIDELINES,
                ),
            ],
        },
        Part {
            heading: tr!("What this route does"),
            points: vec![
                Point::ours(tr!("When an agent sends a message to an idle Kimi Code session, or asks for a new one, Agent HUD hands it to the Kimi Code desktop app or kimi web you have open, using the key Kimi keeps on this computer. The turn shows in your Kimi Code window, and Kimi asks you there for any approval.")),
                Point::ours(tr!("Agent HUD never starts Kimi Code for this. With neither open, a message waits for the session's next turn to end, as it does with this route off.")),
            ],
        },
    ]
}
