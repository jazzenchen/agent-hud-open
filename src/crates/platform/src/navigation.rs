//! Only typed client-owned destinations become fixed native URL schemes. No
//! command, arbitrary URL or callback-declared host is accepted as navigation.
use crate::hooks::origins::is_uuid;
use agent_hud_agents::{discovery::AppNavigation, Discovery, Os, ALL};
use serde_json::{json, Value};
mod antigravity;
#[cfg(windows)]
#[path = "navigation/antigravity_windows.rs"]
mod antigravity_host;
#[cfg(not(windows))]
#[path = "navigation/antigravity_unix.rs"]
mod antigravity_host;
mod claude_job;
pub(super) fn open_antigravity(
    home: &std::path::Path,
    id: &str,
    cwd: Option<&str>,
) -> Result<bool, String> {
    antigravity_host::open(home, id, cwd)
}
/// Focuses an open Gemini Web conversation tab through the bridge when running,
/// otherwise opens `https://gemini.google.com/app/<id>` in Chrome.
pub(super) fn open_gemini_web(data: &std::path::Path, id: &str) -> Result<bool, String> {
    if !crate::hooks::gemini_web_requests::valid_conversation_id(id) {
        return Ok(false);
    }
    if crate::hooks::gemini_web_requests::ask_focus(data, id, std::time::Duration::from_secs(2))? {
        return Ok(true);
    }
    crate::open_link_in(
        &format!("https://gemini.google.com/app/{id}"),
        &["com.google.Chrome"],
    )
}
/// A Claude Code background job moves into the desktop app; false when this
/// host cannot, so the caller falls back.
pub(super) fn open_claude_job(home: &std::path::Path, target: &Value) -> Result<bool, String> {
    claude_job::open(
        home,
        target["id"].as_str().unwrap_or(""),
        target["job"].as_str().unwrap_or(""),
    )
}
pub(super) use crate::os::{activate_app, app_running};
fn resolve_claude_desktop_local_id(id: &str, cowork: bool) -> Option<String> {
    let home = crate::os::home_dir().ok()?;
    let folder = if cowork {
        "local-agent-mode-sessions"
    } else {
        "claude-code-sessions"
    };
    let env = std::env::vars().collect::<crate::os::Environment>();
    let mut matched = Vec::new();
    for org in crate::os::claude_desktop_bases(&home, &env)
        .into_iter()
        .filter_map(|base| std::fs::read_dir(base.join(folder)).ok())
        .flat_map(|entries| entries.flatten())
    {
        let Ok(acct_dir) = std::fs::read_dir(org.path()) else {
            continue;
        };
        for acct in acct_dir.flatten() {
            let Ok(files) = std::fs::read_dir(acct.path()) else {
                continue;
            };
            for file in files.flatten() {
                let path = file.path();
                if path.extension().and_then(|s| s.to_str()) != Some("json") {
                    continue;
                }
                let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                if !stem.strip_prefix("local_").is_some_and(is_uuid) {
                    continue;
                }
                let Ok(bytes) = std::fs::read(&path) else {
                    continue;
                };
                let Ok(meta) = serde_json::from_slice::<Value>(&bytes) else {
                    continue;
                };
                if meta["cliSessionId"].as_str() == Some(id)
                    && meta["sessionId"].as_str() == Some(stem)
                    && meta["isArchived"] != true
                {
                    matched.push(stem.to_owned());
                }
            }
        }
    }
    matched.sort();
    matched.dedup();
    (matched.len() == 1).then(|| matched.pop()).flatten()
}
/// Token-shaped Claude Projects identifiers accepted by the project deep
/// link. Keep project and thread identifiers separate from local session IDs.
fn claude_project_id<'a>(value: &'a str, prefix: &str) -> Option<&'a str> {
    let suffix = value.strip_prefix(prefix)?;
    (suffix.len() >= 6
        && suffix.len() <= 120
        && suffix
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_'))
    .then_some(value)
}
/// The folder of a local Cursor session (one with no cloud `bc-` id), which
/// opens in Cursor itself where the host can; its `cursor://file` link is
/// the fallback, and Cursor asks before it follows one.
pub(super) fn cursor_folder(target: &Value) -> Option<&std::path::Path> {
    if !matches!(
        target["kind"].as_str(),
        Some("cursor-agent" | "cursorAgent")
    ) || target["id"]
        .as_str()
        .is_some_and(|id| id.starts_with("bc-"))
    {
        return None;
    }
    let cwd = target["cwd"].as_str()?.trim();
    cwd.starts_with('/').then(|| std::path::Path::new(cwd))
}

