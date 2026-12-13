//! A Claude Code run that a session of the desktop app started from its
//! shell. Its transcript names the app as its entry point, since it took
//! that from the shell's environment, and the app never had it: it is a
//! session of the command line's, and the app's list leaves it out for that.
//!
//! The transcript says so at its start, before or on its first prompt:
//! - since 2.1.341 the prompt's line has `entrypointInherited`, and a
//!   `derived-from` line names the session that started the run
//!   (`via: subprocess`);
//! - before that, only a prompt typed in a terminal tells
//!   (`promptSource: typed`): the app hands its own over as `sdk`, and so
//!   does `claude -p`, which of these transcripts then says nothing.
//!
//! Read from 834 transcripts on one Mac (2026-12-13): each of the six with
//! the key was such a run, and no session the app lists had it.
use crate::sessions::{Above, Link, Named, There};
use serde_json::Value;
use std::{
    fs::File,
    io::{BufRead, BufReader, Read},
    path::Path,
};

/// How far into a transcript its first prompt is looked for.
const START: u64 = 1024 * 1024;

/// What the start of the transcript `log` says of its session: a run from a
/// shell, with the session that started it. Err while it holds no whole
/// prompt yet, Ok(None) for one that says nothing of the kind.
pub fn look(log: &Path) -> Result<Option<Named>, ()> {
    let file = File::open(log).map_err(|_| ())?;
    let mut reader = BufReader::new(file.take(START));
    let mut by = None;
    let mut line = Vec::new();
    loop {
        line.clear();
        let read = reader.read_until(b'\n', &mut line).map_err(|_| ())?;
        if line.last() != Some(&b'\n') {
            // The end of what is written, or of what is looked at.
            return if read == 0 || reader.get_ref().limit() > 0 {
                Err(())
            } else {
                Ok(None)
            };
        }
        let Ok(value) = serde_json::from_slice::<Value>(&line) else {
            continue;
        };
        match value["type"].as_str() {
            Some("derived-from") => by = starter(&value).or(by),
            // A command the session began with is a user's line too, and
            // does not say where it came from.
            Some("user") if !value["promptSource"].is_null() => {
                // One begun in a terminal and taken into the app later has
                // its own entry point on its first prompt.
                let app = super::in_app(value["entrypoint"].as_str());
                let inherited = value["entrypointInherited"] == true;
                let run = app && (inherited || value["promptSource"] == "typed");
                return Ok(run.then(|| Named {
                    there: There::Listed,
                    above: by.map(|id| Above {
                        source: super::AGENT.id.to_owned(),
                        id,
                        link: Link::Started,
                    }),
                }));
            }
            _ => {}
        }
    }
}

/// The session whose shell started the run.
fn starter(line: &Value) -> Option<String> {
    let from = line["sessions"].as_array()?.iter();
    let mut by =
        from.filter(|one| one["via"] == "subprocess" && one["type"] == "claude_code_session");
    by.next()?["id"].as_str().map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::{fs, path::PathBuf};

    const BY: &str = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";

    fn transcript(folder: &Path, lines: &[Value]) -> PathBuf {
        let file = folder.join("run.jsonl");
        let lines = lines.iter().map(Value::to_string).collect::<Vec<_>>();
        fs::write(&file, lines.join("\n") + "\n").unwrap();
        file
    }

    fn prompt(more: Value) -> Value {
        let mut line =
            json!({"type":"user","entrypoint":"claude-desktop","message":{"content":"x"}});
        for (key, value) in more.as_object().unwrap() {
            line[key] = value.clone();
        }
        line
    }

    #[test]
    fn a_run_from_the_apps_shell_is_the_command_lines_and_names_its_starter() {
        let temp = tempfile::tempdir().unwrap();
        let look = |lines: &[Value]| look(&transcript(temp.path(), lines));
        let from = |via: &str| json!({"type":"derived-from","sessions":[{"type":"claude_code_session","id":BY,"via":via}]});
        let owner = json!({"type":"session-owner"});
        let inherited = prompt(json!({"entrypointInherited":true,"promptSource":"sdk"}));
        let run = look(&[owner.clone(), from("subprocess"), inherited.clone()]);
        let run = run.unwrap().unwrap();
        assert_eq!(run.there, There::Listed);
        let above = run.above.unwrap();
        assert_eq!((above.id.as_str(), above.link), (BY, Link::Started));
        // One with no session to name, and one typed in a terminal before
        // transcripts said it.
        assert_eq!(look(&[inherited]).unwrap().unwrap().above, None);
        let typed = look(&[prompt(json!({"promptSource":"typed"}))]);
        assert_eq!(typed.unwrap().unwrap().there, There::Listed);
        let command = prompt(json!({"isMeta":true}));
        let after = look(&[command, prompt(json!({"promptSource":"typed"}))]);
        assert_eq!(after.unwrap().unwrap().there, There::Listed);

        // The app's own, however it came to be, say nothing.
        for own in [
            json!({"promptSource":"sdk"}),
            json!({"promptSource":"system"}),
            json!({"promptSource":"typed","entrypoint":"cli"}),
        ] {
            assert_eq!(look(&[from("launch"), prompt(own)]), Ok(None));
        }
        // Nothing said in it yet: looked at again once it has grown.
        assert_eq!(look(&[owner]), Err(()));
        assert_eq!(super::look(&temp.path().join("none.jsonl")), Err(()));
    }
}
