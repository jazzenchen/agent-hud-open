//! An agent's clients, and the vendor each agent belongs to.
//!
//! A command line and a desktop app are separate clients, and an editor
//! extension belongs to its vendor's command line (owner, 2026-11-18). One
//! agent's data (its sessions' `source`, its account, its hooks) can therefore
//! hold several clients, each with its own switches. The agent's own id names
//! the client left over once the others are told apart, so a switch saved
//! under the agent's id keeps its meaning, and a client split off later starts
//! from that switch until it is set itself.
use crate::l10n::tr;
use crate::naming::surfaces::Category;
use crate::{Discovery, Location};

/// One client of an agent: its id, its name in Settings, the agent whose
/// data it shares, and how Agent HUD tells it is on this computer.
#[derive(Clone, Copy)]
pub struct Client {
    pub id: &'static str,
    pub name: &'static str,
    pub agent: &'static str,
    pub discovery: &'static Discovery,
}

pub const CLAUDE_DESKTOP: &str = "claude-desktop";
pub const CODEX_DESKTOP: &str = "codex-desktop";
pub const ANTIGRAVITY_IDE: &str = "antigravity-ide";
pub const ANTIGRAVITY_CLI: &str = "antigravity-cli";
pub const KIMI_DESKTOP: &str = "kimi-desktop";

const fn gemini(path: &'static str) -> Location {
    Location::home(&["GEMINI_CLI_HOME"], &[".gemini"], path)
}

static CODEX_CLI_FOUND: Discovery = Discovery {
    commands: &["codex"],
    ..Discovery::NONE
};
static CODEX_DESKTOP_FOUND: Discovery = Discovery {
    apps: &["Codex", "ChatGPT"],
    bundles: &["com.openai.codex"],
    ..Discovery::NONE
};
static ANTIGRAVITY_DESKTOP_FOUND: Discovery = Discovery {
    storage: &[gemini("antigravity")],
    apps: &["Antigravity"],
    bundles: &["com.google.antigravity"],
    ..Discovery::NONE
};
static ANTIGRAVITY_IDE_FOUND: Discovery = Discovery {
    storage: &[gemini("antigravity-ide")],
    apps: &["Antigravity IDE"],
    ..Discovery::NONE
};
static ANTIGRAVITY_CLI_FOUND: Discovery = Discovery {
    storage: &[gemini("antigravity-cli")],
    commands: &["agy"],
    ..Discovery::NONE
};

// Both keep their sessions in `.kimi-code`, which says nothing of either.
static KIMI_CLI_FOUND: Discovery = Discovery {
    commands: &["kimi"],
    ..Discovery::NONE
};
/// Known on macOS only: no app's name to look for elsewhere.
static KIMI_DESKTOP_FOUND: Discovery = Discovery {
    bundles: &[crate::kimi::process::DESKTOP_BUNDLE],
    ..Discovery::NONE
};

/// The agents split into clients that have no brand yet, each agent's own
/// id first. One with a brand is split into its brand's engines (`all`).
static REST: &[&[Client]] = &[
    &[
        Client {
            id: "codex",
            name: "Codex CLI",
            agent: "codex",
            discovery: &CODEX_CLI_FOUND,
        },
        Client {
            id: CODEX_DESKTOP,
            name: "Codex Desktop",
            agent: "codex",
            discovery: &CODEX_DESKTOP_FOUND,
        },
    ],
    &[
        Client {
            id: "antigravity",
            name: "Antigravity Desktop",
            agent: "antigravity",
            discovery: &ANTIGRAVITY_DESKTOP_FOUND,
        },
        Client {
            id: ANTIGRAVITY_IDE,
            name: "Antigravity IDE",
            agent: "antigravity",
            discovery: &ANTIGRAVITY_IDE_FOUND,
        },
        Client {
            id: ANTIGRAVITY_CLI,
            name: "Antigravity CLI",
            agent: "antigravity",
            discovery: &ANTIGRAVITY_CLI_FOUND,
        },
    ],
    &[
        Client {
            id: "kimi",
            name: "Kimi Code CLI",
            agent: "kimi",
            discovery: &KIMI_CLI_FOUND,
        },
        Client {
            id: KIMI_DESKTOP,
            name: "Kimi Code Desktop",
            agent: "kimi",
            discovery: &KIMI_DESKTOP_FOUND,
        },
    ],
];

/// Every agent that is split into clients, each agent's own id first: a
/// brand's engines where it has several, then the rest.
static ALL: std::sync::LazyLock<Vec<Vec<Client>>> = std::sync::LazyLock::new(|| {
    let branded = crate::brand::ALL
        .iter()
        .filter(|brand| brand.engines.len() > 1)
        .map(|brand| {
            let mut clients: Vec<Client> = brand
                .engines
                .iter()
                .map(|engine| Client {
                    id: engine.id,
                    name: engine.name,
                    agent: brand.id,
                    discovery: engine.found,
                })
                .collect();
            clients.sort_by_key(|client| client.id != brand.id);
            clients.dedup_by_key(|client| client.id);
            clients
        });
    let rest = REST
        .iter()
        .filter(|clients| crate::brand::by_id(clients[0].agent).is_none())
        .map(|clients| clients.iter().map(|client| Client { ..*client }).collect());
    branded.chain(rest).collect()
});

/// Every split agent's clients.
pub fn all() -> impl Iterator<Item = &'static [Client]> {
    ALL.iter().map(Vec::as_slice)
}

/// The clients an agent is split into; none for an agent that is one client.
pub fn family(agent: &str) -> &'static [Client] {
    all()
        .find(|clients| clients[0].agent == agent)
        .unwrap_or(&[])
}

