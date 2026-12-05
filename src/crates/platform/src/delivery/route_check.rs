//! The double run: what delivery does, said again by the provider table
//! (`agents::provider::route`), and where the two differ.
//!
//! Delivery still decides everything by its own tables
//! (`Provider::abilities_of`, each client's transport). Beside it, the
//! channels those tables stand for are named here (`means`), a test holds
//! them to the provider table client by client (`tests`), and each message
//! that went is asked of `route` once more: a difference is kept
//! (`disagreements`) and nothing else happens. Nobody is told and nothing
//! is sent another way. Once none is left, a route preference can be put
//! into delivery by reading `route` instead.
use super::{Client, Idle, Operation, Provider, SendRequest, Starts, Takes};
use agent_hud_agents::access::Route;
use agent_hud_agents::provider::route::unmet;
use agent_hud_agents::provider::{self, Can, Means, Now, Preference};
use serde::Serialize;
use std::sync::{Mutex, PoisonError};

/// The channels delivery's own tables use for `what` with `client` of
/// `provider`, whichever of them takes it at the time.
pub(crate) fn means(provider: Provider, client: Client, what: Can) -> Vec<Means> {
    use Means::*;
    let row = provider.abilities_of(client);
    let takes = || match (row.takes, provider) {
        (Takes::Plugin, _) => vec![Plugin],
        (Takes::StopHook, _) => vec![Hooks],
        (Takes::Observer, _) => vec![Observer],
        // Codex: its app's own channel, a terminal that has the thread, the
        // daemon, its queue. Antigravity: its language server, and `agy
        // acp` for what that started.
        (Takes::App, Provider::Codex) if client == Client::Cli => vec![Terminal, Daemon, Queue],
        (Takes::App, Provider::Codex) => vec![DesktopApp],
        (Takes::App, _) if client == Client::Cli => vec![Acp, LanguageServer],
        (Takes::App, _) => vec![LanguageServer],
    };
    match what {
        Can::TurnEnd => takes(),
        Can::Idle => match row.idle {
            Idle::Nothing => vec![],
            Idle::Same => takes(),
            Idle::Rewake => vec![Hooks],
            // Kimi Code: KAP wherever it is wired in, which stands before
            // its ACP server everywhere.
            Idle::Acp => vec![Kap],
        },
        Can::Start if row.starts == Starts::Nobody => vec![],
        Can::Start => match (provider, client) {
            (Provider::Claude, Client::Cli) => vec![Run],
            (Provider::Codex, Client::Cli) => vec![Daemon, Queue],
            (Provider::Codex, _) => vec![DesktopApp],
            (Provider::Antigravity, Client::Cli) => vec![Acp, LanguageServer, Run],
            (Provider::Antigravity, _) => vec![LanguageServer],
            (Provider::DeepSeek, _) => vec![Plugin],
            (Provider::Kimi, Client::Cli) => vec![Kap],
            (Provider::Pi | Provider::OpenCode, _) => vec![Run],
            _ => vec![],
        },
        Can::Steer if !row.steer => vec![],
        Can::Steer => match (provider, client) {
            (Provider::Codex, Client::Cli) => vec![Terminal],
            (Provider::Codex, _) => vec![DesktopApp],
            _ => takes(),
        },
        Can::Model if !row.model_per_message => vec![],
        Can::Model => match provider {
            Provider::Antigravity => vec![LanguageServer],
            _ => takes(),
        },
        // Answers and reading go by hooks and files, which no row of
        // delivery's lists; a model at a start is `SessionStarts`'.
        Can::Answer | Can::StartModel | Can::Read => vec![],
    }
}

/// A message delivery sent that the provider table would not have sent
/// that way.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Disagreement {
    pub provider: &'static str,
    /// What was asked for, as the table names it.
    pub what: Vec<Can>,
    /// The channel the table names, where it names one.
    pub table: Option<Means>,
    /// The table's reason, where it sends nothing.
    pub reason: provider::Reason,
    /// The channels delivery's tables use for it.
    pub delivery: Vec<Means>,
}

