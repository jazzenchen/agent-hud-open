//! The two ends of a directory session. No transcript content is added to the
//! directory, the usage ledger or the caches of an open conversation.
use crate::{compressed, conversation, session_breakdown::Family, AgentHudCore, LogHead};
use serde_json::{json, Value};
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    path::Path,
};

/// The indexed versions of all the session's own segments, in order. A
/// timestamp rounded for display can cover several different messages.
pub(super) fn stamp(parts: &[&LogHead]) -> String {
    let mut hash = DefaultHasher::new();
    for log in parts {
        log.path.hash(&mut hash);
        log.origin_path.hash(&mut hash);
        log.parser_version.hash(&mut hash);
        log.reader_version.hash(&mut hash);
        log.length.hash(&mut hash);
        log.offset.hash(&mut hash);
        log.modified.hash(&mut hash);
        log.gone.hash(&mut hash);
    }
    format!("{:016x}", hash.finish())
}

impl AgentHudCore {
    /// Resolve only the exact enabled provider and visible root the caller
    /// saw in the directory. Hook-only rows have no transcript to read.
    pub(crate) fn session_excerpt(&mut self, params: &Value) -> Result<Value, String> {
        // On a restart the host may already have a durable page claim.
        // An incomplete projection must not turn the whole page into misses.
        if !self.membership_ready() {
            return Err("Session directory is indexing".into());
        }
        let id = params["id"].as_str().ok_or("Session ID is required")?;
        let source = params["source"]
            .as_str()
            .ok_or("Session source is required")?;
        self.ensure_usage_projection();
        let projection = self.usage_projection.as_ref().expect("just prepared");
        let by_id = projection.directory.by_id.get_or_init(|| {
            let mut index = std::collections::HashMap::<String, Vec<usize>>::new();
            for (i, path) in projection.selected.iter().enumerate() {
                if let Some(log) = self.logs.get(path) {
                    index.entry(log.id.clone()).or_default().push(i);
                }
            }
            index
        });
        let logs = by_id
            .get(id)
            .into_iter()
            .flatten()
            .filter_map(|i| self.logs.get(&projection.selected[*i]))
            .filter(|head| head.id == id && head.source == source)
            .collect::<Vec<_>>();
        let Some(head) = logs
            .iter()
            .copied()
            .find(|head| !head.gone && self.directory_root(head, projection).is_some())
        else {
            return Ok(Value::Null);
        };
        let family = Family::new(&logs);
        let parts = family.own(head);
        if params["stamp"]
            .as_str()
            .is_some_and(|expected| expected != stamp(&parts))
        {
            return Ok(Value::Null);
        }
        let paths = parts
            .iter()
            .filter(|log| !log.gone)
            .map(|log| {
                self.reads.listing.conversation_path(
                    log.origin_path.as_deref().unwrap_or(&log.path),
                    source,
                    log.cwd.as_deref(),
                )
            })
            .collect::<Vec<_>>();
        let paths = paths.iter().map(|path| path.as_ref()).collect::<Vec<_>>();
        let missing_start = parts[0].gone;
        Ok(excerpt(&paths, source, id, missing_start).unwrap_or(Value::Null))
    }
}

/// Keep the start of a long request and its final instructions or verdict.
fn brief(text: &str, limit: usize, truncated: &mut bool) -> String {
    if text.chars().nth(limit).is_none() {
        return text.into();
    }
    *truncated = true;
    let middle = " … ";
    let before = limit / 2;
    let after = limit - before - middle.chars().count();
    let start = text.char_indices().nth(before).unwrap().0;
    let end = text.char_indices().rev().nth(after - 1).unwrap().0;
    format!("{}{middle}{}", &text[..start], &text[end..])
}

fn words(page: &Value) -> impl DoubleEndedIterator<Item = (&str, &str)> {
    page["messages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|row| Some((row["role"].as_str()?, row["text"].as_str()?.trim())))
}

fn excerpt(paths: &[&Path], source: &str, id: &str, missing_start: bool) -> Option<Value> {
    let mut archives = compressed::Archives::default();
    let mut contexts = conversation::Contexts::words_only();
    let mut page = |tail| {
        conversation::segmented_page(
            paths,
            source,
            id,
            0,
            200,
            tail,
            &mut archives,
            &mut contexts,
        )
        .ok()
        .filter(|page| page["messagesPending"] != true)
    };
    let head = page(false)?;
    let first = words(&head)
        .find(|(role, _)| *role == "user")
        .filter(|_| !missing_start)
        .map_or("", |(_, text)| text);
    // The usual short conversation needs one read. Never infer the last
    // prompt from the first page when the intervening history is unknown.
    let tail;
    let end = if head["messagesComplete"] == true {
        &head
    } else {
        tail = page(true)?;
        &tail
    };
    let (role, last) = words(end).next_back()?;
    let last_user = words(end)
        .rfind(|(role, _)| *role == "user")
        .map_or("", |(_, text)| text);
    let mut truncated = first.is_empty()
        || last_user.is_empty()
        || contexts.incomplete
        || end["messagesComplete"] != true
        || (source == "antigravity"
            && [first, last_user, last]
                .iter()
                .any(|s| s.contains("<truncated ") && s.contains(" bytes>")));
    let first = brief(first, 512, &mut truncated);
    let last_user = brief(last_user, 512, &mut truncated);
    let last = brief(last, 768, &mut truncated);
    Some(json!({"first":first,"lastUser":last_user,"last":last,"role":role,"truncated":truncated}))
}
