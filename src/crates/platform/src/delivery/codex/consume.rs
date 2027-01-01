//! Withdraws one of Agent HUD's own auto-replies from Codex's queue, but only
//! after the caller has claimed it and only while its queued input is still
//! unchanged. Anything uncertain is left in place.
use super::*;
use serde_json::{json, Value};
use std::collections::HashSet;

const HUD_PREFIX: &str = "agent-hud:m-";
const PAGE_LIMIT: u64 = 100;
const MAX_PAGES: usize = 8;
const MAX_ENTRIES: usize = 500;

fn valid_target(thread: &str, message_id: &str) -> bool {
    valid_uuid(thread)
        && message_id
            .strip_prefix(HUD_PREFIX)
            .is_some_and(|id| id.len() == 12 && id.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn text_input_matches(input: &Value, expected_text: &str) -> bool {
    let Some(items) = input.as_array() else {
        return false;
    };
    if items.len() != 1 {
        return false;
    }
    let Some(item) = items[0].as_object() else {
        return false;
    };
    if item.get("type").and_then(Value::as_str) != Some("text")
        || item.get("text").and_then(Value::as_str) != Some(expected_text)
    {
        return false;
    }
    if item
        .keys()
        .any(|key| !matches!(key.as_str(), "type" | "text" | "text_elements"))
    {
        return false;
    }
    match item.get("text_elements") {
        None => true,
        Some(Value::Array(elements)) => elements.is_empty(),
        Some(_) => false,
    }
}

fn deletion_confirmed(answer: &Value) -> bool {
    matches!(answer.get("deleted"), Some(Value::Bool(true)))
}

fn list_params(thread: &str, cursor: Option<&str>) -> Value {
    match cursor {
        Some(cursor) => json!({"threadId": thread, "limit": PAGE_LIMIT, "cursor": cursor}),
        None => json!({"threadId": thread, "limit": PAGE_LIMIT}),
    }
}

#[derive(Default)]
struct Matches {
    entries: usize,
    seen: HashSet<String>,
    submission: Option<String>,
}

fn inspect_page(
    answer: &Value,
    message_id: &str,
    expected_text: &str,
    matches: &mut Matches,
) -> std::result::Result<Option<String>, ()> {
    let page = answer.as_object().ok_or(())?;
    let data = page.get("data").and_then(Value::as_array).ok_or(())?;
    matches.entries = matches.entries.checked_add(data.len()).ok_or(())?;
    if matches.entries > MAX_ENTRIES {
        return Err(());
    }
    for value in data {
        let item = value.as_object().ok_or(())?;
        let submission = item
            .get("id")
            .and_then(Value::as_str)
            .filter(|s| valid_uuid(s))
            .ok_or(())?;
        if !matches.seen.insert(submission.to_owned()) {
            return Err(());
        }
        let Some(client) = item.get("clientUserMessageId").and_then(Value::as_str) else {
            continue;
        };
        if client != message_id {
            continue;
        }
        if matches.submission.is_some()
            || item.keys().any(|k| {
                !matches!(
                    k.as_str(),
                    "id" | "input" | "clientUserMessageId" | "responsesapiClientMetadata"
                )
            })
            || item
                .get("responsesapiClientMetadata")
                .is_some_and(|v| !v.is_null())
        {
            return Err(());
        }
        let input = item.get("input").ok_or(())?;
        if !text_input_matches(input, expected_text) {
            return Err(());
        }
        matches.submission = Some(submission.to_owned());
    }
    match page.get("nextCursor") {
        Some(Value::Null) => Ok(None),
        Some(Value::String(cursor)) if !cursor.is_empty() => Ok(Some(cursor.clone())),
        _ => Err(()),
    }
}

fn walk<F>(mut fetch: F, message_id: &str, expected_text: &str) -> Option<String>
where
    F: FnMut(Option<&str>) -> std::result::Result<Value, ()>,
{
    let mut matches = Matches::default();
    let mut cursors = HashSet::new();
    let mut cursor: Option<String> = None;
    for _ in 0..MAX_PAGES {
        let page = fetch(cursor.as_deref()).ok()?;
        let next = inspect_page(&page, message_id, expected_text, &mut matches).ok()?;
        match next {
            None => return matches.submission,
            Some(next) => {
                if !cursors.insert(next.clone()) {
                    return None;
                }
                cursor = Some(next);
            }
        }
    }
    None
}

fn locate_queue(
    server: &mut process::StdioServer,
    thread: &str,
    message_id: &str,
    expected_text: &str,
) -> Option<String> {
    walk(
        |cursor| {
            server
                .request("thread/queue/list", list_params(thread, cursor))
                .map_err(|_| ())
        },
        message_id,
        expected_text,
    )
}

/// Withdraws Agent HUD's own queued reply `message_id` from `thread` only
/// when the queue still holds exactly one matching entry, with a non-empty
/// submission id and exactly one untouched text input equal to
/// `expected_text`, with no attachments. Returns true only after the
/// app-server confirms deletion. Every failure, malformed or ambiguous page,
/// or exhausted limit leaves the queue untouched; the delete mutation is
/// attempted at most once.
pub(super) fn consume(
    route: &QueueRoute,
    data: &std::path::Path,
    thread: &str,
    message_id: &str,
    expected_text: &str,
    timeout: std::time::Duration,
) -> bool {
    if !valid_target(thread, message_id) || expected_text.is_empty() {
        return false;
    }
    for program in route.programs() {
        let mut server =
            match process::StdioServer::open(&program, data, &route.environment, timeout) {
                Ok(server) => server,
                Err(Failure::TimedOut) => return false,
                Err(_) => continue,
            };
        let located = locate_queue(&mut server, thread, message_id, expected_text);
        let deleted = match located {
            Some(submission) => server
                .mutation(
                    "thread/queue/delete",
                    json!({"threadId": thread, "queuedSubmissionId": submission}),
                )
                .ok()
                .is_some_and(|answer| deletion_confirmed(&answer)),
            None => false,
        };
        server.finish();
        return deleted;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    const THREAD: &str = "11111111-1111-4111-8111-111111111111";
    const MESSAGE: &str = "agent-hud:m-abcdef123456";
    const ONE: &str = "22222222-2222-4222-8222-222222222222";
    const TWO: &str = "33333333-3333-4333-8333-333333333333";
    const TEXT: &str = "Agent HUD reply text";

    fn item(id: &str, client: Option<&str>, text: &str) -> Value {
        let mut value = json!({
            "id": id,
            "input": [{"type": "text", "text": text, "text_elements": []}],
        });
        if let Some(client) = client {
            value["clientUserMessageId"] = json!(client);
        }
        value
    }

    fn page(items: Vec<Value>, next: Option<&str>) -> Value {
        json!({"data": items, "nextCursor":next})
    }

    fn walk_pages(pages: Vec<Value>) -> Option<String> {
        let pages = RefCell::new(pages.into_iter());
        walk(|_| pages.borrow_mut().next().ok_or(()), MESSAGE, TEXT)
    }

    #[test]
    fn only_uuid_threads_and_prefixed_hud_ids_are_targets() {
        assert!(valid_target(THREAD, MESSAGE));
        assert!(!valid_target("thread-1", MESSAGE));
        assert!(!valid_target(THREAD, "m-1"));
        assert!(!valid_target(THREAD, "agent-hud:"));
        assert!(!valid_target(THREAD, "agent-hud:m-1"));
        assert!(!valid_target(THREAD, "agent-hud:abcdef123456"));
        assert!(!valid_target(THREAD, "agent-hud:../m-1"));
        assert!(!valid_target(THREAD, "agent-hud:m-abcdef12345"));
        assert!(!valid_target(THREAD, "agent-hud:m-abcdef1234567"));
        assert!(!valid_target(THREAD, "agent-hud:m-abcdefghijkl"));
    }

    #[test]
    fn one_untouched_text_input_with_exact_text_is_required() {
        let exact = json!([{"type":"text","text":TEXT,"text_elements":[]}]);
        assert!(text_input_matches(&exact, TEXT));
        assert!(text_input_matches(
            &json!([{"type":"text","text":TEXT}]),
            TEXT
        ));
        assert!(!text_input_matches(&json!([]), TEXT));
        assert!(!text_input_matches(
            &json!([{"type":"text","text":"other"}]),
            TEXT
        ));
        assert!(!text_input_matches(
            &json!([{"type":"image","text":TEXT}]),
            TEXT
        ));
        assert!(!text_input_matches(
            &json!([{"type":"text","text":TEXT},{"type":"image","path":"x"}]),
            TEXT
        ));
        assert!(!text_input_matches(
            &json!([{"type":"text","text":TEXT,"text_elements":[{"type":"bold"}]}]),
            TEXT
        ));
        assert!(!text_input_matches(
            &json!([{"type":"text","text":TEXT,"attachments":["x"]}]),
            TEXT
        ));
        assert!(!text_input_matches(
            &json!([{"type":"text","text":TEXT,"edited":true}]),
            TEXT
        ));
        assert!(!text_input_matches(
            &json!([{"type":"text","text":TEXT,"text_elements":null}]),
            TEXT
        ));
    }

    #[test]
    fn only_a_real_deleted_true_confirms_deletion() {
        assert!(deletion_confirmed(&json!({"deleted":true})));
        assert!(!deletion_confirmed(&json!({"deleted":false})));
        assert!(!deletion_confirmed(&json!({"deleted":1})));
        assert!(!deletion_confirmed(&json!({})));
    }

    #[test]
    fn list_params_omit_cursor_until_a_page_names_one() {
        assert_eq!(
            list_params(THREAD, None),
            json!({"threadId": THREAD, "limit": PAGE_LIMIT})
        );
        assert_eq!(
            list_params(THREAD, Some("next")),
            json!({"threadId": THREAD, "limit": PAGE_LIMIT, "cursor": "next"})
        );
    }

    #[test]
    fn finds_one_exact_hud_entry_across_pages_and_ignores_others() {
        assert_eq!(
            walk_pages(vec![
                page(
                    vec![
                        item(
                            "44444444-4444-4444-8444-444444444444",
                            Some("agent-hud:other"),
                            TEXT
                        ),
                        item("55555555-5555-4555-8555-555555555555", None, "user input"),
                        item(ONE, Some(MESSAGE), TEXT),
                    ],
                    Some("p-2"),
                ),
                page(vec![item(TWO, Some("someone-else"), TEXT)], None),
            ]),
            Some(ONE.into())
        );
        assert_eq!(
            walk_pages(vec![
                page(
                    vec![item(
                        "44444444-4444-4444-8444-444444444444",
                        Some("agent-hud:other"),
                        TEXT,
                    )],
                    Some("p-2"),
                ),
                page(vec![item(TWO, Some(MESSAGE), TEXT)], None),
            ]),
            Some(TWO.into())
        );
    }

    #[test]
    fn metadata_null_is_allowed_but_unknown_attributes_and_non_uuid_ids_are_preserved() {
        let mut entry = item(ONE, Some(MESSAGE), TEXT);
        entry["responsesapiClientMetadata"] = Value::Null;
        assert_eq!(
            walk_pages(vec![page(vec![entry.clone()], None)]),
            Some(ONE.into())
        );
        for (key, value) in [
            ("responsesapiClientMetadata", json!({"changed":true})),
            ("attachments", json!(["image"])),
            ("edited", json!(true)),
            ("unknownField", json!(1)),
        ] {
            let mut entry = entry.clone();
            entry[key] = value;
            assert_eq!(walk_pages(vec![page(vec![entry], None)]), None);
        }
        assert_eq!(
            walk_pages(vec![json!({"data":[item(ONE, Some(MESSAGE), TEXT)]})]),
            None
        );
        let mut non_uuid = item(ONE, Some(MESSAGE), TEXT);
        non_uuid["id"] = json!("not-a-uuid");
        assert_eq!(walk_pages(vec![page(vec![non_uuid], None)]), None);
        assert_eq!(
            walk_pages(vec![page(
                vec![item(ONE, Some(MESSAGE), TEXT), item(ONE, None, TEXT)],
                None,
            )]),
            None
        );
        assert_eq!(
            walk_pages(vec![
                page(vec![item(ONE, Some("agent-hud:other"), TEXT)], Some("p-2")),
                page(vec![item(ONE, None, TEXT)], None),
            ]),
            None
        );
    }

    #[test]
    fn missing_duplicate_empty_or_changed_entries_are_preserved() {
        assert_eq!(walk_pages(vec![page(vec![], None)]), None);
        assert_eq!(
            walk_pages(vec![page(
                vec![item(ONE, Some("agent-hud:other"), TEXT)],
                None,
            )]),
            None
        );
        assert_eq!(
            walk_pages(vec![page(
                vec![
                    item(ONE, Some(MESSAGE), TEXT),
                    item(TWO, Some(MESSAGE), TEXT),
                ],
                None,
            )]),
            None
        );
        assert_eq!(
            walk_pages(vec![
                page(vec![item(ONE, Some(MESSAGE), TEXT)], Some("p-2")),
                page(vec![item(TWO, Some(MESSAGE), TEXT)], None),
            ]),
            None
        );
        assert_eq!(
            walk_pages(vec![page(vec![item("", Some(MESSAGE), TEXT)], None)]),
            None
        );
        assert_eq!(
            walk_pages(vec![page(vec![item(ONE, Some(MESSAGE), "edited")], None,)]),
            None
        );
        let attached = json!({
            "id": TWO,
            "clientUserMessageId": MESSAGE,
            "input": [
                {"type": "text", "text": TEXT},
                {"type": "image", "path": "x"},
            ],
        });
        assert_eq!(walk_pages(vec![page(vec![attached], None)]), None);
        let edited = json!({
            "id": TWO,
            "clientUserMessageId": MESSAGE,
            "input": [{"type": "text", "text": TEXT, "text_elements": [{"type": "bold"}]}],
        });
        assert_eq!(walk_pages(vec![page(vec![edited], None)]), None);
    }

    #[test]
    fn malformed_pages_bad_cursors_and_cursor_loops_are_preserved() {
        for bad in [
            json!(null),
            json!({"data": "no"}),
            json!({"data": []}),
            json!({"data": [], "nextCursor": 1}),
            json!({"data": [], "nextCursor": ""}),
        ] {
            assert_eq!(walk_pages(vec![bad]), None);
        }
        assert_eq!(
            walk_pages(vec![
                page(vec![], Some("p-2")),
                page(vec![item(ONE, Some(MESSAGE), TEXT)], Some("p-2")),
            ]),
            None
        );
        assert_eq!(
            walk_pages(vec![
                page(vec![item(ONE, Some(MESSAGE), TEXT)], Some("p-2")),
                json!({"data": "no"}),
            ]),
            None
        );
    }

    #[test]
    fn page_and_entry_limits_preserve_a_match_not_yet_proven_unique() {
        let mut pages = vec![page(vec![item(ONE, Some(MESSAGE), TEXT)], Some("c1"))];
        for i in 1..=MAX_PAGES {
            let next = (i < MAX_PAGES).then(|| format!("c{}", i + 1));
            pages.push(page(vec![], next.as_deref()));
        }
        assert_eq!(walk_pages(pages), None);

        let mut matches = Matches::default();
        let data = vec![json!({"id": ONE}); MAX_ENTRIES + 1];
        assert!(inspect_page(&json!({"data": data}), MESSAGE, TEXT, &mut matches,).is_err());
        assert_eq!(matches.entries, MAX_ENTRIES + 1);
        assert!(matches.submission.is_none());
    }
}
