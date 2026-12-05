//! Kimi Code's own local server, which speaks KAP (Kimi Agent Protocol), the
//! way Kimi documents for other agents to work with it. It is always on
//! (`brand`): through it an idle Kimi Code session takes a message and a
//! new one starts, in the Kimi Code app or `kimi web` the person has open.
//! The rule that closes those two to agents names it (`access::CLOSED`).
use crate::access::Route;
use crate::l10n::tr_in;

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
};