/// The command-line programs a client's descriptor names: a split client's
/// own, else the agent's. None for a client without a command line, or an
/// id that names no client.
pub fn commands(client: &str) -> &'static [&'static str] {
    discovery(client).map_or(&[], |discovery| discovery.commands)
}

/// Whether a client's descriptor names a desktop app or an IDE.
pub fn has_application(client: &str) -> bool {
    discovery(client)
        .is_some_and(|discovery| !discovery.apps.is_empty() || !discovery.bundles.is_empty())
}

/// A client's descriptor: a split client's own, else the agent's.
fn discovery(client: &str) -> Option<&'static crate::Discovery> {
    all()
        .flat_map(|clients| clients.iter())
        .find(|split| split.id == client)
        .map(|split| split.discovery)
        .or_else(|| {
            crate::ALL
                .iter()
                .find(|agent| agent.id == client && family(agent.id).is_empty())
                .map(|agent| agent.discovery)
        })
}

/// Every client id of an agent: its own id first.
pub fn ids(agent: &str) -> Vec<&str> {
    match family(agent) {
        [] => vec![agent],
        clients => clients.iter().map(|client| client.id).collect(),
    }
}

/// A client split off an agent, by its id (not the agent's own).
pub fn split_off(id: &str) -> Option<&'static Client> {
    all()
        .flat_map(|clients| clients.iter().skip(1))
        .find(|client| client.id == id)
}

/// The agent whose data a client shares: itself for an agent's own id.
pub fn agent_of(id: &str) -> Option<&'static str> {
    split_off(id)
        .map(|client| client.agent)
        .or_else(|| crate::by_id(id).map(|agent| agent.id))
}

/// The client a session of `agent` belongs to, by the client its log names
/// (Claude Code's `entrypoint`, the client `naming::clients::codex_client`
/// names, Antigravity's storage folder, what Kimi Code Desktop marks).
pub fn of_log<'a>(agent: &'a str, client: Option<&str>) -> &'a str {
    match (agent, client) {
        ("claude", Some("claude-desktop" | "claude-desktop-3p" | "local-agent")) => CLAUDE_DESKTOP,
        ("codex", Some("Desktop")) => CODEX_DESKTOP,
        ("antigravity", Some("IDE")) => ANTIGRAVITY_IDE,
        ("antigravity", Some("CLI" | "CLI · exec")) => ANTIGRAVITY_CLI,
        ("kimi", Some("Desktop")) => KIMI_DESKTOP,
        _ => agent,
    }
}

/// The client a hook's caller is, from the surface its agent's rule found
/// (`process::Origin`); None when the rule could not tell, where only the
/// agent is known.
pub fn of_caller<'a>(
    agent: &'a str,
    category: Option<Category>,
    app: Option<&str>,
) -> Option<&'a str> {
    let category = category?;
    Some(match (agent, category, app) {
        ("claude", Category::Desktop, Some("claude" | "cowork")) => CLAUDE_DESKTOP,
        ("codex", Category::Desktop, Some("codex")) => CODEX_DESKTOP,
        ("antigravity", Category::Ide, _) => ANTIGRAVITY_IDE,
        ("antigravity", Category::Cli | Category::Sdk, _) => ANTIGRAVITY_CLI,
        ("kimi", Category::Desktop, Some("kimi")) => KIMI_DESKTOP,
        _ => agent,
    })
}

/// Whether a client is on, from the saved switches (`switch(id)`): its own,
/// else, for a client split off, its agent's, so a client split off after the
/// person turned its agent off stays off. Unset is on.
pub fn is_on(id: &str, switch: &dyn Fn(&str) -> Option<bool>) -> bool {
    switch(id)
        .or_else(|| split_off(id).and_then(|client| switch(client.agent)))
        .unwrap_or(true)
}

/// Whether any client of an agent is on: its data is then read.
pub fn agent_on(agent: &str, switch: &dyn Fn(&str) -> Option<bool>) -> bool {
    ids(agent).into_iter().any(|id| is_on(id, switch))
}

/// The switches to save before `id` changes: each client of its agent that
/// has none yet keeps the value it shows now, so changing one client never
/// moves another.
pub fn settle(id: &str, switch: &dyn Fn(&str) -> Option<bool>) -> Vec<(&'static str, bool)> {
    let Some(agent) = agent_of(id) else {
        return vec![];
    };
    family(agent)
        .iter()
        .filter(|client| client.id != id && switch(client.id).is_none())
        .map(|client| (client.id, is_on(client.id, switch)))
        .collect()
}

/// The vendor an agent belongs to, as the agent list groups its clients: the
/// group's id and name, in the interface language. An agent that is its
/// vendor's only one is a group of its own, named by its own id.
pub fn vendor(agent: &str) -> (String, String) {
    let group = |id: &str, name: String| (id.to_owned(), name);
    match agent {
        "claude" => group("anthropic", "Anthropic".into()),
        "codex" => group("openai", "OpenAI".into()),
        "antigravity" => group("google", "Google".into()),
        // xAI owns Cursor; its accounts can be merged into SuperGrok.
        "cursor" | "grok-cli" | "grok-bot" => group("xai", "xAI".into()),
        "zcode" | "glm" => group("zhipu", tr!("Zhipu AI")),
        "codebuddy" | "codebuddy-cn" | "workbuddy" => group("tencent", tr!("Tencent")),
        "qwen" | "qoder" | "qoder-cn" | "qoder-work" => group("alibaba", tr!("Alibaba")),
        "trae" | "trae-cn" | "ark" => group("bytedance", tr!("ByteDance")),
        "minimax" | "minimax-code" => group("minimax", "MiniMax".into()),
        "kimi" => group("moonshot", tr!("Moonshot AI")),
        own => group(own, String::new()),
    }
}

#[cfg(test)]
#[path = "split_tests.rs"]
mod tests;