pub fn session_url(target: &Value) -> Option<String> {
    session_url_on(target, crate::os::OS, crate::os::registered_url)
}
pub(super) fn app_target(discovery: &Discovery) -> Option<Value> {
    let target = json!({"kind":discovery.app_navigation?.kind});
    session_url(&target).map(|_| target)
}
/// An agent's app link, where it is verified on `os` and the host can open it.
fn app_url(
    navigation: &AppNavigation,
    os: Os,
    registered: &impl Fn(&str) -> bool,
) -> Option<String> {
    let url = navigation.url.on(os).value()?;
    registered(url).then(|| (*url).to_owned())
}
fn session_url_on(target: &Value, os: Os, registered: impl Fn(&str) -> bool) -> Option<String> {
    let kind = target["kind"].as_str()?;
    if let Some(navigation) = ALL
        .iter()
        .filter_map(|agent| agent.discovery.app_navigation)
        .find(|navigation| navigation.kind == kind)
    {
        return app_url(navigation, os, &registered);
    }
    let id = target["id"].as_str()?;
    match kind {
        "claude-project-thread" if os == Os::MacOs => {
            let project = claude_project_id(target["projectId"].as_str()?, "chan_")?;
            let thread = claude_project_id(id, "cmsg_")?;
            (!thread.starts_with("cmsg_pending_"))
                .then(|| format!("claude://claude.ai/code/project/{project}?thread={thread}"))
        }
        // As Open does, the link also launches the Codex app when it is closed.
        "codex-thread" | "codexThread"
            if is_uuid(id)
                && (app_running("com.openai.codex")
                    || crate::os::registered_bundle("com.openai.codex")) =>
        {
            Some(format!("codex://threads/{id}"))
        }
        "claude-desktop"
        | "claude-desktop-session"
        | "claudeDesktopSession"
        | "claude-cowork"
        | "claude-cowork-session"
        | "claudeCoworkSession" => {
            let cowork = matches!(
                target["kind"].as_str(),
                Some("claude-cowork" | "claude-cowork-session" | "claudeCoworkSession")
            );
            let local_id = if id.strip_prefix("local_").is_some_and(is_uuid) {
                Some(id.to_owned())
            } else if is_uuid(id) {
                resolve_claude_desktop_local_id(id, cowork)
            } else {
                None
            }?;
            let section = if cowork { "cowork" } else { "epitaxy" };
            Some(format!("claude://claude.ai/{section}/{local_id}"))
        }
        "iterm-session" | "iTermSession" if !id.trim().is_empty() && id.len() <= 4096 => {
            let mut url = reqwest::Url::parse("iterm2:reveal").ok()?;
            url.query_pairs_mut().append_pair("sessionid", id);
            Some(url.into())
        }
        "grok-bot-agent" | "grokBotAgent"
            if !id.is_empty()
                && id.len() <= 128
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')) =>
        {
            let mut url = reqwest::Url::parse("grokbot://app/v1/agent").ok()?;
            url.query_pairs_mut().append_pair("id", id);
            Some(url.into())
        }
        // On Windows, where its installer registered dsh://, a Harness
        // session's link names the session; a Harness that reads it switches
        // to it, and today's only shows its window. Elsewhere, or with no
        // registered link, the app link stands in, as before session links.
        // The session link itself is asked about: Windows opens the bare app
        // link even unregistered, by finding Harness, but not this one.
        "deepseek-session" => {
            if os == Os::Windows && agent_hud_agents::deepseek::is_session_id(id) {
                let mut url = reqwest::Url::parse("dsh://open").ok()?;
                url.query_pairs_mut().append_pair("session", id);
                let url = String::from(url);
                if registered(&url) {
                    return Some(url);
                }
            }
            app_url(
                agent_hud_agents::deepseek::AGENT.discovery.app_navigation?,
                os,
                &registered,
            )
        }
        // A cloud agent opens in Cursor's Agents window by its `bc-` id. Cursor
        // has no link for a local session (its composers open only through
        // internal commands), so that one opens its folder in Cursor.
        "cursor-agent" | "cursorAgent" => {
            if id.len() <= 128
                && id.starts_with("bc-")
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
            {
                let mut url =
                    reqwest::Url::parse("cursor://anysphere.cursor-deeplink/agent").ok()?;
                url.query_pairs_mut().append_pair("id", id);
                return Some(url.into());
            }
            let cwd = target["cwd"].as_str()?.trim();
            if !cwd.starts_with('/') {
                return None;
            }
            let mut url = reqwest::Url::parse("cursor://file").ok()?;
            url.set_path(cwd);
            Some(url.into())
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests;
