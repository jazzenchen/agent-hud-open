//! What archiving a session does, in words, by the way its agent is asked
//! (`wayIn`) or why it is not (`cannot`): for the answers of a card on a
//! phone, which reads no list. The windows have the same in
//! `packages/hud/src/archive-ways.ts`, and Web Remote in its own words.
use super::card::goes_along;
use agent_hud_runtime::l10n::tr;
use serde_json::Value;

/// What archiving the session of `row` in its client does or waits for, or
/// why that client does not archive it: always a line at least.
pub(super) fn lines(row: &Value) -> Vec<String> {
    match goes_along(row) {
        true => does(row),
        false => vec![why_not(row)],
    }
}

fn does(row: &Value) -> Vec<String> {
    let client = row["archiver"].as_str().unwrap_or_default();
    let waits = match (row["along"].as_str(), row["waitsFor"].as_str()) {
        (Some("whenRunning"), Some("session")) => Some(tr!(
            "Archived there once another session is open in {{client}}",
            client = client
        )),
        (Some("whenRunning"), _) => Some(tr!(
            "{{client}} isn't open, archived once it is",
            client = client
        )),
        (Some("whenFree"), Some("codexApp")) => {
            Some(tr("The Codex app has it open, archived once it lets go"))
        }
        (Some("whenFree"), Some("codexCli")) => Some(tr(
            "Codex has it open in a terminal, archived once you exit it",
        )),
        (Some("whenFree"), _) => Some(tr!(
            "{{client}} is using it, archived once it lets go",
            client = client
        )),
        _ => None,
    };
    let by = match row["wayIn"].as_str() {
        Some("claudeSession") => Some(tr(
            "The Claude app archives it, then lists it under its Archived",
        )),
        Some("codexServer") => Some(tr("No longer listed in the Codex app or command line")),
        Some("languageServer") => Some(tr(
            "Archived through Antigravity's local service. Google doesn't support other apps using it",
        )),
        // A server of its own, started for this alone.
        Some("kimiWeb" | "qwenServer") => Some(tr!(
            "Agent HUD starts {{client}} in the background for it, then closes it. No longer listed there",
            client = client
        )),
        _ if waits.is_none() => Some(tr!(
            "{{client}} archives it, and no longer lists it",
            client = client
        )),
        _ => None,
    };
    waits.into_iter().chain(by).collect()
}

fn why_not(row: &Value) -> String {
    let client = row["clientName"].as_str().unwrap_or_default();
    if row["along"] == "needsPlugin" {
        return tr!("{{client}} needs Agent HUD's plugin first", client = client);
    }
    match row["cannot"].as_str() {
        Some("noArchive") => tr("This command line has no archive"),
        Some("appOnly") => tr("Only its own app can archive it"),
        Some("needsKey") => tr("It asks other apps for an API key"),
        Some("notYet") => tr!(
            "Agent HUD can't do this for {{client}} yet",
            client = client
        ),
        Some("needsUpdate") => tr!(
            "Update {{client}} first, this version can't",
            client = client
        ),
        Some("notInstalled") => tr!(
            "{{client}}'s command line isn't on this computer",
            client = client
        ),
        Some("folderGone") => tr("Its project folder is gone"),
        Some("turnedOff") => tr!(
            "Turned off for {{client}} in Agent HUD's settings",
            client = client
        ),
        _ => tr!("{{client}} can't be asked from here", client = client),
    }
}

fn named(client: &str, line: &str) -> String {
    tr!("{{client}}: {{line}}", client = client, line = line)
}

/// What stays as it was once the session is archived in Agent HUD alone.
pub(super) fn stays(row: &Value) -> String {
    let client = row["clientName"].as_str().unwrap_or_default();
    match row["reopens"].as_str() {
        Some(command) => tr!("Still opens with {{command}}", command = command),
        None => tr!("{{client}}'s own list stays as it is", client = client),
    }
}

/// The same for several sessions: one line for all the lists, and how the
/// sessions of a client are opened that has a command for it.
pub(super) fn stay_each(rows: &[Value]) -> Vec<String> {
    let mut clients = Vec::<&Value>::new();
    for row in rows {
        if !clients
            .iter()
            .any(|one| one["clientName"] == row["clientName"])
        {
            clients.push(row);
        }
    }
    if clients.len() < 2 {
        return clients.into_iter().map(stays).collect();
    }
    let (opened, lists): (Vec<_>, Vec<_>) = clients
        .into_iter()
        .partition(|row| row["reopens"].is_string());
    let lists = match lists.len() {
        0 | 1 => lists.into_iter().map(stays).collect(),
        _ => vec![tr("Their own lists stay as they are")],
    };
    let opened = opened.into_iter().map(|row| {
        let client = row["clientName"].as_str().unwrap_or_default();
        named(client, &stays(row))
    });
    lists.into_iter().chain(opened).collect()
}