/// The last differences seen, oldest first; never more than this many.
const KEPT: usize = 64;
static SEEN: Mutex<Vec<Disagreement>> = Mutex::new(Vec::new());

/// The differences seen since Agent HUD started.
pub fn disagreements() -> Vec<Disagreement> {
    SEEN.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// What `request` asks for, as the table names it; none for what the table
/// has no ability for (stopping a turn).
fn asked(request: &SendRequest) -> Option<Vec<Can>> {
    let mut what = match request.operation {
        Operation::Steer => vec![Can::Steer],
        Operation::Automatic | Operation::Enqueue => vec![Can::TurnEnd],
        Operation::Start | Operation::Interrupt => return None,
    };
    if request.model.is_some() {
        what.push(Can::Model);
    }
    Some(what)
}

/// The table's answer for a message delivery took: whether it differs.
/// `own` says the session is one Agent HUD's server started; `allowed`
/// which routes are on. A channel's version is not known here, so it counts
/// as new enough: delivery found that out by sending.
pub(crate) fn compare(
    request: &SendRequest,
    own: bool,
    allowed: &dyn Fn(&Route) -> bool,
    os: agent_hud_agents::Os,
) -> Option<Disagreement> {
    let what = asked(request)?;
    let table = provider::by_id(request.provider.as_str())?;
    let now =
        |_: &provider::Client, channel: &provider::Channel| match unmet(channel, os, allowed, None)
        {
            None | Some(Now::TooOld) => Now::Ready,
            Some(other) => other,
        };
    let route = if own {
        provider::route_own
    } else {
        provider::route
    };
    // Whose the session is is not known to a send: either row may be it.
    let mut delivery = Vec::new();
    for client in [Client::Cli, Client::Other] {
        for can in &what {
            for one in means(request.provider, client, *can) {
                if !delivery.contains(&one) {
                    delivery.push(one);
                }
            }
        }
    }
    let receipt = route(table, Preference::Smart, &what, None, &now);
    let same = receipt
        .took
        .is_some_and(|way| delivery.contains(&way.channel));
    // A session nobody can place is the one thing the table holds back
    // where delivery sends by the client's common row.
    (!same).then(|| Disagreement {
        provider: table.id,
        what,
        table: receipt.took.map(|way| way.channel),
        reason: receipt.reason,
        delivery,
    })
}

/// Keeps a difference, the newest last.
pub(crate) fn note(difference: Option<Disagreement>) {
    let Some(difference) = difference else { return };
    let mut seen = SEEN.lock().unwrap_or_else(PoisonError::into_inner);
    if !seen.contains(&difference) {
        if seen.len() == KEPT {
            seen.remove(0);
        }
        seen.push(difference);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent_hud_agents::provider::Kind;
    use agent_hud_agents::Os;

    /// The provider table's channels in use for `what` with `provider`'s
    /// clients of delivery's `client` row, on `os`.
    fn listed(
        provider: &provider::Provider,
        client: Client,
        what: Can,
        os: agent_hud_agents::Os,
    ) -> Vec<Means> {
        let of = |kind: Kind| (kind == Kind::Cli) == (client == Client::Cli);
        let mut all = Vec::new();
        for one in provider.clients.iter().filter(|one| of(one.kind)) {
            for channel in one.ways(what).filter(|channel| channel.runs_on(os)) {
                if !all.contains(&channel.means) {
                    all.push(channel.means);
                }
            }
        }
        all
    }

    /// Every path delivery has, client by client and thing by thing, beside
    /// the provider table's channels for the same: where they name the same
    /// channels nothing is listed, and what is listed is each a known
    /// difference with its reason.
    #[test]
    fn deliverys_paths_are_the_tables_channels() {
        let mut differ = Vec::new();
        for agent in agent_hud_agents::ALL {
            let table = provider::by_id(agent.id).unwrap();
            let Some(old) = Provider::parse(agent.id) else {
                // No row of delivery's: the table sends it nothing either.
                for what in [Can::TurnEnd, Can::Idle, Can::Start, Can::Steer, Can::Model] {
                    assert!(!table.can(what), "{} {what:?}", agent.id);
                }
                continue;
            };
            for client in [Client::Cli, Client::Other] {
                let has = |kind: Kind| (kind == Kind::Cli) == (client == Client::Cli);
                if !table.clients.iter().any(|one| has(one.kind)) {
                    continue;
                }
                for what in [Can::TurnEnd, Can::Idle, Can::Start, Can::Steer, Can::Model] {
                    for os in [Os::MacOs, Os::Windows, Os::Linux] {
                        let mut listed = listed(table, client, what, os);
                        let takes = super::super::takes_messages_on(agent.id, os);
                        let mut does = means(old, client, what);
                        // A hook is launched only where its system has one.
                        if !takes {
                            does.retain(|one| !matches!(one, Means::Hooks | Means::Observer));
                        }
                        // Codex's daemon and terminal are Unix's.
                        if os == Os::Windows {
                            does.retain(|one| !matches!(one, Means::Daemon | Means::Terminal));
                        }
                        listed.sort_by_key(|one| one.id());
                        does.sort_by_key(|one| one.id());
                        let line = format!(
                            "{} {client:?} {what:?}: table {listed:?}, delivery {does:?}",
                            agent.id
                        );
                        if listed != does && !differ.contains(&line) {
                            differ.push(line);
                        }
                    }
                }
            }
        }
        // Each is delivery's own tables at odds with what delivery does,
        // and the provider table says what it does:
        let known = [
            // `abilities_of(Codex).model_per_message` is false, and Codex's
            // delivery hands a model to a thread a terminal has loaded
            // (`delivery::codex::unix::deliver`, `takes_choices`).
            "codex Cli Model: table [Terminal], delivery []",
            // `abilities_of(Kimi, Other)` reaches no idle session and starts
            // none, and `may_wake` and `starts_over_kap` do both over KAP
            // for any Kimi session, the desktop app's too: its app serves it.
            "kimi Other Idle: table [Kap], delivery []",
            "kimi Other Start: table [Kap], delivery []",
        ];
        assert_eq!(differ, known, "{}", differ.join("\n"));
    }

    fn request(provider: Provider) -> SendRequest {
        let fields = serde_json::json!({"provider": provider, "sessionId": "s", "requestId": "r"});
        serde_json::from_value(fields).unwrap()
    }

    /// A message of each kind delivery sends, asked of the table again:
    /// the only difference is the model a Codex terminal takes.
    #[test]
    fn a_sent_message_is_one_the_table_sends_the_same_way() {
        let all = |_: &Route| true;
        let mut differ = Vec::new();
        for provider in Provider::ALL {
            let mut request = request(provider);
            let row = provider.abilities();
            let mut kinds = vec![(Operation::Automatic, false)];
            kinds.extend(row.steer.then_some((Operation::Steer, false)));
            kinds.extend(
                row.model_per_message
                    .then_some((Operation::Automatic, true)),
            );
            for (operation, model) in kinds {
                request.operation = operation;
                request.model = model.then(|| "m".into());
                for own in [false, true] {
                    if let Some(found) = compare(&request, own, &all, Os::MacOs) {
                        differ.push((found.provider, found.what, found.table));
                    }
                }
            }
            // Stopping a turn is none of the table's abilities.
            request.operation = Operation::Interrupt;
            assert!(compare(&request, false, &all, Os::MacOs).is_none());
        }
        assert_eq!(differ, []);
        // With no route on, the table sends Antigravity nothing, and
        // delivery refuses before it sends: nothing is compared then. Were
        // it sent all the same, that would be kept.
        let antigravity = request(Provider::Antigravity);
        let found = compare(&antigravity, false, &|_| false, Os::MacOs).unwrap();
        assert_eq!(
            (found.table, found.reason),
            (None, provider::Reason::NotAllowed)
        );
        note(Some(found.clone()));
        note(Some(found.clone()));
        let kept = disagreements();
        assert_eq!(kept.iter().filter(|one| **one == found).count(), 1);
    }
}
