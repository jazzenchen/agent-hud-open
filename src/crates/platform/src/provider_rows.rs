//! Settings → Agents, one row for each agent: the provider table
//! (`agents::provider`) read with what is on this computer. Each row says
//! which of the agent's clients are here (the install record's line for
//! each), whether Agent HUD can talk to one, and which channel each thing
//! Agent HUD does goes through now, with why where it does not go.
//!
//! It is a reading for the person, on this computer's Settings alone: a
//! path names their folders. Nothing that sends a message asks it. What it
//! says of a channel follows from what is installed, allowed and new
//! enough, never from which program runs this minute.
use crate::installs;
use agent_hud_agents::access::Route;
use agent_hud_agents::provider::install::{line, Install};
use agent_hud_agents::provider::route::unmet;
use agent_hud_agents::provider::{
    self, standing, Can, Channel, Client, Kind, Needs, Now, Preference, Provider, Receipt, Standing,
};
use agent_hud_agents::{split, Os};
use serde::Serialize;

/// The system this build runs on.
pub const OS: Os = crate::os::OS;

/// One agent, as its row in Settings shows it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub id: &'static str,
    pub name: &'static str,
    /// Its vendor's group, and the group's name where it has several agents
    /// (`split::vendor`).
    pub group: String,
    pub group_name: String,
    /// The side its smart route tries first for a new session
    /// (`Provider::smart`).
    pub smart: provider::Side,
    /// A channel in use of it drives its own ACP server: the host adds how
    /// that server stands (`acp`).
    pub over_acp: bool,
    /// A client here takes a message (`standing::TALKS`).
    pub talks: bool,
    /// A client here takes one while its session is idle; without it, a
    /// message waits for the session's next turn to end.
    pub wakes: bool,
    pub clients: Vec<ClientLine>,
    pub abilities: Vec<Ability>,
}

/// One client of an agent.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientLine {
    /// Its id in Settings, which its switches and its path are saved under.
    pub id: &'static str,
    pub kind: Kind,
    pub name: &'static str,
    /// Found by the install record, or known by what the caller saw of it
    /// (its sessions, its folder).
    pub here: bool,
    /// The install record's line; none where the record has none for it.
    pub install: Option<installs::Install>,
    /// Whether a path can be set for it (`set_program_path`).
    pub path_settable: bool,
    /// The command a command line is run by, as the person types it.
    pub command: Option<&'static str>,
    /// Its vendor's page on installing it, where Agent HUD names one.
    pub install_page: Option<&'static str>,
    /// The version a channel of it needs, where it is older than that or
    /// its version could not be read: a reminder, never a refusal here.
    pub needs_version: Option<&'static str>,
}

/// One thing Agent HUD does with the agent, for a session of `owner`'s (a
/// new session belongs to nobody yet).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ability {
    pub can: Can,
    pub owner: Option<Kind>,
    /// For a session Agent HUD started itself, where that goes another way
    /// than one another program started.
    pub ours: bool,
    pub receipt: Receipt,
}

/// Tells the install record the oldest version each command line must be,
/// by the channels in use that need one (`Needs::Version`): the number is
/// written once, where the channel is, and handed over here.
pub fn declare_versions() {
    for provider in provider::ALL {
        for client in provider.clients.iter().filter(|one| one.kind == Kind::Cli) {
            let command = split::commands(client.id).first();
            if let (Some(command), Some(least)) = (command, needed(client)) {
                installs::need_version(command, least);
            }
        }
    }
}

/// The vendor's page on installing a client's command line.
fn install_page(client: &str) -> Option<&'static str> {
    match client {
        split::ANTIGRAVITY_CLI => Some("https://antigravity.google/docs/cli/install"),
        _ => None,
    }
}

/// The version `client` must be at least, by its channels in use.
fn needed(client: &Client) -> Option<&'static str> {
    client
        .channels
        .iter()
        .filter(|channel| channel.live())
        .flat_map(|channel| channel.needs.iter())
        .find_map(|need| match need {
            Needs::Version(least) => Some(*least),
            _ => None,
        })
}

/// Every agent's row. `known` says whether a client is known to be here by
/// other evidence than the record (its sessions, its folder), by its id;
/// `allowed` whether the person turned a route on.
pub fn rows(
    record: &[installs::Install],
    os: Os,
    allowed: &dyn Fn(&Route) -> bool,
    known: &dyn Fn(&str) -> bool,
) -> Vec<Row> {
    provider::ALL
        .iter()
        .map(|provider| row(provider, record, os, allowed, known))
        .collect()
}

