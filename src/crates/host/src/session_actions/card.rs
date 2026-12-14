//! The card an agent's proposal puts up (`proposals`): the sessions by what
//! their clients do, what that does besides, and the answers, each with what
//! it means (`ways`). A phone draws no list, so its question says all of it.
use super::{agent_name, proposals::TOOL, ways};
use agent_hud_runtime::l10n::tr;
use serde_json::{json, Value};

/// How many sessions of each kind the question names, for a phone: it reads
/// no list, and its records have a size.
const NAMED: usize = 12;
/// How much of a title the question shows.
const NAME: usize = 60;
/// The card's one question, as its answers are keyed.
pub(super) const QUESTION: &str = "archive";

/// One answer that archives the card's sessions, with what it does (`ways`).
pub(super) struct Yes {
    pub label: String,
    says: Vec<String>,
    pub here_only: bool,
}

/// The answers that archive `rows`: in the clients that archive theirs too,
/// by name, where there is one, then in Agent HUD alone. Each says what it
/// does, the second also why no client would where none does.
pub(super) fn answers(rows: &[Value]) -> Vec<Yes> {
    use agent_hud_runtime::l10n::{list_separator, tr};
    let (along, not): (Vec<_>, Vec<_>) = rows.iter().partition(|row| goes_along(row));
    let mut clients = Vec::new();
    for row in &along {
        let client = row["archiver"].as_str().unwrap_or_default();
        if !clients.contains(&client) {
            clients.push(client);
        }
    }
    let there = (!clients.is_empty()).then(|| Yes {
        label: tr!(
            "Archive in {{client}} too",
            client = clients.join(list_separator())
        ),
        says: ways::of_each(&along, ways::lines),
        here_only: false,
    });
    let why = match along.is_empty() {
        true => ways::of_each(&not, ways::lines),
        false => Vec::new(),
    };
    let here = Yes {
        label: tr("Agent HUD only"),
        says: why.into_iter().chain(ways::stay_each(rows)).collect(),
        here_only: true,
    };
    there.into_iter().chain([here]).collect()
}

/// What the clients do besides archiving `rows`, for the card to say before
/// anything is archived: worktrees they delete, and side sessions of those
/// listed that they archive along (`takes`), by name, but for one the
/// `card` lists itself.
fn besides(rows: &[&Value], card: &[Value]) -> Vec<String> {
    let takes = |row: &&&Value| row["takes"].is_object();
    let rows = rows.iter().filter(takes).collect::<Vec<_>>();
    let worktrees = rows.iter().filter(|row| row["takes"]["worktree"] == true);
    let worktrees = worktrees.count();
    let mut along = Vec::new();
    for session in rows
        .iter()
        .flat_map(|row| row["takes"]["sessions"].as_array())
        .flatten()
    {
        let name = session["title"].as_str().map(str::to_owned);
        let name = name.unwrap_or_else(|| tr("Untitled session"));
        if card.iter().all(|row| row["id"] != session["id"]) && !along.contains(&name) {
            along.push(name);
        }
    }
    let mut said = Vec::new();
    if worktrees > 0 {
        said.push(tr!(
            count = worktrees,
            "{{count}} worktrees without uncommitted changes are deleted"
        ));
    }
    if !along.is_empty() {
        let names = along.join(agent_hud_runtime::l10n::list_separator());
        said.push(tr!(
            "Finished side sessions are archived too: {{names}}",
            names = names
        ));
    }
    said
}

/// Whether a row's client archives it too, now or later.
pub(super) fn goes_along(row: &Value) -> bool {
    !matches!(row["along"].as_str(), Some("no" | "needsPlugin") | None)
}

/// One kind of the proposed sessions in words: its agents, then the sessions.
fn group(rows: &[&Value], heading: impl Fn(&str) -> String) -> String {
    if rows.is_empty() {
        return String::new();
    }
    let mut agents = Vec::new();
    for row in rows {
        let agent = row["agent"].as_str().unwrap_or_default();
        if !agents.contains(&agent) {
            agents.push(agent);
        }
    }
    let named = rows.iter().take(NAMED).map(|row| {
        let name = row["title"].as_str().filter(|title| !title.is_empty());
        let name = name.map_or_else(|| tr("Untitled session"), str::to_owned);
        format!("• {}", name.chars().take(NAME).collect::<String>())
    });
    let more = rows.len().saturating_sub(NAMED);
    let more = (more > 0).then(|| agent_hud_runtime::l10n::tr!("+{{number}} more", number = more));
    let heading = heading(&agents.join(agent_hud_runtime::l10n::list_separator()));
    std::iter::once(heading)
        .chain(named)
        .chain(more)
        .collect::<Vec<_>>()
        .join("\n")
}

