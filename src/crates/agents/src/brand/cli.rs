//! Resolve the target of a recorded command using the same CLI engines as
//! Settings. Never execute a command or look for binaries on the reader's PATH.
use super::{Brand, Engine, Kind, ALL};
use crate::process::native_program;
use std::path::Path;

fn engines() -> impl Iterator<Item = (&'static Brand, &'static Engine)> {
    ALL.iter().flat_map(|&brand| {
        brand
            .engines
            .iter()
            .filter(|engine| engine.kind == Kind::Cli)
            .map(move |engine| (brand, engine))
    })
}

pub fn by_id(id: &str) -> Option<(&'static Brand, &'static Engine)> {
    engines().find(|(_, engine)| engine.id == id)
}

fn program(word: &str) -> Option<&'static Engine> {
    let path = Path::new(word);
    let mut found = engines().map(|(_, engine)| engine).filter(|engine| {
        engine
            .found
            .commands
            .iter()
            .any(|name| native_program(path, name))
    });
    let engine = found.next()?;
    // A name claimed by two clients cannot identify the recipient.
    found.next().is_none().then_some(engine)
}

/// A provider can identify a task even when its prompt comes from stdin.
pub struct Task<'a> {
    prompt: Option<&'a str>,
}

impl<'a> Task<'a> {
    pub(crate) fn new(arg: Option<&'a String>) -> Self {
        Self {
            prompt: arg.filter(|s| !s.starts_with('-')).map(String::as_str),
        }
    }
}

/// Only the provider-identified task text. Do not expose the shell, environment or other flags.
#[derive(Debug, PartialEq, Eq)]
pub struct Invocation {
    pub client: &'static str,
    pub prompt: Option<String>,
    pub redirected: bool,
}

fn task(engine: &'static Engine, argv: &[String]) -> Option<Invocation> {
    if argv
        .iter()
        .skip(1)
        .take_while(|s| *s != "--")
        .any(|s| matches!(s.as_str(), "-h" | "--help" | "--version"))
    {
        return None;
    }
    let task = (engine.found.cli_task?)(argv)?;
    Some(Invocation {
        client: engine.id,
        prompt: task.prompt.map(str::to_owned),
        redirected: false,
    })
}

pub fn from_command(command: &serde_json::Value) -> Option<Invocation> {
    match command {
        serde_json::Value::String(script) => from_shell(script),
        serde_json::Value::Array(argv) => from_argv(argv),
        _ => None,
    }
}

/// Native executions supply argv. Preserve its argument boundaries, even
/// when the prompt contains a command, shell syntax or a quoted path.
pub fn from_argv(argv: &[serde_json::Value]) -> Option<Invocation> {
    let executable = argv.first()?.as_str()?;
    if ["zsh", "bash", "sh", "fish"]
        .iter()
        .any(|name| native_program(Path::new(executable), name))
        && argv
            .get(1)?
            .as_str()
            .is_some_and(|flag| flag.starts_with('-') && flag.ends_with('c'))
    {
        return from_shell(argv.get(2)?.as_str()?);
    }
    let engine = program(executable)?;
    let args = argv
        .iter()
        .map(|v| v.as_str().map(str::to_owned))
        .collect::<Option<Vec<_>>>()?;
    task(engine, &args)
}

/// Only the leading invocation is evidence. Do not search the contents
/// of scripts, command substitutions or subsequent conditional commands.
pub fn from_shell(script: &str) -> Option<Invocation> {
    let script = script.trim_start();
    let script = script
        .strip_prefix("set -C;")
        .unwrap_or(script)
        .trim_start();
    let engine = program(&shlex::Shlex::new(script).next()?)?;
    // shlex handles shell quoting but does not separate control operators.
    let mut quote = None;
    let mut escaped = false;
    let mut end = script.len();
    for (i, c) in script.char_indices() {
        if escaped {
            escaped = false;
        } else if c == '\\' && quote != Some('\'') {
            escaped = true;
        } else if quote == Some(c) {
            quote = None;
        } else if quote.is_none() {
            match c {
                '\'' | '"' => quote = Some(c),
                ';' | '|' | '&' | '\n' | '<' | '>' => {
                    end = i;
                    break;
                }
                _ => {}
            }
        }
    }
    let mut run = task(engine, &shlex::split(&script[..end])?)?;
    let tail = &script[end..];
    run.redirected = (tail.starts_with('>') && !script[..end].ends_with(" 2"))
        || tail.starts_with("&>")
        || (tail.starts_with('|') && !tail.starts_with("||"));
    Some(run)
}

