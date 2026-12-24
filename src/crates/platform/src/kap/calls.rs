//! The requests Agent HUD makes of a KAP server: the workspaces, to put a
//! new session where the person's are; a new session; a prompt; a session
//! archived or restored; the account's usage, for the sign-in it renews.
//! Every answer is Kimi's envelope, `{code, msg, data}`, `code` 0 for one
//! that went through. A request that may have reached the server and got no
//! readable answer is uncertain, and is never made again.
use super::{KapError, Server};
use serde_json::{json, Value};
use std::path::Path;

/// Kimi's codes for a session another of its processes holds, that is busy,
/// or that changed under the server: nothing went in.
const IN_USE: [i64; 3] = [40901, 40931, 40932];
/// Kimi's code for a session it does not have.
const NO_SESSION: i64 = 40401;

/// A prompt the server took: running now, or queued behind the session's
/// turn in progress, which Kimi starts by itself.
#[derive(Debug, PartialEq, Eq)]
pub enum Sent {
    Running,
    Queued,
}

/// A new session, and what became of its first prompt.
#[derive(Debug)]
pub struct Started {
    /// Kimi's own id of the session.
    pub session: String,
    pub prompt: Result<Sent, KapError>,
}

impl Server {
    fn call(&self, request: reqwest::blocking::RequestBuilder) -> Result<Value, KapError> {
        let response = request.bearer_auth(&self.token).send().map_err(|error| {
            if error.is_connect() {
                // Nothing left for the server.
                KapError::Failed("Kimi Code's server could not be reached".into())
            } else {
                KapError::Uncertain("Kimi Code's server did not answer".into())
            }
        })?;
        let status = response.status();
        match status.as_u16() {
            401 | 403 => {
                let words = "Kimi Code's server did not take Agent HUD's key from server.token";
                return Err(KapError::Failed(words.into()));
            }
            429 => {
                return Err(KapError::Failed(
                    "Kimi Code's server is limiting requests now".into(),
                ))
            }
            _ => {}
        }
        let body: Value = response
            .json()
            .map_err(|_| KapError::Uncertain(format!("Kimi Code's server answered {status}")))?;
        match body["code"].as_i64() {
            Some(0) => Ok(body["data"].clone()),
            Some(code) => {
                let msg = body["msg"].as_str().unwrap_or("refused");
                let words = format!("Kimi Code said: {msg} ({code})");
                // A failure of its own after taking the request may have
                // left it in: Kimi's internal errors are 5xxxx.
                Err(match code {
                    code if IN_USE.contains(&code) => KapError::InUse(words),
                    code if code >= 50000 => KapError::Uncertain(words),
                    _ => KapError::Failed(words),
                })
            }
            None => Err(KapError::Uncertain(format!(
                "Kimi Code's server answered {status} with no result"
            ))),
        }
    }

    fn url(&self, path: &str) -> String {
        format!("{}/api/v1{path}", self.origin)
    }

    /// `text` into Kimi's session `session` as a new turn, or queued behind
    /// the turn it runs. `prompt_id` names it: Kimi answers the same id with
    /// what it answered first, so a second try sends nothing twice.
    pub fn prompt(&self, session: &str, prompt_id: &str, text: &str) -> Result<Sent, KapError> {
        named(session)?;
        let body = json!({
            "prompt_id": prompt_id,
            "content": [{"type": "text", "text": text}],
        });
        let path = format!("/sessions/{session}/prompts");
        let data = self.call(self.client.post(self.url(&path)).json(&body))?;
        match data["status"].as_str() {
            Some("running") => Ok(Sent::Running),
            // Held until a worktree is ready, then sent by Kimi itself.
            Some("queued" | "blocked") => Ok(Sent::Queued),
            Some("failed") => Err(KapError::Failed("Kimi Code did not run it".into())),
            _ => Err(KapError::Uncertain(
                "Kimi Code's answer did not say what became of it".into(),
            )),
        }
    }

