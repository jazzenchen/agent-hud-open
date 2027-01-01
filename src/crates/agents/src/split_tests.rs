use super::*;
use std::collections::HashMap;

fn switches(saved: &[(&str, bool)]) -> impl Fn(&str) -> Option<bool> {
    let saved: HashMap<String, bool> = saved.iter().map(|(k, v)| (k.to_string(), *v)).collect();
    move |id| saved.get(id).copied()
}

/// Each family starts with its agent's own id, every id is unique and none
/// is taken by another agent.
#[test]
fn families_keep_the_agent_id_first() {
    let mut seen = std::collections::HashSet::new();
    for clients in all() {
        assert!(crate::by_id(clients[0].id).is_some());
        assert_eq!(clients[0].id, clients[0].agent);
        for client in clients.iter() {
            assert!(seen.insert(client.id), "{} twice", client.id);
            assert_eq!(client.agent, clients[0].agent);
        }
        for client in clients.iter().skip(1) {
            assert!(
                crate::by_id(client.id).is_none(),
                "{} is an agent",
                client.id
            );
            assert_eq!(agent_of(client.id), Some(client.agent));
        }
    }
    assert_eq!(ids("claude"), ["claude", CLAUDE_DESKTOP]);
    assert_eq!(ids("cursor"), ["cursor"]);
    assert_eq!(ids("grok-cli"), ["grok-cli", "grok-build"]);
    assert_eq!(ids("grok-bot"), ["grok-bot"]);
    assert_eq!(
        source_ids("cursor").collect::<Vec<_>>(),
        ["cursor", "grok-build"]
    );
    assert_eq!(source_ids("grok-cli").collect::<Vec<_>>(), ["grok-cli"]);
    assert_eq!(agent_of("cursor"), Some("cursor"));
    assert_eq!(agent_of("nobody"), None);
}

/// A session goes to the client its log names; an editor extension or a
/// script stays with its vendor's command line.
#[test]
fn logs_name_their_client() {
    assert_eq!(of_log("claude", Some("cli")), "claude");
    assert_eq!(of_log("claude", Some("claude-vscode")), "claude");
    assert_eq!(of_log("claude", Some("sdk-ts")), "claude");
    assert_eq!(of_log("claude", Some("claude-desktop")), CLAUDE_DESKTOP);
    assert_eq!(of_log("claude", Some("local-agent")), CLAUDE_DESKTOP);
    assert_eq!(of_log("claude", None), "claude");
    assert_eq!(of_log("codex", Some("Desktop")), CODEX_DESKTOP);
    assert_eq!(of_log("codex", Some("IDE")), "codex");
    assert_eq!(of_log("codex", Some("CLI · exec")), "codex");
    assert_eq!(of_log("antigravity", Some("Desktop")), "antigravity");
    assert_eq!(of_log("antigravity", Some("IDE")), ANTIGRAVITY_IDE);
    assert_eq!(of_log("antigravity", Some("CLI")), ANTIGRAVITY_CLI);
    assert_eq!(of_log("kimi", Some("Desktop")), KIMI_DESKTOP);
    assert_eq!(of_log("kimi", None), "kimi");
    assert_eq!(of_log("cursor", Some("Desktop")), "cursor");
}

/// A hook's caller is known only when its agent's rule found a surface.
#[test]
fn callers_name_their_client() {
    use Category::*;
    assert_eq!(
        of_caller("claude", Some(Desktop), Some("claude")),
        Some(CLAUDE_DESKTOP)
    );
    assert_eq!(
        of_caller("claude", Some(Desktop), Some("cowork")),
        Some(CLAUDE_DESKTOP)
    );
    assert_eq!(of_caller("claude", Some(Ide), None), Some("claude"));
    assert_eq!(of_caller("claude", None, None), None);
    assert_eq!(
        of_caller("codex", Some(Desktop), Some("codex")),
        Some(CODEX_DESKTOP)
    );
    // A Codex app-server Agent HUD itself started is no Codex Desktop.
    assert_eq!(
        of_caller("codex", Some(Desktop), Some("agent-hud")),
        Some("codex")
    );
    assert_eq!(
        of_caller("antigravity", Some(Sdk), None),
        Some(ANTIGRAVITY_CLI)
    );
    assert_eq!(
        of_caller("antigravity", Some(Ide), Some("antigravity")),
        Some(ANTIGRAVITY_IDE)
    );
    assert_eq!(
        of_caller("antigravity", Some(Desktop), Some("antigravity")),
        Some("antigravity")
    );
    assert_eq!(
        of_caller("kimi", Some(Desktop), Some("kimi")),
        Some(KIMI_DESKTOP)
    );
    assert_eq!(of_caller("kimi", Some(Cli), Some("iterm")), Some("kimi"));
    // Agent HUD drives the command line; an unknown caller is neither.
    assert_eq!(
        of_caller("kimi", Some(Desktop), Some("agenthud")),
        Some("kimi")
    );
    assert_eq!(of_caller("kimi", None, None), None);
}

