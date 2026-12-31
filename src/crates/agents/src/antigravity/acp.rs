//! Antigravity CLI's ACP server, `agy acp`, which Agent HUD runs with a data
//! folder of its own. Google's terms, as revised on 2026-12-01, allow a
//! client to run the unmodified one, for an agent too
//! (<https://antigravity.google/terms>).
//!
//! Measured on 1.5.22 and 1.5.24, with a subset repeated on 1.6.5 (Linux
//! arm64, a made-up key and endpoint, no sign-in) with
//! `src/tooling/antigravity-takeover`, whose `acp-*` cases show each point.
//! Nothing here was run with a real sign-in, nor on macOS or Windows.
use super::process::first_command_line;
use crate::acp::{Acp, Asked};
use crate::{PerOs, Support};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The application data folder the server is given, beside the command
/// line's own (`antigravity-cli`) in the person's Gemini folder. It is the
/// one choice of where the server keeps its conversations, and it is made
/// here alone (`ACP.arguments`).
///
/// - In the CLI folder, 1.5.22 and 1.5.24 leave other conversations alone
///   while starting and answering `initialize`. The first
///   `session/new` or `session/resume` resumes every conversation of that
///   folder that is marked as in a turn: it writes its restart notice into
///   each and calls the model for it, whether the `agy` that runs it is
///   alive or not (`acp-shared`). 1.5.24 stopped this for `agy` and
///   `agy -p`. In 1.6.5, `session/new` left the terminal alone too. Asking
///   explicitly for a busy terminal session still produced a model call
///   and a restart notice (`acp-busy`).
/// - It resumes only within its application data folder: with this one,
///   nothing of the command line's folder changed (`acp-beside`). It does
///   read what its other programs keep in the same Gemini folder: at its
///   first `session/new`, and whenever it is asked for its list, it opens
///   the conversations in the desktop app's folder and keeps a summary of
///   each in its own; it lists and resumes none of them, and refuses to
///   open one (`acp-beside-desktop`). So Agent HUD never asks for the list:
///   it keeps the folder of each session it starts itself
///   (`platform::delivery::acp`). `agy acp --login` reads those of the
///   home's Gemini folder the same way, whichever folder it is given
///   (`acp-login`). A Gemini folder of its own
///   (`--gemini-dir`) is as safe (`acp-private`), but then the person's
///   hooks, rules and MCP servers do not apply, and Agent HUD's readers,
///   which look in the Gemini folder, do not find the conversations. Neither
///   `GEMINI_HOME` nor `GEMINI_CLI_HOME` moves the server's data
///   (`acp-environment`).
/// - A terminal session must use a fresh process. A reused server does not see
///   the turns a terminal's `agy` adds meanwhile, and writes its own over
///   them, with no error, also after `session/close` and `session/resume`
///   (`acp-resume`). One in a turn of another `agy` is opened as any other
///   (`acp-busy`). For a closed CLI session the helper holds the
///   conversation's presence lock for the lifetime of that one process.
///
/// What it costs: the conversations Agent HUD starts are not in the list a
/// terminal's `agy` resumes from.
/// Whether the server needs a sign-in of its own there is not known: no
/// real one was made.
pub const OWN_FOLDER: &str = "antigravity-agent-hud";

/// The CLI's own store. Only 1.6.5 and later can be used here: older
/// servers resumed unrelated turns when opening the first session.
pub const CLI_FOLDER: &str = "antigravity-cli";
pub const RESUME_OLDEST: &str = "1.6.5";

/// Whether a conversation kept at `path` is one of Agent HUD's own: only its
/// `agy` runs those, and neither the app nor a terminal's `agy` lists them.
pub fn keeps(path: &Path) -> bool {
    path.components().any(|part| part.as_os_str() == OWN_FOLDER)
}

/// The oldest server this was measured on. Older ones are refused, as their
/// changelog names faults that matter here and none was run: before 1.5.20
/// the server lists and opens other apps' conversations, before 1.5.15 it
/// ends a turn while its subagents run, and before 1.5.13 it runs commands
/// in the folder it was started in.
pub const OLDEST: &str = "1.5.22";