/// `words` of each client once, each named where `rows` are of several.
pub(super) fn of_each(rows: &[&Value], words: impl Fn(&Value) -> Vec<String>) -> Vec<String> {
    let mut said = Vec::<(String, Vec<String>)>::new();
    for row in rows {
        let client = match goes_along(row) {
            true => row["archiver"].as_str(),
            false => row["clientName"].as_str(),
        };
        let client = client.unwrap_or_default().to_owned();
        let words = words(row);
        if !said
            .iter()
            .any(|one| *one == (client.clone(), words.clone()))
        {
            said.push((client, words));
        }
    }
    let several = said.len() > 1;
    let line = |(client, words): (String, Vec<String>)| match several {
        // One that names its client needs no name before it.
        true if words[0].contains(&client) => words.join(" "),
        true => named(&client, &words.join(" ")),
        false => words.join("\n"),
    };
    said.into_iter().map(line).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Whatever code an agent gives, also one nobody here knows yet, there
    /// is a line, and no two codes say the same.
    #[test]
    fn every_way_in_and_every_reason_has_a_line() {
        let way = |along: &str, waits: Value, way: Value| {
            lines(&json!({"along":along,"waitsFor":waits,"wayIn":way,"archiver":"Kimi Code"}))
        };
        let said = [
            way("yes", Value::Null, json!("claudeSession")),
            way("yes", Value::Null, json!("codexServer")),
            way("yes", Value::Null, json!("languageServer")),
            way("yes", Value::Null, json!("kimiWeb")),
            way("yes", Value::Null, json!("somethingNew")),
            way("whenRunning", Value::Null, json!("kimiServer")),
            way("whenRunning", json!("session"), json!("claudeSession")),
            way("whenFree", json!("codexApp"), json!("codexServer")),
            way("whenFree", json!("codexCli"), json!("codexServer")),
            way("whenFree", Value::Null, json!("somethingNew")),
        ];
        for (at, one) in said.iter().enumerate() {
            assert!(!one.is_empty() && one.iter().all(|line| !line.is_empty()));
            assert!(!said[..at].contains(one), "{one:?}");
        }
        assert_eq!(
            said[7],
            [
                "The Codex app has it open, archived once it lets go",
                "No longer listed in the Codex app or command line"
            ]
        );
        assert_eq!(said[5], ["Kimi Code isn't open, archived once it is"]);
        // Antigravity says only what happens while it runs.
        assert_eq!(
            said[2],
            ["Archived through Antigravity's local service. Google doesn't support other apps using it"]
        );
        let why = |code: Value| lines(&json!({"along":"no","cannot":code,"clientName":"Droid"}));
        let codes = [
            "noArchive",
            "appOnly",
            "needsKey",
            "notYet",
            "needsUpdate",
            "notInstalled",
            "folderGone",
            "turnedOff",
            "somethingNew",
        ];
        let said = codes.map(|code| why(json!(code)));
        for (at, one) in said.iter().enumerate() {
            assert!(one.len() == 1 && !said[..at].contains(one), "{one:?}");
        }
        assert_eq!(why(Value::Null), said[8], "a demo, or an older answer");
    }

    #[test]
    fn several_clients_are_named_and_each_says_it_once() {
        let codex = json!({"along":"yes","wayIn":"codexServer","archiver":"Codex"});
        let cursor = json!({"along":"no","cannot":"appOnly","clientName":"Cursor"});
        assert_eq!(
            of_each(&[&codex, &codex], lines),
            ["No longer listed in the Codex app or command line"]
        );
        assert_eq!(
            of_each(&[&codex, &cursor, &codex], lines),
            [
                "No longer listed in the Codex app or command line",
                "Cursor: Only its own app can archive it"
            ]
        );
        let claude = json!({"clientName":"Claude Code","reopens":"claude --resume"});
        assert_eq!(stays(&claude), "Still opens with claude --resume");
        let of = |client: &str| json!({ "clientName": client });
        assert_eq!(
            stay_each(&[of("Codex"), of("Codex")]),
            ["Codex's own list stays as it is"]
        );
        assert_eq!(
            stay_each(&[of("Codex"), claude.clone(), of("Cursor")]),
            [
                "Their own lists stay as they are",
                "Claude Code: Still opens with claude --resume"
            ]
        );
        assert_eq!(
            stay_each(&[claude, of("Codex")]),
            [
                "Codex's own list stays as it is",
                "Claude Code: Still opens with claude --resume"
            ]
        );
    }
}