/// Find a provider's task flags before a subcommand or end of options.
/// The provider also owns the grammar of options that take a value.
pub(crate) fn flag<'a>(
    argv: &'a [String],
    flags: &[&str],
    takes_value: fn(&str) -> bool,
) -> Option<Task<'a>> {
    let mut args = argv.iter().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--" || !arg.starts_with('-') {
            break;
        }
        let (name, inline) = arg
            .split_once('=')
            .map_or((arg.as_str(), false), |(key, _)| (key, true));
        if flags.contains(&name) {
            return Some(match arg.split_once('=') {
                Some((_, value)) => Task {
                    prompt: Some(value),
                },
                None => Task::new(args.next()),
            });
        }
        if !inline && takes_value(name) {
            args.next();
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn names_and_labels_come_from_cli_engines() {
        for (brand, engine) in engines().filter(|(_, e)| e.found.cli_task.is_some()) {
            assert!(!engine.found.commands.is_empty(), "{}", brand.id);
            for name in engine.found.commands {
                assert_eq!(program(name).map(|e| e.id), Some(engine.id), "{name}");
            }
            let (owner, client) = by_id(engine.id).unwrap();
            assert_eq!((owner.id, client.name), (brand.id, engine.name));
        }
    }

    #[test]
    fn each_target_owns_its_task_grammar() {
        for (cmd, client) in [
            (
                "set -C; agy --sandbox --mode plan --print 'look; here' > answer",
                "antigravity-cli",
            ),
            ("'/path with space/agy' -p 'task'", "antigravity-cli"),
            ("claude --model sonnet -p 'do it'", "claude"),
            ("codex -p daily exec 'task'", "codex"),
            ("codex review --uncommitted", "codex"),
            ("opencode run 'task'", "opencode"),
            ("kimi -p x", "kimi"),
            ("qwen --prompt=x", "qwen"),
            ("pi --print x", "pi"),
            ("grok --single x", "grok-cli"),
            ("qodercli -p x", "qoder"),
            ("qoder --print x", "qoder"),
            ("qoder-cn --prompt=x", "qoder-cn"),
            ("devin --print task", "devin"),
            ("copilot --model m --prompt x", "copilot"),
            ("droid exec x", "droid"),
        ] {
            assert_eq!(from_shell(cmd).map(|run| run.client), Some(client), "{cmd}");
        }
    }

    #[test]
    fn no_tasks_in_help_profiles_script_text_or_other_commands() {
        for cmd in [
            "agy models --print",
            "agy --version",
            "agy --help -p x",
            "agy -p --help",
            "agy --mode plan; echo -p",
            "agy -- -p",
            "agy --model '-p'",
            "agy",
            "echo 'agy -p task'",
            "show() { agy -p task; }",
            "claude --model -p",
            "codex -p daily",
            "codex --profile exec",
            "codex exec --help",
            "codex app-server",
            "opencode models",
            "qwen help",
            "devin acp",
            "unknown -p x",
            "antigravity -p x",
        ] {
            assert_eq!(from_shell(cmd), None, "{cmd}");
        }
    }

    #[test]
    fn disclosing_a_task_keeps_only_the_prompt_and_distinguishes_stdout_redirection() {
        let run = from_shell("set -C; agy --mode plan --print 'a > b' > report.txt").unwrap();
        assert_eq!(run.prompt.as_deref(), Some("a > b"));
        assert!(run.redirected);
        let run = from_shell("claude --model daily --print='hello | world' 2> errors").unwrap();
        assert_eq!(run.prompt.as_deref(), Some("hello | world"));
        assert!(!run.redirected);
        assert_eq!(
            from_shell("codex -p daily exec --json").unwrap().prompt,
            None
        );
    }

    #[test]
    fn native_arguments_survive_shell_syntax_in_the_prompt() {
        let target = |v: serde_json::Value| from_argv(v.as_array().unwrap()).map(|run| run.client);
        assert_eq!(
            target(json!([r"C:\Tools\AGY.EXE", "-p", "bad ' quote"])),
            Some("antigravity-cli")
        );
        assert_eq!(
            target(json!(["/bin/zsh", "-lc", "claude -p 'codex exec x'"])),
            Some("claude")
        );
        assert_eq!(target(json!(["codex", "exec work"])), None);
        assert_eq!(target(json!(["echo", "agy -p task"])), None);
    }
}