/// How long the server stays up after its last order. A server started anew
/// writes its notice of a restart into every session it opens, each time,
/// which the model then reads with the next message, and what a session
/// left running in the background ends with the server (`acp-reopen`). So
/// it stays long enough for a person to come back to a session. It is
/// never ended for being idle while a turn of Agent HUD's runs in it, as
/// no server is; what a session runs in the background after its turn's
/// end Agent HUD cannot see, and that still ends with the server.
pub const STAYS: Duration = Duration::from_secs(30 * 60);

/// On 1.5.22 and 1.5.24 two servers on the folder take each other's turns.
/// At its first `session/new` or `session/resume`, the second server
/// resumes a turn the first runs,
/// and calls the model for it (`acp-own`). So one copy of Agent HUD runs
/// the server at a time, by a lock in the folder itself, which every copy
/// of Agent HUD on this computer finds. The server's data is in the home's
/// `.gemini`, whatever the environment says (`acp-environment`).
///
/// After a killed helper the lock is released. The next 1.5.22 server
/// called the model for the interrupted turn unless the helper halted it
/// first (`acp-left`). In 1.6.5 neither test triggered an extra call.
/// The lock and halt still protect the earlier servers we support.
fn lock(home: &Path) -> PathBuf {
    home.join(".gemini").join(OWN_FOLDER).join("agent-hud.lock")
}

pub static ACP: Acp = Acp {
    name: "Antigravity CLI",
    // Never `--dangerously-skip-permissions`. `yolo` and `auto_edit` are no
    // modes of the server's (`acp-handshake`).
    arguments: &["acp", "--app-data-dir", OWN_FOLDER],
    server_session,
    session,
    // The server has no lock and no such errors (`acp-busy`, `acp-resume`).
    stale: None,
    in_use: None,
    // `initialize` answers with protocol version 1 (`acp-handshake`).
    v1: true,
    // Nowhere with a real sign-in yet, and on Windows not at all: only its
    // `--version` and `acp --help` were read there.
    driven: PerOs {
        macos: Support::Unverified(()),
        linux: Support::Unverified(()),
        windows: Support::Unverified(()),
    },
    // The name is the program's own; that it keeps a server from updating
    // the command line under the person was not measured.
    environment: &[("AGY_CLI_DISABLE_AUTO_UPDATE", "true")],
    oldest: Some(OLDEST),
    stays: Some(STAYS),
    lock: Some(lock),
    command_line,
    options,
    // With no sign-in the server answers `session/new` with "Authentication
    // required" and names `agy acp --login` (`acp-signed-out`). That this
    // signs in for the folder named with it was not run.
    sign_in: Some(&["acp", "--app-data-dir", OWN_FOLDER, "--login"]),
    // The server offered "allow" and "deny" for a command and for a file,
    // once each (`acp-permission`). Should it offer more, that could be
    // kept as a rule in the Gemini folder, which every `agy` reads.
    always: false,
    question,
    failure,
};

/// The HUD session ID shared by desktop, CLI and ACP starts.
pub fn session(server: &str) -> String {
    format!("antigravity:{server}")
}

fn server_session(session: &str) -> &str {
    session.strip_prefix("antigravity:").unwrap_or(session)
}

/// Never the launcher of Antigravity's desktop IDE, which goes by the same
/// name.
fn command_line(
    programs: Vec<PathBuf>,
    read: &dyn Fn(&Path, u64) -> Option<Vec<u8>>,
) -> Option<PathBuf> {
    first_command_line(programs, read)
}

/// `model` takes a name as `agy models` lists it, thinking level included
/// (`gemini-4-neon-xhigh`); the server turns down one it does not offer.
/// `mode` is the permission level the person chose (`default`,
/// `accept-edits` or `plan`). Agent HUD offers no thinking level of its own
/// (`thought_level`): the model's name carries it.
fn options(asked: &Asked) -> Vec<(&'static str, String)> {
    [("model", asked.model), ("mode", asked.permission)]
        .into_iter()
        .filter_map(|(id, value)| Some((id, value?.to_owned())))
        .collect()
}

/// Other clients' code says the server sends its questions as permission
/// requests for a tool call whose id begins so. None was seen: the server's
/// own `ask_question` came as words in the chat and the turn's end
/// (`acp-permission`). Should one come, it is the person's to answer.
fn question(call: &str) -> bool {
    call.starts_with("interaction_")
}