fn row(
    provider: &'static Provider,
    record: &[installs::Install],
    os: Os,
    allowed: &dyn Fn(&Route) -> bool,
    known: &dyn Fn(&str) -> bool,
) -> Row {
    let version = |kind| provider::install::version(record, provider, kind);
    let found = |client: &Client| provider::install::installed(record, provider, client.kind);
    let here = |client: &Client| found(client) || known(client.id);
    // A client known only by its sessions counts as installed for where the
    // provider stands: its hooks and plugin work wherever its program is.
    let mut present = record.to_vec();
    for client in provider.clients {
        if here(client) && !found(client) {
            present.retain(|one| line(std::slice::from_ref(one), client).is_none());
            present.push(Install::here(client.id, client.kind));
        }
    }
    let now = |client: &Client, channel: &Channel| {
        if !here(client) {
            return Now::Absent;
        }
        unmet(channel, os, allowed, version(client.kind)).unwrap_or(Now::Ready)
    };
    let usable = |client: &Client, what: Can| {
        here(client)
            && client
                .ways(what)
                .any(|channel| now(client, channel) == Now::Ready)
    };
    let smart = Preference::Smart;
    let talks = standing(provider, &present, os, allowed, smart, false) == Standing::Talks;
    let wakes = provider
        .clients
        .iter()
        .any(|client| usable(client, Can::Idle));
    let (group, group_name) = split::vendor(provider.id);
    let clients = provider
        .clients
        .iter()
        .map(|client| {
            let install = line(record, client).cloned();
            let needs = needed(client).filter(|least| {
                install.as_ref().is_some_and(|install| install.found)
                    && !version(client.kind)
                        .is_some_and(|has| provider::install::at_least(has, least))
            });
            ClientLine {
                id: client.id,
                kind: client.kind,
                name: client.name,
                here: here(client),
                path_settable: install.is_some(),
                command: (client.kind == Kind::Cli)
                    .then(|| split::commands(client.id).first().copied())
                    .flatten(),
                install_page: (client.kind == Kind::Cli)
                    .then(|| install_page(client.id))
                    .flatten(),
                install,
                needs_version: needs,
            }
        })
        .collect();
    let mut abilities = Vec::new();
    let described = |what: Can| {
        provider
            .clients
            .iter()
            .any(|client| client.channels.iter().any(|channel| channel.can(what)))
    };
    for what in Can::ALL.into_iter().filter(|what| described(*what)) {
        let ask = |owner| provider::route(provider, smart, &[what], owner, &now);
        if what == Can::Start || what == Can::StartModel {
            let what = [Can::Start, what];
            let receipt = provider::route(provider, smart, &what[..], None, &now);
            abilities.push(Ability {
                can: what[1],
                owner: None,
                ours: false,
                receipt,
            });
            continue;
        }
        for client in provider.clients.iter().filter(|client| here(client)) {
            let owner = Some(client.kind);
            let receipt = ask(owner);
            let own = provider::route_own(provider, smart, &[what], owner, &now);
            let differs = own.took != receipt.took;
            abilities.push(Ability {
                can: what,
                owner,
                ours: false,
                receipt,
            });
            if differs {
                abilities.push(Ability {
                    can: what,
                    owner,
                    ours: true,
                    receipt: own,
                });
            }
        }
    }
    Row {
        id: provider.id,
        name: provider.name,
        group,
        group_name,
        smart: provider.smart,
        over_acp: provider
            .channels()
            .iter()
            .any(|(_, channel)| channel.means == provider::Means::Acp && channel.live()),
        talks,
        wakes,
        clients,
        abilities,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent_hud_agents::antigravity::routes::{AGY, LANGUAGE_SERVER};
    use agent_hud_agents::provider::install::Source;
    use agent_hud_agents::provider::{Means, Reason};

    fn install(client: &str, surface: Kind, version: Option<&str>) -> installs::Install {
        installs::Install {
            path: Some(std::env::temp_dir().join(client)),
            source: Some(Source::Path),
            version: version.map(str::to_owned),
            ..Install::here(client, surface)
        }
    }
    fn of(rows: Vec<Row>, id: &str) -> Row {
        rows.into_iter().find(|row| row.id == id).unwrap()
    }
    fn took(row: &Row, can: Can, owner: Option<Kind>) -> Option<Means> {
        took_in(row, can, owner, false)
    }
    fn took_in(row: &Row, can: Can, owner: Option<Kind>, ours: bool) -> Option<Means> {
        let mut all = row.abilities.iter();
        let ability = all.find(|one| (one.can, one.owner, one.ours) == (can, owner, ours));
        ability.and_then(|one| one.receipt.took.map(|way| way.channel))
    }

    /// Every agent has one row, in the agents' order, whatever is here.
    #[test]
    fn every_agent_has_one_row() {
        let rows = rows(&[], Os::MacOs, &|_| false, &|_| false);
        let ids: Vec<_> = rows.iter().map(|row| row.id).collect();
        // Every agent that has not moved to its brand.
        let moved = |id: &&str| agent_hud_agents::brand::by_id(id).is_none();
        let agents = agent_hud_agents::ALL.iter().map(|agent| agent.id);
        assert_eq!(ids, agents.filter(moved).collect::<Vec<_>>());
        assert!(rows.iter().all(|row| !row.talks && !row.wakes));
        assert!(rows
            .iter()
            .all(|row| row.clients.iter().all(|client| !client.here)));
    }

    /// The record's lines land on the provider's clients by id and end: an
    /// agent whose IDE and command line share an id gets each its own.
    #[test]
    fn a_line_of_the_record_is_its_clients() {
        let record = [
            install("kimi", Kind::Cli, Some("1.0.0")),
            install("qoder", Kind::Ide, None),
        ];
        let rows = rows(&record, Os::MacOs, &|_| false, &|_| false);
        let kimi = of(rows, "kimi");
        let here: Vec<_> = kimi.clients.iter().map(|c| (c.kind, c.here)).collect();
        assert_eq!(here, [(Kind::Desktop, false), (Kind::Cli, true)]);
        assert!(kimi.talks);
        let qoder = of(
            super::rows(&record, Os::MacOs, &|_| false, &|_| false),
            "qoder",
        );
        let here: Vec<_> = qoder.clients.iter().map(|c| (c.kind, c.here)).collect();
        assert_eq!(here, [(Kind::Ide, true), (Kind::Cli, false)]);
        // Its IDE hands a message over when a turn ends, and never wakes.
        assert!(qoder.talks && !qoder.wakes);
    }

    /// A client known by its sessions alone counts as here, with no line.
    #[test]
    fn a_client_known_by_its_sessions_is_here() {
        let rows = rows(&[], Os::MacOs, &|_| false, &|id| id == "cursor");
        let cursor = of(rows, "cursor");
        assert!(cursor.talks && cursor.clients[0].here);
        assert!(cursor.clients[0].install.is_none());
    }

    /// Antigravity's command line goes by what is allowed and how new it
    /// is: its server on the agy route from 1.5.22, a run of it before, and
    /// the app's sessions only through the language server.
    #[test]
    fn antigravity_follows_its_routes_and_its_version() {
        let record = |version| {
            [
                install("antigravity", Kind::Desktop, None),
                install("antigravity-cli", Kind::Cli, Some(version)),
            ]
        };
        let with = |version, on: &[&'static Route]| {
            let rows = rows(
                &record(version),
                Os::MacOs,
                &|route| on.contains(&route),
                &|_| false,
            );
            of(rows, "antigravity")
        };
        let off = with("1.5.24", &[]);
        assert!(!off.talks);
        assert_eq!(off.abilities[0].receipt.reason, Reason::NotAllowed);

        let agy = with("1.5.24", &[&AGY]);
        assert!(agy.talks && agy.wakes);
        assert_eq!(took(&agy, Can::Start, None), Some(Means::Acp));
        // Its server takes the sessions Agent HUD started, and no other.
        assert_eq!(
            took_in(&agy, Can::Idle, Some(Kind::Cli), true),
            Some(Means::Acp)
        );
        assert_eq!(took(&agy, Can::Idle, Some(Kind::Cli)), None);
        assert_eq!(took(&agy, Can::StartModel, None), Some(Means::Acp));
        assert_eq!(took(&agy, Can::Idle, Some(Kind::Desktop)), None);
        assert!(agy
            .clients
            .iter()
            .all(|client| client.needs_version.is_none()));

        let old = with("1.5.10", &[&AGY]);
        assert_eq!(took(&old, Can::Start, None), Some(Means::Run));
        assert_eq!(took(&old, Can::Idle, Some(Kind::Cli)), None);
        assert_eq!(old.clients[2].needs_version, Some("1.5.22"));
        assert!(!old.talks);

        let server = with("1.5.24", &[&LANGUAGE_SERVER]);
        assert_eq!(
            took(&server, Can::Idle, Some(Kind::Desktop)),
            Some(Means::LanguageServer)
        );
        assert_eq!(took(&server, Can::Start, None), Some(Means::LanguageServer));
    }

    /// A line that was looked for and not found is no installation, and
    /// the copy a desktop app carries is the command line, marked as such.
    #[test]
    fn only_found_lines_are_installations() {
        let mut missing = install("antigravity-cli", Kind::Cli, None);
        missing.found = false;
        let mut carried = install("kimi", Kind::Cli, Some("2.1.0"));
        carried.source = Some(Source::App);
        let rows = rows(&[missing, carried], Os::MacOs, &|_| false, &|_| false);
        let absent = &rows
            .iter()
            .find(|row| row.id == "antigravity")
            .unwrap()
            .clients;
        assert!(absent.iter().all(|client| !client.here));
        let kimi = &rows.iter().find(|row| row.id == "kimi").unwrap().clients[1];
        let source = kimi.install.as_ref().and_then(|install| install.source);
        assert_eq!((kimi.here, source), (true, Some(Source::App)));
    }
}
