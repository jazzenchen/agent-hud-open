//! When the person last looked at a conversation in Antigravity's app: the
//! `last_user_view_time` of its annotation, the small text-format file
//! Antigravity keeps beside its conversations (`annotations/<id>.pbtxt`,
//! one line such as `title:"…" last_user_view_time:{seconds:N nanos:N}`).
//! Only the app writes that time: the command line's annotations, and those
//! of the sessions Agent HUD starts through it, hold a title alone.
use std::path::{Path, PathBuf};

/// The annotation of the conversation whose database is `log`
/// (`<folder>/conversations/<id>.db`): `<folder>/annotations/<id>.pbtxt`.
pub fn annotation(log: &Path) -> Option<PathBuf> {
    let id = log.file_stem()?.to_str()?;
    let folder = log.parent()?.parent()?;
    Some(folder.join("annotations").join(format!("{id}.pbtxt")))
}

/// When an annotation's text says the person last looked, in milliseconds;
/// None where it does not say.
pub fn viewed_at(text: &str) -> Option<i64> {
    let text = unquoted(text);
    let body = message(&text, "last_user_view_time")?;
    let seconds = number(body, "seconds").unwrap_or(0);
    let nanos = number(body, "nanos").unwrap_or(0);
    seconds.checked_mul(1000)?.checked_add(nanos / 1_000_000)
}

/// `text` without its strings, so that a title naming a field is no field.
fn unquoted(text: &str) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut quote = None;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (None, _) => kept.push(c),
            (Some(_), '\\') => {
                chars.next();
            }
            (Some(open), _) if c == open => {
                quote = None;
                kept.push(' ');
            }
            (Some(_), _) => {}
        }
    }
    kept
}

/// Where `name` stands as a field of its own in `text`: what precedes it is
/// no part of a longer name.
fn fields<'a>(text: &'a str, name: &'a str) -> impl Iterator<Item = &'a str> + 'a {
    text.match_indices(name).filter_map(move |(at, _)| {
        let before = text[..at].chars().next_back();
        let joined = before.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
        (!joined).then(|| &text[at + name.len()..])
    })
}

/// The inside of the message field `name`, written `name:{…}`, `name {…}` or
/// with `<…>`, spaced any way.
fn message<'a>(text: &'a str, name: &'a str) -> Option<&'a str> {
    fields(text, name).find_map(|rest| {
        let rest = rest.trim_start();
        let rest = rest.strip_prefix(':').unwrap_or(rest).trim_start();
        let close = match rest.chars().next()? {
            '{' => '}',
            '<' => '>',
            _ => return None,
        };
        let inside = &rest[1..];
        Some(&inside[..inside.find(close)?])
    })
}

/// The whole number field `name` holds: `name:N`, spaced any way.
fn number(text: &str, name: &str) -> Option<i64> {
    fields(text, name).find_map(|rest| {
        let rest = rest.trim_start().strip_prefix(':')?.trim_start();
        let end = rest
            .char_indices()
            .find(|&(at, c)| !(c.is_ascii_digit() || (at == 0 && c == '-')))
            .map_or(rest.len(), |(at, _)| at);
        rest[..end].parse().ok()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_view_time_reads_however_it_is_spaced() {
        let at = Some(1_797_389_614_988);
        for text in [
            r#"title:"a" last_user_view_time:{seconds:1797389614 nanos:988000000}"#,
            r#"title:"a" last_user_view_time:{seconds:1797389614  nanos:988000000}"#,
            "last_user_view_time {\n  seconds: 1797389614\n  nanos: 988000000\n}\n",
            "title: 'a' last_user_view_time: < seconds: 1797389614, nanos: 988000000 >",
        ] {
            assert_eq!(viewed_at(text), at, "{text}");
        }
        // A field left at its default is not written.
        assert_eq!(
            viewed_at("last_user_view_time:{seconds:1797389614}"),
            Some(1_797_389_614_000)
        );
    }

    #[test]
    fn an_annotation_without_a_view_time_says_nothing() {
        assert_eq!(viewed_at(r#"title:"Fix the build""#), None);
        assert_eq!(viewed_at(""), None);
        // A title that names the field is no field.
        assert_eq!(
            viewed_at(r#"title:"last_user_view_time:{seconds:5}""#),
            None
        );
        assert_eq!(
            viewed_at(r#"title:"a \" last_user_view_time:{seconds:5}""#),
            None
        );
        assert_eq!(viewed_at("my_last_user_view_time:{seconds:5}"), None);
    }

    #[test]
    fn the_annotation_lies_beside_the_conversations() {
        let folder = std::env::temp_dir().join("antigravity");
        let log = folder.join("conversations").join("c1.db");
        assert_eq!(
            annotation(&log),
            Some(folder.join("annotations").join("c1.pbtxt"))
        );
    }
}
