//! How an Antigravity process is told apart: its command-line grammar, its
//! language server's `--app_data_dir` flag and the app bundle that hosts it,
//! for the hooks' origin.
use crate::naming::surfaces::Category;
use crate::process::{Caller, Origin};
use serde_json::json;
use std::path::{Path, PathBuf};

/// Antigravity's command-line program.
pub const PROGRAM: &str = "agy";
/// The bundle of the Antigravity desktop app.
const DESKTOP_BUNDLE: &str = "com.google.antigravity";

/// How much of the program found as `agy` [`is_command_line`] needs: all of
/// Homebrew's wrapper, the start of anything else.
pub const READ: u64 = 4096;

/// Whether the program found as `agy`, which starts with `contents` (its
/// first [`READ`] bytes), is the CLI itself. Antigravity's desktop IDE
/// installs a launcher under the same name, a script or on Windows
/// `agy.cmd`, which opens the IDE instead. The one script taken is the
/// wrapper Homebrew's `antigravity-cli` cask installs, when the program it
/// runs, whose first bytes `read` gives, is native.
pub fn is_command_line(
    program: &Path,
    contents: &[u8],
    read: impl FnOnce(&Path) -> Option<Vec<u8>>,
) -> bool {
    let native = |head: &[u8]| !head.starts_with(b"#!");
    crate::process::native_program(program, PROGRAM)
        && (native(contents)
            || homebrew_wrapper(contents)
                .and_then(|target| read(&target))
                .is_some_and(|head| !head.is_empty() && native(&head)))
}

/// The first of `programs`, each a copy found as `agy` in the order it was
/// found, that [`is_command_line`]: the IDE's launcher can come before the
/// CLI, as on a `PATH` that lists the IDE first. `read` gives a file's first
/// bytes, up to the limit; a program it can't read is taken as native, as
/// before there was a choice (the host found it as a program file).
pub fn first_command_line(
    programs: impl IntoIterator<Item = PathBuf>,
    read: impl Fn(&Path, u64) -> Option<Vec<u8>>,
) -> Option<PathBuf> {
    programs.into_iter().find(|program| {
        let contents = read(program, READ).unwrap_or_default();
        is_command_line(program, &contents, |target| read(target, 2))
    })
}

/// Whether a running process is Antigravity's CLI, from its executable: `agy`
/// itself, or the program Homebrew's `antigravity-cli` cask keeps at
/// `Caskroom/antigravity-cli/<version>/antigravity`, which its `agy` wrapper
/// becomes once it runs ([`homebrew_wrapper`]).
pub fn is_command_line_process(executable: &Path) -> bool {
    if crate::process::native_program(executable, PROGRAM) {
        return true;
    }
    let text = executable.to_string_lossy().replace('\\', "/");
    let mut parts = text.rsplit('/');
    let named = |part: Option<&str>, name: &str| part.is_some_and(|p| p.eq_ignore_ascii_case(name));
    named(parts.next(), "antigravity")
        && parts.next().is_some_and(|version| !version.is_empty())
        && named(parts.next(), "antigravity-cli")
        && named(parts.next(), "caskroom")
}

/// The program a Homebrew cask's `command_wrapper` runs. Homebrew writes it
/// as two lines, `#!/bin/bash` and `KEY="value" exec "/path" "$@"`
/// (`Pathname#write_env_script`); the IDE's launcher never has that shape.
fn homebrew_wrapper(contents: &[u8]) -> Option<PathBuf> {
    let text = std::str::from_utf8(contents).ok()?;
    let mut lines = text.lines();
    if lines.next()? != "#!/bin/bash" {
        return None;
    }
    let line = lines.next()?;
    if lines.any(|rest| !rest.trim().is_empty()) {
        return None;
    }
    let (assignments, rest) = line.split_once("exec \"")?;
    let (target, arguments) = rest.split_once('"')?;
    let target = PathBuf::from(target);
    (assignments.is_empty() || assignments.ends_with(' '))
        .then_some(())
        .filter(|()| arguments.trim_end().ends_with("\"$@\"") && target.is_absolute())
        .map(|()| target)
}

