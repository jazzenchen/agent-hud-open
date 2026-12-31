//! What the agents reached through their hooks alone have alike: the ways,
//! what Agent HUD puts into them, and the words of their switch for other
//! agents' messages.
//!
//! Their hooks run on macOS and Linux (Cursor's, WorkBuddy's, ZCode's and Qoder's
//! also on Windows: `cursor::brand`, `buddy::brand`, `zcode::brand`, `qoder::brand`). A stop
//! hook hands a waiting message over when a turn ends, so an idle session
//! takes one only after its next turn; none of them starts a session or
//! stops a turn.
//!
//! None of their vendors says that another agent may message its sessions
//! (read 2026-11-30, docs/proposals/agent-message-policies.md). So each has
//! a switch, on from the start like every agent that can take a message
//! (owner, 2026-12-05), with a line that says how its terms stand:
//! `unclear` where they do not speak of it, `limited` where they limit
//! automated or third-party use.
use super::{Can::*, Fit, Fitting, Means, Way, POSIX};

/// A stop hook, and what a session is doing.
pub static STOP: Way = Way::new(Means::Hooks, &[TurnEnd, Status])
    .on(POSIX)
    .options(&[crate::brand::OptionKind::Enqueue]);
/// That, and a permission hook.
pub static STOP_ASK: Way = Way::new(Means::Hooks, &[TurnEnd, Answer, Status])
    .on(POSIX)
    .options(&[crate::brand::OptionKind::Enqueue]);
/// The sessions the client keeps on disk.
pub static FILES: Way = Way::new(Means::Files, &[Status]);
/// Agent HUD's hooks in the client's settings.
pub const FITTINGS: &[Fit] = &[Fit {
    what: Fitting::Hooks,
    os: POSIX,
}];
/// Those, and the HUD tools as an MCP server, for a client Agent HUD can
/// add its server to (owner, 2026-12-06: they go in by default).
pub const FITTINGS_WITH_TOOLS: &[Fit] = &[
    Fit {
        what: Fitting::Hooks,
        os: POSIX,
    },
    Fit::everywhere(Fitting::Tools),
];

/// The switch for other agents' messages to `$name`'s sessions.
macro_rules! agents_switch {
    ($id:literal, $name:literal, $terms:ident, $source:expr) => {
        $crate::brand::Switch {
            id: $id,
            name: || {
                let words = $crate::l10n::tr!("Let other agents message {{name}}");
                $crate::l10n::fill(&words, &[("name", &$name)])
            },
            line: || {
                let words = $crate::brand::hooked::agents_switch!(@$terms);
                $crate::l10n::fill(&words, &[("name", &$name)])
            },
            source: $source,
        }
    };
    (@unclear) => {
        $crate::l10n::tr!("{{name}}'s terms do not say whether another agent may message it this way.")
    };
    (@limited) => {
        $crate::l10n::tr!("{{name}}'s terms limit automated or third-party use, and this may count as that.")
    };
}
pub(crate) use agents_switch;
