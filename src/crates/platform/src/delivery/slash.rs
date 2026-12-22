//! Claude Code's slash commands as a message: the person's `/name args`
//! goes to the session's own `$.command.run` through Agent HUD's plugin
//! (channel version 3), never as words. Only commands that answer without
//! the terminal are offered: one that opens a panel or a picker waits there
//! for a key nobody presses in a background session, and every later
//! message waits behind it (tested on Claude Code 2.1.341).
use super::*;
use crate::claude_plugin::ClaudeChannel as Channel;

/// The plugin's channel version that runs a model, a thinking level and a
/// slash command a message names.
pub const SWITCHES_VERSION: u64 = 3;

/// Claude Code's own commands that run to their end in a background
/// session: what they print or the turn they start is all they do. The
/// others (`/config`, `/permissions`, `/resume`, `/clear`, which gives the
/// session a new identity, …) are for Claude itself.
const BUILT_IN: &[&str] = &[
    "compact",
    "context",
    "model",
    "effort",
    "init",
    "code-review",
    "security-review",
    "simplify",
    "verify",
    "debug",
    "recap",
    "release-notes",
    "rename",
];

/// Commands that open a picker when they are given nothing to set.
const PICKERS: &[&str] = &["model", "effort"];

/// One slash command a message may run in a session.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SlashCommand {
    /// Without the slash.
    pub name: String,
    pub description: String,
    /// `builtin`, `plugin`, `user` or `mcp`, as Claude Code says.
    pub source: String,
    /// Whether it needs something after its name (`/model opus`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub needs_args: bool,
}

/// `/name args` as a command and what follows it; None for words that are
/// not one (no slash, or nothing a command could be named).
pub fn parse(text: &str) -> Option<(&str, &str)> {
    let rest = text.trim().strip_prefix('/')?;
    let (name, args) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
    let named = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ':' | '.'));
    named.then(|| (name, args.trim()))
}

fn slash_of(request: &SendRequest) -> Option<(&str, &str)> {
    parse(&request.text)
}

/// Whether `/name args` from a message would run to its end.
fn runs(command: &SlashCommand, args: &str) -> bool {
    let offered = command.source != "builtin" || BUILT_IN.contains(&command.name.as_str());
    offered && !(PICKERS.contains(&command.name.as_str()) && args.is_empty())
}

impl LocalClients {
    /// The slash commands a message from the person may run in Claude
    /// session `session` now: none where its plugin is older or it has not
    /// listed them, or messages to Claude are closed to `by`.
    pub fn claude_commands(&self, session: &str, by: By) -> Vec<SlashCommand> {
        let channel = Channel::new(self.paths.claude_channel.clone());
        if by == By::Agent
            || !self
                .conversation_way(Provider::Claude, session)
                .is_some_and(|way| {
                    way.options
                        .contains(&agent_hud_agents::brand::OptionKind::Slash)
                })
            || !self.message_choices(Provider::Claude, session, by).model
            || channel.channel_version(session) < Some(SWITCHES_VERSION)
        {
            return Vec::new();
        }
        channel
            .commands(session)
            .into_iter()
            .filter_map(|value| serde_json::from_value::<SlashCommand>(value).ok())
            .filter(|command| {
                command.source != "builtin" || BUILT_IN.contains(&command.name.as_str())
            })
            .map(|command| SlashCommand {
                needs_args: PICKERS.contains(&command.name.as_str()),
                ..command
            })
            .collect()
    }

    /// Whether `request` may set Claude Code's thinking level, which its
    /// plugin runs first where it runs one; never a permission mode.
    pub(super) fn claude_sets_effort(&self, request: &SendRequest, by: By) -> bool {
        request.provider == Provider::Claude
            && request.permission.is_none()
            && self
                .message_choices(Provider::Claude, &request.session_id, by)
                .reasoning_effort
    }

    /// Refuses words that are a slash command `by` may not run here.
    pub(super) fn check_slash(&self, request: &SendRequest, by: By) -> Result<()> {
        match slash_of(request) {
            Some((name, args)) => self
                .slash_refusal(&request.session_id, name, args, by)
                .map_or(Ok(()), Err),
            None => Ok(()),
        }
    }

    /// Why `/name args` may not go into `session` from `by`: only the
    /// person's own message runs a command, and only one the session lists
    /// that runs to its end there.
    pub(super) fn slash_refusal(
        &self,
        session: &str,
        name: &str,
        args: &str,
        by: By,
    ) -> Option<Failure> {
        if by == By::Agent {
            return Some(Failure::Rejected(
                "Claude plugins run slash commands only for the person".into(),
            ));
        }
        let listed = self
            .claude_commands(session, by)
            .into_iter()
            .find(|command| command.name == name);
        match listed {
            Some(command) if runs(&command, args) => None,
            _ => Some(Failure::Unsupported(format!(
                "/{name} runs only in Claude itself: claude attach {session}"
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_is_its_name_and_what_follows() {
        assert_eq!(parse("/compact"), Some(("compact", "")));
        assert_eq!(parse(" /model  opus "), Some(("model", "opus")));
        assert_eq!(
            parse("/plugin:skill do it"),
            Some(("plugin:skill", "do it"))
        );
        assert_eq!(parse("/"), None);
        assert_eq!(parse("/ compact"), None);
        assert_eq!(parse("/usr/bin is a folder"), None);
        assert_eq!(parse("compact"), None);
    }

    #[test]
    fn a_picker_given_nothing_and_a_panel_do_not_run() {
        let command = |name: &str, source: &str| SlashCommand {
            name: name.into(),
            description: String::new(),
            source: source.into(),
            needs_args: false,
        };
        assert!(runs(&command("compact", "builtin"), ""));
        assert!(runs(&command("model", "builtin"), "opus"));
        assert!(!runs(&command("model", "builtin"), ""));
        assert!(!runs(&command("effort", "builtin"), ""));
        assert!(!runs(&command("config", "builtin"), ""));
        assert!(!runs(&command("clear", "builtin"), ""));
        assert!(runs(&command("my-skill", "user"), ""));
    }
}