/// Whether a path names an Antigravity CLI or language-server executable.
fn is_antigravity_binary(path: &Path) -> bool {
    crate::process::native_program(path, PROGRAM)
        || crate::process::native_program(path, "antigravity")
        || crate::process::native_program(path, "agentapi")
        || path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|name| name.starts_with("language_server"))
}

/// The `--app_data_dir` value passed to an ancestor `language_server` process.
fn app_data_dir<'a>(caller: &'a Caller) -> Option<&'a str> {
    for ancestor in caller.ancestors {
        let mut iter = ancestor.arguments.iter();
        while let Some(arg) = iter.next() {
            if arg == "--app_data_dir" {
                if let Some(val) = iter.next() {
                    return Some(val.as_str());
                }
            } else if let Some(val) = arg.strip_prefix("--app_data_dir=") {
                if !val.is_empty() {
                    return Some(val);
                }
            }
        }
    }
    None
}

const PRINT_FLAGS: &[&str] = &["-p", "--print", "--prompt"];

pub(super) fn task(argv: &[String]) -> Option<crate::brand::cli::Task<'_>> {
    crate::brand::cli::flag(argv, PRINT_FLAGS, |option| {
        matches!(
            option,
            "--add-dir"
                | "--agent"
                | "--conversation"
                | "-r"
                | "--resume"
                | "--effort"
                | "--hub-port"
                | "--input-format"
                | "--json-schema"
                | "--log-file"
                | "--mode"
                | "--model"
                | "--output-format"
                | "--print-timeout"
                | "--project"
                | "--settings"
        )
    })
}

/// Whether CLI arguments start an interactive terminal session rather than a
/// one-shot prompt, a run that reads its prompts from standard input
/// (`--input-format`, which no other kind takes) or an `agentapi` command.
fn interactive(arguments: &[String]) -> bool {
    for argument in arguments.iter().skip(1) {
        if argument == "--" {
            break;
        }
        let option = argument.split('=').next().unwrap_or("");
        if PRINT_FLAGS.contains(&option)
            || matches!(option, "--input-format" | "--headless" | "agentapi")
        {
            return false;
        }
    }
    true
}