    /// Archives `session`, or restores it; asking twice changes nothing.
    /// False: Kimi has no such session.
    pub fn archive(&self, session: &str, archived: bool) -> Result<bool, KapError> {
        named(session)?;
        let action = if archived { "archive" } else { "restore" };
        let path = format!("/sessions/{session}:{action}");
        match self.call(self.client.post(self.url(&path)).json(&json!({}))) {
            Ok(_) => Ok(true),
            Err(KapError::Failed(words)) if words.ends_with(&format!("({NO_SESSION})")) => {
                Ok(false)
            }
            Err(error) => Err(error),
        }
    }

    /// Has Kimi Code read its account's usage, for which it renews its
    /// sign-in first where that has expired, under its own lock and into its
    /// own file. The usage is left: the file's sign-in is read as ever.
    pub fn renew_sign_in(&self) -> Result<(), KapError> {
        let data = self.call(self.client.get(self.url("/oauth/usage")))?;
        // Its own words on a failure may quote an answer: they go nowhere.
        match data["kind"].as_str() {
            Some("ok") => Ok(()),
            _ => Err(KapError::Failed(
                "Kimi Code could not read its account".into(),
            )),
        }
    }

    /// A new session in `folder`, then `text` as its first prompt.
    pub fn start(&self, folder: &Path, prompt_id: &str, text: &str) -> Result<Started, KapError> {
        let session = self.create(folder)?;
        let prompt = self.prompt(&session, prompt_id, text);
        Ok(Started { session, prompt })
    }

    /// A new session in `folder`, with no prompt yet: its id. It joins the
    /// workspace the person already has for that folder, the desktop app's
    /// own first; else Kimi makes one for the folder.
    pub(crate) fn create(&self, folder: &Path) -> Result<String, KapError> {
        let root = folder.to_string_lossy().into_owned();
        let body = match self.workspace(folder)? {
            Some(id) => json!({"workspace_id": id, "workspace_root": root}),
            None => json!({"workspace_root": root}),
        };
        let data = self.call(self.client.post(self.url("/sessions")).json(&body))?;
        let session = data["id"].as_str().filter(|id| !id.is_empty());
        let unnamed = || KapError::Uncertain("Kimi Code's answer named no session".into());
        session.map(str::to_owned).ok_or_else(unnamed)
    }

    /// The person's workspace whose root is `folder`.
    fn workspace(&self, folder: &Path) -> Result<Option<String>, KapError> {
        // Reading changes nothing, so a lost answer is a plain failure.
        let data = self
            .call(self.client.get(self.url("/workspaces")))
            .map_err(|error| match error {
                KapError::Uncertain(words) => KapError::Failed(words),
                other => other,
            })?;
        let wanted = same_folder_key(&folder.to_string_lossy());
        let items = data["items"].as_array().cloned().unwrap_or_default();
        let mut matching = items
            .iter()
            .filter(|item| item["root"].as_str().map(same_folder_key).as_deref() == Some(&wanted))
            .collect::<Vec<_>>();
        matching.sort_by_key(|item| item["kind"] != "managed");
        Ok(matching
            .first()
            .and_then(|item| item["id"].as_str())
            .map(str::to_owned))
    }
}

/// An id that can stand in an address as it is.
fn named(session: &str) -> Result<(), KapError> {
    if session.is_empty() || session.contains(['/', '?', '#', ':']) {
        return Err(KapError::Failed("Not a Kimi Code session id".into()));
    }
    Ok(())
}

/// A folder as Kimi's guide compares them: separators either way, no
/// trailing one, and on Windows any letter case.
fn same_folder_key(path: &str) -> String {
    let mut key = path.replace('\\', "/");
    while key.len() > 1 && key.ends_with('/') && !key.ends_with(":/") {
        key.pop();
    }
    if crate::os::OS == agent_hud_agents::Os::Windows {
        key = key.to_lowercase();
    }
    key
}

#[cfg(test)]
pub(super) fn folder_key(path: &str) -> String {
    same_folder_key(path)
}
