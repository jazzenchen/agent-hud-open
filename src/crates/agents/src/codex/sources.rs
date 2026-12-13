//! What started a Codex thread, which decides whether Codex lists it.
//!
//! A rollout's first line names it (`payload.source`). Codex's app and
//! `codex resume` list what a person talks to, the threads of its terminal,
//! its editors and its desktop app, unless asked for others
//! (`INTERACTIVE_SESSION_SOURCES` in Codex's own source, read 2026-12-13).
//! The rest are there all the same, and can be archived:
//! - `exec`, a run of `codex exec`;
//! - `mcp`, a thread of `codex mcp-server`;
//! - `unknown`, one whose program did not say what it is.
//!
//! None names the session that started it: on one Mac (2026-12-13) 132
//! `exec` and 31 `unknown` rollouts stood, and no field in any was another
//! thread's id.
use crate::sessions::{Named, Start, There};
use serde_json::Value;
use std::io::{BufRead, Read};

/// The longest first line read: it holds the thread's instructions, 15 to
/// 30 KB where measured.
const READ: u64 = 1024 * 1024;

/// What the first line of a rollout says: one Codex does not list.
pub fn look(log: &mut dyn BufRead) -> Start {
    let mut line = Vec::new();
    let mut reader = log.take(READ);
    if reader.read_until(b'\n', &mut line).is_err() {
        return Start::Short;
    }
    if line.last() != Some(&b'\n') {
        return match reader.limit() {
            0 => Start::Nothing,
            _ => Start::Short,
        };
    }
    let meta = serde_json::from_slice::<Value>(&line).unwrap_or_default();
    match meta["payload"]["source"].as_str() {
        Some("exec" | "mcp" | "unknown") => Start::Says(Named {
            there: There::Unlisted,
            above: None,
            entry: None,
        }),
        _ => Start::Nothing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_rollout_says_at_once_whether_codex_lists_it() {
        let look = |source: Value| {
            let meta = json!({"type":"session_meta","payload":{"id":"a","source":source}});
            look(&mut format!("{meta}\n").as_bytes())
        };
        for source in ["exec", "mcp", "unknown"] {
            let Start::Says(said) = look(json!(source)) else {
                panic!("{source}");
            };
            assert_eq!((said.there, said.above), (There::Unlisted, None));
        }
        // Its terminal, its editors and app, a rollout from before it was
        // said, and another program's name for itself.
        for source in [
            json!("cli"),
            json!("vscode"),
            Value::Null,
            json!({"custom":"chatgpt"}),
        ] {
            assert_eq!(look(source), Start::Nothing);
        }
        assert_eq!(super::look(&mut &b"{\"type\":"[..]), Start::Short);
        assert_eq!(super::look(&mut &b""[..]), Start::Short);
        assert_eq!(super::look(&mut &b"no rollout\n"[..]), Start::Nothing);
    }
}