/// Turning one of Kimi's clients off leaves the other's hooks and sessions
/// on, and so those of a caller nothing tells apart.
#[test]
fn turning_one_kimi_client_off_keeps_the_other() {
    use Category::*;
    for (off, on) in [("kimi", KIMI_DESKTOP), (KIMI_DESKTOP, "kimi")] {
        let mut saved = settle(off, &switches(&[]));
        saved.push((off, false));
        let saved = switches(&saved);
        assert!(!is_on(off, &saved) && is_on(on, &saved), "{off}");
        assert!(agent_on("kimi", &saved));
        let desktop = of_caller("kimi", Some(Desktop), Some("kimi")).unwrap();
        let cli = of_caller("kimi", Some(Cli), None).unwrap();
        assert_ne!(is_on(desktop, &saved), is_on(cli, &saved));
    }
}

/// The folder both keep their sessions in makes neither look installed.
#[test]
fn kimis_clients_are_found_apart() {
    let [cli, desktop] = family("kimi") else {
        panic!("two clients");
    };
    assert_eq!(cli.discovery.commands, ["kimi"]);
    assert_eq!(desktop.discovery.bundles, ["com.kimi.code.desktop"]);
    assert!(desktop.discovery.commands.is_empty() && desktop.discovery.apps.is_empty());
    for client in [cli, desktop] {
        assert!(client.discovery.storage.is_empty());
        assert!(client.discovery.sessions.is_empty());
    }
}

/// A client split off follows its agent's saved switch until it has its own;
/// settling before a change freezes the others where they stand.
#[test]
fn split_clients_start_from_their_agent() {
    let off = switches(&[("claude", false)]);
    assert!(!is_on(CLAUDE_DESKTOP, &off));
    assert!(!agent_on("claude", &off));
    let mixed = switches(&[("claude", false), (CLAUDE_DESKTOP, true)]);
    assert!(is_on(CLAUDE_DESKTOP, &mixed));
    assert!(agent_on("claude", &mixed));
    assert!(is_on(CODEX_DESKTOP, &switches(&[])));

    assert_eq!(settle("claude", &off), vec![(CLAUDE_DESKTOP, false)]);
    assert_eq!(settle(CLAUDE_DESKTOP, &off), vec![]);
    assert_eq!(
        settle(ANTIGRAVITY_CLI, &switches(&[])),
        vec![("antigravity", true), (ANTIGRAVITY_IDE, true)]
    );
    assert_eq!(
        settle("grok-cli", &off),
        vec![(crate::grok::build::CLIENT, true)]
    );
    assert!(settle("cursor", &off).is_empty());
    let build_only = switches(&[("cursor", false), ("grok-cli", false), ("grok-build", true)]);
    assert!(agent_on("cursor", &build_only));
    assert!(!agent_on("grok-cli", &build_only));
}

/// Agents of one vendor share a group; the rest are groups of their own.
#[test]
fn vendors_group_their_agents() {
    assert_eq!(vendor("qoder").0, vendor("qwen").0);
    assert_eq!(vendor("ark").0, vendor("trae").0);
    assert_eq!(vendor("claude").1, "Anthropic");
    assert_eq!(vendor("cursor"), ("xai".to_owned(), "xAI".to_owned()));
    assert_eq!(vendor("cursor").0, vendor("grok-bot").0);
    assert_eq!(vendor("deepseek"), ("deepseek".to_owned(), String::new()));
}
