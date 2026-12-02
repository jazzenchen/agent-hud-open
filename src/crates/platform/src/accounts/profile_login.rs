//! The official login command and its browser link. All other CLI output is
//! drained and discarded. The app never reads a credential file.
use super::{managed_profiles::Run, AccountContext};
use agent_hud_core::l10n::tr;
use std::{
    io::{self, BufRead, BufReader, Read},
    path::Path,
    process::{Child, Stdio},
    sync::{Arc, Mutex, PoisonError},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Provider {
    Claude,
    Codex,
}

impl Provider {
    pub(super) fn from_params(params: &serde_json::Value) -> Result<Self, String> {
        match params["provider"].as_str() {
            Some("claude") => Ok(Self::Claude),
            Some("codex") => Ok(Self::Codex),
            _ => Err("Unsupported account profile provider".into()),
        }
    }
    pub(super) fn cli(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
        }
    }
    pub(super) fn home_env(self) -> &'static str {
        match self {
            Self::Claude => "CLAUDE_CONFIG_DIR",
            Self::Codex => "CODEX_HOME",
        }
    }
}

pub(super) fn spawn(
    context: &AccountContext,
    provider: Provider,
    executable: &Path,
    home: &Path,
) -> Result<Child, String> {
    let args: &[&str] = match provider {
        Provider::Claude => &["auth", "login"],
        Provider::Codex => &["login"],
    };
    let mut command = crate::os::engine_command(executable, args)
        .map_err(|_| tr!("Account sign-in could not start."))?;
    command
        .current_dir(home)
        .envs(&context.env)
        .env("PATH", crate::os::engine_path(&context.home, &context.env))
        .env(provider.home_env(), home)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    crate::os::configure_command(&mut command);
    crate::os::spawn(&mut command).map_err(|_| tr!("Account sign-in could not start."))
}

pub(super) fn read_url(
    mut stream: impl Read + Send + 'static,
    run: &Arc<Mutex<Run>>,
    provider: Provider,
) -> io::Result<()> {
    let run = Arc::downgrade(run);
    std::thread::Builder::new()
        .name("agenthud-login-link".into())
        .spawn(move || {
            let output = BufReader::new(stream.by_ref().take(64 * 1024));
            for line in output.lines().map_while(Result::ok) {
                let Some(url) = authorization_url(&line, provider) else {
                    continue;
                };
                if let Some(run) = run.upgrade() {
                    run.lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .set_url(url);
                }
                break;
            }
            let _ = io::copy(&mut stream, &mut io::sink());
        })?;
    Ok(())
}

fn authorization_url(line: &str, provider: Provider) -> Option<String> {
    let allowed: &[&str] = match provider {
        Provider::Claude => &["claude.ai", "platform.claude.com", "console.anthropic.com"],
        Provider::Codex => &["auth.openai.com"],
    };
    for word in line.split_ascii_whitespace() {
        let Some(at) = word.find("https://") else {
            continue;
        };
        let text = word[at..]
            .split('\u{1b}')
            .next()?
            .trim_end_matches([')', ']', '>', '"', '\'', ',', '.']);
        let Ok(url) = reqwest::Url::parse(text) else {
            continue;
        };
        if url.host_str().is_some_and(|h| allowed.contains(&h))
            && url.username().is_empty()
            && url.password().is_none()
            && url.port().is_none()
            && url.path() == "/oauth/authorize"
        {
            return Some(url.into());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_current_providers_authorization_link_is_returned() {
        assert_eq!(
            authorization_url(
                "Open (https://auth.openai.com/oauth/authorize?state=abc).",
                Provider::Codex
            )
            .as_deref(),
            Some("https://auth.openai.com/oauth/authorize?state=abc")
        );
        for url in [
            "https://auth.openai.com.example.org/oauth/authorize",
            "https://auth.openai.com@other.test/oauth/authorize",
            "https://auth.openai.com:99/oauth/authorize",
            "http://auth.openai.com/oauth/authorize",
            "https://auth.openai.com/callback?code=value",
            "https://claude.ai/oauth/authorize",
        ] {
            assert!(authorization_url(url, Provider::Codex).is_none());
        }
    }
}
