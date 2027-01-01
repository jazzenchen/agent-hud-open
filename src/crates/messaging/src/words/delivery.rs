//! How a session of each client takes a message, as list_sessions tells the
//! caller.
use agent_hud_core::l10n::{fill, tr_in, Language};

pub fn claude_ready(language: Language) -> String {
    tr_in(
        language,
        "Agent HUD's plugin checked in; the session takes it once idle.",
    )
}
pub fn claude_not_loaded(language: Language) -> String {
    tr_in(language, "Agent HUD's Claude Code plugin is not loaded in this session (run /reload-plugins in it), or the session is closed or paused by the desktop app.")
}
pub fn deepseek_ready(language: Language) -> String {
    tr_in(language, "Agent HUD's plugin checked in; the message joins the session's queue and goes in once it is idle.")
}
/// A Harness session whose host has Agent HUD's tools turned off, or could
/// not load them: words go in, but it has no tool to answer with.
pub fn deepseek_no_tools(language: Language) -> String {
    tr_in(language, "This session has no Agent HUD tools: DeepSeek Harness turned them off or couldn't load them, so it takes messages but can't reply. Agent HUD's Settings → Agents → DeepSeek Harness says why.")
}
pub fn deepseek_not_loaded(language: Language) -> String {
    tr_in(language, "Agent HUD's DeepSeek Harness plugin is not running in this session (install it in Settings → Messages), or the session is closed.")
}
pub fn grok_unavailable(language: Language) -> String {
    tr_in(language, "Grok CLI cannot take this message now.")
}
pub fn codex_open(language: Language) -> String {
    tr_in(
        language,
        "Codex has this thread open; it takes the message as a new turn once idle.",
    )
}
pub fn codex_wakes(language: Language) -> String {
    tr_in(
        language,
        "Agent HUD opens the thread in the Codex app to deliver it.",
    )
}
pub fn codex_runs(language: Language) -> String {
    tr_in(
        language,
        "No Codex has this thread open; Agent HUD runs the message in Codex's command line in the background.",
    )
}
pub fn codex_no_command(language: Language) -> String {
    tr_in(language, "No Codex was found to queue the message through.")
}
pub fn antigravity_waits(language: Language) -> String {
    tr_in(
        language,
        "Antigravity delivers the message through its running local service when sent.",
    )
}
/// A conversation of agy's own that Agent HUD did not start.
pub fn antigravity_command_line(language: Language) -> String {
    tr_in(
        language,
        "This Antigravity session belongs to its command line (agy), which takes a message only in a session Agent HUD started.",
    )
}
pub fn antigravity_started(language: Language) -> String {
    tr_in(
        language,
        "Antigravity takes the message only if Agent HUD started this session through agy acp.",
    )
}
/// How a client is named in a reason.
pub fn client_name(client: &str) -> &'static str {
    match client {
        "cursor" => "Cursor",
        "trae" => "TRAE",
        "trae-cn" => "TRAE CN",
        "workbuddy" => "WorkBuddy",
        "codebuddy" => "CodeBuddy",
        "zcode" => "ZCode",
        "qoder" | "qoder-work" => "Qoder",
        "qoder-cn" => "Qoder CN",
        "grok-cli" => "Grok CLI",
        "kimi" => "Kimi Code",
        "pi" => "Pi",
        "opencode" => "OpenCode",
        "claude" => "Claude Code",
        "codex" => "Codex",
        "antigravity" => "Antigravity",
        "deepseek" => "DeepSeek Harness",
        _ => "This client",
    }
}
pub fn hook_running(language: Language) -> String {
    tr_in(
        language,
        "Its stop hook hands the message over as the next input when the current turn ends.",
    )
}
pub fn hook_idle(language: Language, client: &str) -> String {
    fill(
        &tr_in(language, "Agent HUD does not start a turn in an idle {{client}} session: the message waits for this session's next turn to end, when its stop hook hands it over, and expires if no turn ends within an hour."),
        &[("client", &client)],
    )
}
pub fn hook_waiting(language: Language) -> String {
    tr_in(language, "Agent HUD's rewake hook waits in this session: it hands the message over at once as the next input, and an idle session starts a turn for it.")
}
pub fn hook_not_waiting(language: Language, client: &str) -> String {
    fill(
        &tr_in(language, "No Agent HUD rewake hook waits in this {{client}} session (one waits only in an interactive session, from its start or its last turn's end): the message waits for this session's next turn to end, when its stop hook hands it over, and expires if no turn ends within an hour."),
        &[("client", &client)],
    )
}
/// A Pi or OpenCode session whose client runs Agent HUD's observer now.
pub fn observer_ready(language: Language, client: &str) -> String {
    fill(
        &tr_in(language, "This {{client}} session is open: Agent HUD's observer in it hands the message over at once as the next input, and an idle session starts a turn for it."),
        &[("client", &client)],
    )
}
/// A Pi or OpenCode session no running client holds now.
pub fn observer_closed(language: Language, client: &str) -> String {
    fill(
        &tr_in(language, "This {{client}} session is not open now: the message waits until it is open in {{client}} again, when Agent HUD's observer hands it over, and expires if that does not happen within an hour."),
        &[("client", &client)],
    )
}
/// A client whose hooks Agent HUD does not put in on this system (Open #89).
pub fn hook_unsupported(language: Language, client: &str, system: &str) -> String {
    fill(
        &tr_in(language, "Agent HUD doesn't put {{client}}'s hooks in on {{system}} yet, so its sessions can send agent messages but can't take them."),
        &[("client", &client), ("system", &system)],
    )
}
pub fn hook_unseen(language: Language, client: &str) -> String {
    let text = if client.starts_with("TRAE") {
        tr_in(language, "Agent HUD has not heard from {{client}}'s hooks yet, so nothing would take the message. Turn on client hooks in Agent HUD's settings, and TRAE's global hooks in TRAE Settings → Hooks.")
    } else {
        tr_in(language, "Agent HUD has not heard from {{client}}'s hooks yet, so nothing would take the message. Turn on client hooks in Agent HUD's settings.")
    };
    fill(&text, &[("client", &client)])
}
/// An idle session Agent HUD may open over ACP, as it is proven to be
/// `client`'s: the message goes in at once.
pub fn acp_ready(language: Language, client: &str) -> String {
    fill(
        &tr_in(language, "This {{client}} session is idle: Agent HUD hands the message over at once, over ACP. A terminal the session is open in shows that turn only at its next input, and sending there while the turn runs can bring up \"Session in use\"."),
        &[("client", &client)],
    )
}
/// An idle session Agent HUD does not open over ACP, as nothing proves it is
/// `client`'s: another client may use it, the desktop app for one.
pub fn acp_unproven(language: Language, client: &str) -> String {
    fill(
        &tr_in(language, "Agent HUD hands a message to an idle session only where its last turn is proven to be {{client}}'s, and this session's is not: the message waits for its next turn to end, when its stop hook hands it over, and expires if no turn ends within an hour."),
        &[("client", &client)],
    )
}
/// An idle session of such a client while Agent HUD cannot drive it, for
/// `reason`, a sentence of its own.
pub fn acp_off(language: Language, client: &str, reason: &str) -> String {
    fill(
        &tr_in(language, "Agent HUD cannot open an idle {{client}} session now. {{reason}} The session's stop hook hands the message over when its next turn ends, and the message expires if no turn ends within an hour."),
        &[("client", &client), ("reason", &reason)],
    )
}
/// The session was busy, as a turn's end leaves it for a moment.
pub fn acp_in_use(language: Language, client: &str) -> String {
    fill(
        &tr_in(language, "This {{client}} session was busy: a turn was running, or had only just ended. Agent HUD tries again while the session is idle, and if a turn ends first, its stop hook hands the message over. The message expires after an hour."),
        &[("client", &client)],
    )
}
/// The client's ACP server did not take the message, for `reason`.
pub fn acp_failed(language: Language, client: &str, reason: &str) -> String {
    fill(
        &tr_in(language, "Agent HUD could not open this {{client}} session through its ACP server ({{reason}}): its stop hook hands the message over when its next turn ends, and the message expires if no turn ends within an hour."),
        &[("client", &client), ("reason", &reason)],
    )
}
/// A message waiting in the queue of a Codex session another program has
/// open (`undelivered::HELD_ELSEWHERE`), named where known.
pub fn held_elsewhere(language: Language, holder: Option<&str>) -> String {
    match holder {
        Some(app) => fill(
            &tr_in(language, "{{app}} has this Codex session open, not Agent HUD: the message waits in the session's queue and goes in as a new turn once its current turn ends. If that turn is stopped in {{app}}, the message keeps waiting until someone continues there."),
            &[("app", &app)],
        ),
        None => tr_in(language, "Another program has this Codex session open, not Agent HUD: the message waits in the session's queue and goes in as a new turn once its current turn ends. If that turn is stopped there, the message keeps waiting until someone continues there."),
    }
}
/// A message put into the queue of a Codex session whose last turn was
/// stopped (`codex_stopped`), in `app` where the program that has the
/// session open is known.
pub fn codex_queue_held(language: Language, app: Option<&str>) -> String {
    fill(
        &tr_in(language, "The message is in this Codex session's queue, but the session's last turn was stopped, so Codex may be holding the queue: the message then waits until someone continues there. Ask the user to open the session in {{app}} and press Resume above the queued messages, or, in a terminal, to send any prompt. The message stays in the queue: do not send it again."),
        &[("app", &app.unwrap_or("Codex"))],
    )
}
/// list_sessions: a Codex session whose last turn was stopped.
pub fn codex_stopped(language: Language) -> String {
    tr_in(language, "Codex takes the message into this thread's queue, but the thread's last turn was stopped, so Codex may hold the queue until the user continues there: Resume above the queued messages in the Codex app, or any prompt in a terminal.")
}
