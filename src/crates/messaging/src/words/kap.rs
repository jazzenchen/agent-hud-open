//! What agents are told of Kimi Code over its KAP server
//! (`delivery::kap`), beside the words every server shares (`acp_off`,
//! `acp_in_use`, `acp_cannot_start`).
use agent_hud_core::l10n::{fill, tr_in, Language};
use agent_hud_platform::delivery::kap::KapOff;

/// An idle Kimi Code session Agent HUD hands a message to at once.
pub fn kap_ready(language: Language) -> String {
    tr_in(language, "This Kimi Code session is idle: Agent HUD hands the message over at once through the Kimi Code app or kimi web open on this computer, and the turn shows there. A terminal the session is open in shows that turn only at its next input.")
}

/// Why Kimi Code cannot be reached over KAP now, as a sentence of its own.
pub fn kap_off(language: Language, off: KapOff) -> String {
    match off {
        KapOff::Route => tr_in(language, "The user has turned off Kimi Code's KAP route in Agent HUD's Settings."),
        KapOff::NotRunning => tr_in(language, "No Kimi Code desktop app or kimi web is running on this computer. Open Kimi Code first."),
    }
}

/// Kimi Code's KAP server did not take the message, for `reason`.
pub fn kap_failed(language: Language, reason: &str) -> String {
    fill(
        &tr_in(language, "Agent HUD could not hand the message to this Kimi Code session through Kimi Code's KAP server ({{reason}}): its stop hook hands the message over when its next turn ends, and the message expires if no turn ends within an hour."),
        &[("reason", &reason)],
    )
}

/// No Kimi Code session can be started now, for `reason`.
pub fn kap_cannot_start(language: Language, reason: &str) -> String {
    fill(
        &tr_in(
            language,
            "Agent HUD cannot start a {{client}} session now. {{reason}}",
        ),
        &[("client", &"Kimi Code"), ("reason", &reason)],
    )
}