/// The server ends a turn whose model call failed as it ends any other
/// (`end_turn`), after these words in the chat (`acp-failure`); its
/// transcript holds no step for it. The reason is what follows them. Agent
/// HUD's helper passes a turn's last words on, and the message the turn was
/// for then fails with the reason (`platform::delivery::acp`).
const FAILED: &str = "agent executor error:";

fn failure(words: &str) -> Option<&str> {
    // The last such line: the model may have said something before it.
    words.lines().rev().find_map(|line| {
        let said = line.trim_start().strip_prefix('⚠')?.trim_start();
        Some(said.strip_prefix(FAILED)?.trim())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Os;

    #[test]
    fn it_is_driven_with_a_data_folder_of_its_own_and_asks_before_every_tool() {
        assert_eq!(
            ACP.arguments,
            ["acp", "--app-data-dir", "antigravity-agent-hud"]
        );
        for os in [Os::MacOs, Os::Windows, Os::Linux] {
            assert!(ACP.driven.on(os).value().is_some(), "{os:?}");
            assert!(!ACP.driven.on(os).writes(), "{os:?}");
        }
        assert_eq!(ACP.oldest, Some("1.5.22"));
        assert_eq!(ACP.stays, Some(Duration::from_secs(1_800)));
        let home = std::env::temp_dir().join("a");
        let lock = home.join(".gemini/antigravity-agent-hud/agent-hud.lock");
        assert_eq!((ACP.lock.unwrap())(&home), lock);
        let sign_in = ACP.sign_in.unwrap();
        assert_eq!(sign_in[..3], ACP.arguments[..]);
        assert_eq!(sign_in[3], "--login");
        assert!(!ACP.always);
        assert_eq!(session("a"), "antigravity:a");
        assert_eq!(server_session("antigravity:a"), "a");
        assert_eq!(server_session("a"), "a");
    }

    /// The folder is none of those Google's own programs keep theirs in.
    #[test]
    fn its_folder_is_no_other_programs() {
        let theirs = ["antigravity", "antigravity-cli", "antigravity-ide"];
        assert!(!theirs.contains(&OWN_FOLDER));
    }

    #[test]
    fn a_start_names_the_model_as_the_command_line_lists_it_and_its_mode() {
        let asked = Asked {
            model: Some("gemini-4-neon-xhigh"),
            effort: Some("high"),
            permission: Some("plan"),
        };
        // No thinking level of its own: the model's name carries it.
        assert_eq!(
            options(&asked),
            [
                ("model", "gemini-4-neon-xhigh".to_owned()),
                ("mode", "plan".to_owned())
            ]
        );
        assert!(options(&Asked::default()).is_empty());
    }

    #[test]
    fn only_an_interaction_is_a_question() {
        assert!(question("interaction_7"));
        assert!(!question("35c266d8-77ef-4504-b6ef-51d8158af327"));
        assert!(!question(""));
    }

    /// The words are 1.5.24's, from a model call the endpoint refused.
    #[test]
    fn a_failed_turn_is_told_by_its_last_words() {
        let said = "\n⚠ agent executor error: generating and executing: Error 403, Message: made-up failure, Status: FAILED_PRECONDITION, Details: []\n\n";
        assert_eq!(
            failure(said),
            Some("generating and executing: Error 403, Message: made-up failure, Status: FAILED_PRECONDITION, Details: []")
        );
        let after = "Let me look.\n⚠ agent executor error: generating and executing: Error 500\n";
        assert_eq!(failure(after), Some("generating and executing: Error 500"));
        assert_eq!(failure("answer 1 from the endpoint"), None);
        assert_eq!(failure("⚠ take care with this file"), None);
        assert_eq!(failure(""), None);
    }

    #[test]
    fn only_conversations_in_its_own_folder_are_agent_huds() {
        let kept =
            |folder: &str| keeps(&Path::new(".gemini").join(folder).join("conversations/c.db"));
        assert!(kept(OWN_FOLDER));
        assert!(!kept("antigravity"));
        assert!(!kept("antigravity-cli"));
    }
}