/// The card: the list for the HUD to draw (`archive`), and the same as a
/// question with its answers for a phone or a page that draws no list. Both
/// keep the sessions whose client archives them too apart from the others.
pub(super) fn card(
    (client, session): (&str, &str),
    rows: &[Value],
    reason: &str,
    now: i64,
) -> Value {
    use agent_hud_runtime::l10n::tr;
    let title = tr!(count = rows.len(), "Archive {{count}} sessions");
    let (along, here): (Vec<_>, Vec<_>) = rows.iter().partition(|row| goes_along(row));
    let question = [
        reason.to_owned(),
        group(&along, |agents| {
            tr!("Archived there too: {{clients}}", clients = agents)
        }),
        besides(&along, rows).join("\n"),
        group(&here, |agents| {
            tr!("In Agent HUD only: {{clients}}", clients = agents)
        }),
    ]
    .into_iter()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join("\n\n");
    json!({
        "source": client,
        "client": client,
        "vendor": agent_name(client),
        "sessionId": session,
        "title": title,
        "summary": title,
        "toolName": TOOL,
        "kind": "question",
        "hudOnly": true,
        "input": "",
        "detail": null,
        "cwd": null,
        "createdAt": chrono::DateTime::from_timestamp_millis(now).map(|at| at.to_rfc3339()),
        "allowsAlways": false,
        "stays": true,
        "archive": {"reason":reason,"sessions":rows},
        "questions": [{
            "id": null,
            "answerKey": QUESTION,
            "header": null,
            "question": question,
            "options": answers(rows)
                .into_iter()
                .map(|yes| json!({"label":yes.label,"description":yes.says.join("\n")}))
                .chain([json!({"label":tr("Don't archive"),"description":null})])
                .collect::<Vec<_>>(),
            "multiSelect": false,
        }],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows() -> Vec<Value> {
        ["a", "b"]
            .map(|id| json!({"source":"claude","id":id,"title":id}))
            .to_vec()
    }

    #[test]
    fn a_card_keeps_the_sessions_archived_there_too_apart_from_the_others() {
        let mut rows = rows();
        for row in &mut rows {
            row["agent"] = json!("Claude Code");
            row["along"] = json!("no");
        }
        rows.push(
            json!({"source":"codex","id":"c","title":"c","agent":"Codex","archiver":"Codex","along":"whenFree"}),
        );
        let card = card(("claude", "s"), &rows, "Finished", 0);
        assert_eq!(
            card["questions"][0]["question"],
            "Finished\n\nArchived there too: Codex\n• c\n\nIn Agent HUD only: Claude Code\n• a\n• b"
        );
        assert_eq!(card["archive"]["sessions"].as_array().unwrap().len(), 3);
        // What its client does besides is said before anything is archived:
        // a worktree it deletes, and a side session the card does not list.
        rows[2]["takes"] =
            json!({"worktree":true,"sessions":[{"id":"a","title":"a"},{"id":"d","title":"Side"}]});
        let card = super::card(("claude", "s"), &rows, "", 0);
        let question = card["questions"][0]["question"].as_str().unwrap();
        let first = question.split("\n\nIn Agent HUD only").next().unwrap();
        assert_eq!(
            first,
            "Archived there too: Codex\n• c\n\n1 worktree without uncommitted changes is deleted\nFinished side sessions are archived too: Side"
        );
        assert_eq!(card["hudOnly"], true, "shown while answers here are off");
        let many = vec![json!({"source":"claude","id":"a","title":"x".repeat(500)}); 200];
        let card = super::card(("claude", "s"), &many, "", 0);
        let question = card["questions"][0]["question"].as_str().unwrap();
        assert_eq!(question.lines().count(), NAMED + 2);
        assert!(question.len() < 2_000, "it fits a phone's record");
    }
}