/// Where an Antigravity session runs: the desktop app (`antigravity`), the IDE
/// (`antigravity-ide`), or the terminal CLI (`agy` / `antigravity-cli`).
pub fn origin(caller: &Caller, session: &str) -> Origin {
    let verified = caller.ancestors.iter().any(|process| {
        is_antigravity_binary(&process.executable)
            || process
                .resolved
                .as_deref()
                .is_some_and(|p| is_antigravity_binary(p) || (caller.installed)(p))
            || process.bundle.as_deref() == Some(DESKTOP_BUNDLE)
    });
    if !verified {
        return Origin::unsupported();
    }

    let data_dir = app_data_dir(caller);
    let cli_ancestor = caller.ancestors.iter().find(|process| {
        crate::process::native_program(&process.executable, PROGRAM)
            || crate::process::native_program(&process.executable, "antigravity")
            || process
                .resolved
                .as_deref()
                .is_some_and(|p| (caller.installed)(p))
    });

    if data_dir == Some("antigravity-cli")
        || (cli_ancestor.is_some()
            && !matches!(data_dir, Some("antigravity" | "antigravity-ide"))
            && !caller.under_bundle(DESKTOP_BUNDLE))
    {
        let is_interactive = cli_ancestor.is_none_or(|proc| interactive(&proc.arguments));
        return Origin {
            host: "cli",
            target: serde_json::Value::Null,
            interactive: is_interactive,
            ask_channel: false,
            category: Some(if is_interactive {
                Category::Cli
            } else {
                Category::Sdk
            }),
            app: None,
        };
    }

    let is_ide = data_dir == Some("antigravity-ide")
        || caller.ancestors.iter().any(|process| {
            process
                .executable
                .to_str()
                .is_some_and(|s| s.contains("Antigravity IDE.app"))
        });

    if is_ide || data_dir == Some("antigravity") || caller.under_bundle(DESKTOP_BUNDLE) {
        let target = if session.is_empty() {
            serde_json::Value::Null
        } else {
            json!({"kind": "antigravity-conversation", "id": session})
        };
        return Origin {
            host: "desktop",
            target,
            interactive: false,
            ask_channel: false,
            category: Some(if is_ide {
                Category::Ide
            } else {
                Category::Desktop
            }),
            app: Some("antigravity"),
        };
    }

    Origin::unsupported()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::process::Ancestor;
    use std::collections::HashMap;

    fn run(
        executable: &str,
        arguments: &[&str],
        bundles: &[&str],
        installed_path: Option<&str>,
    ) -> Origin {
        let mut ancestors = vec![Ancestor {
            pid: None,
            executable: executable.into(),
            resolved: Some(executable.into()),
            arguments: arguments.iter().map(|s| (*s).to_owned()).collect(),
            bundle: None,
        }];
        for bundle in bundles {
            ancestors.push(Ancestor {
                bundle: Some((*bundle).into()),
                ..Ancestor::default()
            });
        }
        let env = HashMap::new();
        let installed =
            |path: &Path| installed_path.is_some_and(|expected| path == Path::new(expected));
        let caller = Caller {
            ancestors: &ancestors,
            env: &env,
            installed: &installed,
            system: &crate::process::Unread,
        };
        origin(&caller, "conv-1")
    }

    #[test]
    fn the_ides_launcher_is_not_the_command_line() {
        let cli = |path: &str, head: &[u8]| {
            is_command_line(Path::new(path), head, |_| panic!("not a wrapper"))
        };
        assert!(cli("/Users/me/.local/bin/agy", b"\xcf\xfa"));
        assert!(cli(r"C:\agy\bin\agy.exe", b"MZ"));
        assert!(!cli("/Users/me/.antigravity/bin/agy", b"#!/usr/bin/env"));
        assert!(!cli(r"C:\antigravity\bin\agy.cmd", b"@e"));
        assert!(!cli("/opt/bin/antigravity", b"\xcf\xfa"));
    }

    #[test]
    fn a_launcher_found_first_does_not_hide_the_command_line() {
        // The IDE's launcher first on PATH, then the CLI.
        let found = |programs: &[&str]| {
            first_command_line(programs.iter().map(PathBuf::from), |path, limit| {
                assert!(limit == READ || limit == 2);
                match path.to_str() {
                    Some("/usr/local/bin/agy") => Some(b"#!/usr/bin/env bash".to_vec()),
                    _ => Some(b"\xcf\xfa".to_vec()),
                }
            })
        };
        let cli = "/Users/me/.local/bin/agy";
        assert_eq!(
            found(&["/usr/local/bin/agy", cli]),
            Some(PathBuf::from(cli))
        );
        assert_eq!(found(&["/usr/local/bin/agy"]), None);
        assert_eq!(found(&[]), None);
    }

    #[test]
    fn homebrews_wrapper_is_the_command_line_when_it_runs_a_native_program() {
        // What `brew install --cask antigravity-cli` writes for /opt/homebrew/bin/agy,
        // under a folder that is absolute on every system.
        let brew = std::env::temp_dir().join("homebrew");
        let cask = brew.join("Caskroom/antigravity-cli/1.5.21,6662629461196800/antigravity");
        let wrapper = format!(
            "#!/bin/bash\nAGY_CLI_DISABLE_AUTO_UPDATE=\"true\" exec \"{}\"  \"$@\"\n",
            cask.display()
        );
        let target = cask.as_path();
        let agy = brew.join("bin/agy");
        let program = agy.as_path();
        let reads = |head: &'static [u8]| {
            move |path: &Path| {
                assert_eq!(path, target);
                Some(head.to_vec())
            }
        };
        assert!(is_command_line(
            program,
            wrapper.as_bytes(),
            reads(b"\xcf\xfa")
        ));
        assert!(!is_command_line(
            program,
            wrapper.as_bytes(),
            reads(b"#!/usr/bin/env")
        ));
        assert!(!is_command_line(program, wrapper.as_bytes(), reads(b"")));
        assert!(!is_command_line(program, wrapper.as_bytes(), |_| None));
        assert!(!is_command_line(
            &brew.join("bin/antigravity"),
            wrapper.as_bytes(),
            reads(b"\xcf\xfa")
        ));
        // Other scripts are never followed, even ones that exec a program.
        for script in [
            "#!/bin/bash\nexec \"/opt/x/agy\"\n",
            "#!/bin/sh\nexec \"/opt/x/agy\" \"$@\"\n",
            "#!/bin/bash\nexec \"agy\" \"$@\"\n",
            "#!/bin/bash\necho hi\nexec \"/opt/x/agy\" \"$@\"\n",
            "#!/bin/bash\nexec \"/opt/x/agy\" \"$@\"\nopen -a Antigravity\n",
            "#!/usr/bin/env bash\nELECTRON_RUN_AS_NODE=1 \"$ELECTRON\" \"$CLI\" \"$@\"\n",
        ] {
            assert!(
                !is_command_line(program, script.as_bytes(), |_| Some(b"\xcf\xfa".to_vec())),
                "{script}"
            );
        }
    }

    #[test]
    fn homebrews_cask_program_is_the_running_command_line() {
        let cli = |path: &str| is_command_line_process(Path::new(path));
        assert!(cli("/Users/me/.local/bin/agy"));
        assert!(cli(r"C:\agy\bin\agy.exe"));
        assert!(cli(
            "/opt/homebrew/Caskroom/antigravity-cli/1.5.21,6662629461196800/antigravity"
        ));
        assert!(cli(
            "/home/linuxbrew/.linuxbrew/caskroom/antigravity-cli/1.5.21/antigravity"
        ));
        assert!(!cli(
            "/Applications/Antigravity.app/Contents/MacOS/Antigravity"
        ));
        assert!(!cli("/opt/homebrew/Caskroom/antigravity/1.0/antigravity"));
        assert!(!cli("/opt/homebrew/Caskroom/antigravity-cli/antigravity"));
        assert!(!cli("/opt/x/antigravity-cli/1.5.21/antigravity"));
        assert!(!cli("antigravity"));
    }

    #[test]
    fn distinguishes_desktop_ide_and_cli_origins() {
        let desktop = run(
            "/Applications/Antigravity.app/Contents/Resources/bin/language_server",
            &["language_server", "--app_data_dir", "antigravity"],
            &[DESKTOP_BUNDLE],
            None,
        );
        assert_eq!(desktop.host, "desktop");
        assert_eq!(
            desktop.target,
            json!({"kind": "antigravity-conversation", "id": "conv-1"})
        );
        assert_eq!(
            (desktop.category, desktop.app),
            (Some(Category::Desktop), Some("antigravity"))
        );

        let ide = run(
            "/Applications/Antigravity IDE.app/Contents/Resources/bin/language_server",
            &["language_server", "--app_data_dir=antigravity-ide"],
            &[],
            None,
        );
        assert_eq!(ide.host, "desktop");
        assert_eq!(
            (ide.category, ide.app),
            (Some(Category::Ide), Some("antigravity"))
        );

        let cli = run("/Users/me/.local/bin/agy", &["agy"], &[], None);
        assert_eq!((cli.host, cli.interactive), ("cli", true));
        assert_eq!(cli.target, serde_json::Value::Null);
        assert_eq!((cli.category, cli.app), (Some(Category::Cli), None));

        let cli_ls = run(
            "/Users/me/.local/bin/language_server",
            &["language_server", "--app_data_dir", "antigravity-cli"],
            &[],
            None,
        );
        assert_eq!((cli_ls.host, cli_ls.interactive), ("cli", true));
        assert_eq!((cli_ls.category, cli_ls.app), (Some(Category::Cli), None));

        let headless = run(
            "/Users/me/.local/bin/agy",
            &["agy", "-p", "fix bug"],
            &[],
            None,
        );
        assert_eq!((headless.host, headless.interactive), ("cli", false));
        assert_eq!(
            (headless.category, headless.app),
            (Some(Category::Sdk), None)
        );

        // Prompts on standard input: how Agent HUD starts one.
        let streamed = run(
            "/Users/me/.local/bin/agy",
            &["agy", "--input-format", "stream-json"],
            &[],
            None,
        );
        assert_eq!((streamed.host, streamed.interactive), ("cli", false));

        let unknown = run("/usr/bin/python3", &["python3"], &[], None);
        assert_eq!(unknown, Origin::unsupported());
    }
}
