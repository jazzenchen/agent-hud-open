//! Taking words back for a sender that may send them again: only what
//! nothing took, and nothing can take any more. What a file says is not
//! enough to know that. Two hooks that look at once can write over each
//! other's mark, the plugins of Claude Code and DeepSeek Harness create no
//! `<id>.claim`, and Harness's looks for a withdrawal only before it takes
//! the words.
use super::*;

/// How long a withdrawal stands before words nothing took by then count as
/// taken back: a plugin that looked for one just before has long written
/// `takenAt`.
pub const SETTLE: Duration = Duration::from_secs(5);
/// How long the file of words nothing took still says so, without them.
pub const UNTAKEN_LIFETIME: Duration = Duration::from_secs(7 * 86_400);

/// Written into `<id>.claim` by a sender that takes words back. The hooks
/// leave theirs empty, so one left by a crash is told apart.
const OURS: &[u8] = b"untaken";
/// In the file of words nothing took and nothing can: when that was known.
const UNTAKEN: &str = "untakenAt";

/// Whether words could be taken back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TakenBack {
    /// Nothing took them, and nothing can any more.
    Yes,
    /// The plugin took them and turned them down, with its reason.
    Refused(String),
    /// They were taken.
    No,
    /// A withdrawal stands, but not long enough yet: look again.
    NotYet,
    /// Nothing says whether they were taken: their file is gone, or someone
    /// claimed them and wrote nothing more.
    Unknown,
}

impl ClaudeChannel {
    /// Takes back the words `id` left for `session`. `claims`: whoever takes
    /// words here creates `<id>.claim` first (the hook channel), so creating
    /// it settles the matter at once. Otherwise (the plugins of Claude Code
    /// and DeepSeek Harness) a withdrawal is left, and has to stand for
    /// `SETTLE`.
    pub fn take_back(
        &self,
        session: &str,
        id: &str,
        claims: bool,
        now: SystemTime,
    ) -> Result<TakenBack, Refusal> {
        let path = self.prompt(session, id)?;
        let Some(prompt) = read(&path)? else {
            return Ok(TakenBack::Unknown);
        };
        if let Some(known) = known(&prompt) {
            return Ok(known);
        }
        if claims {
            return match claim_back(&path)? {
                true => {
                    let _ = fs::remove_file(self.cancel_path(session, id)?);
                    forget_words(&path, &prompt, "cancelledAt", now)?;
                    Ok(TakenBack::Yes)
                }
                // Claimed by another: it writes `takenAt` next, unless it
                // stopped first or its mark was written over.
                false => Ok(match read(&path)?.as_ref().and_then(known) {
                    Some(known) => known,
                    None if file_age(&path.with_extension("claim"), now) < SETTLE => {
                        TakenBack::NotYet
                    }
                    None => TakenBack::Unknown,
                }),
            };
        }
        let cancel = self.cancel_path(session, id)?;
        if !cancel.exists() {
            write_json(&cancel, &serde_json::json!({"cancelledAt": millis(now)}))?;
        }
        // Read after the withdrawal is there to be seen.
        let Some(prompt) = read(&path)? else {
            return Ok(TakenBack::Unknown);
        };
        if let Some(known) = known(&prompt) {
            return Ok(known);
        }
        // Here only the plugin that takes words writes these.
        let answered = prompt.get("cancelledAt").is_some() || prompt.get("expiredAt").is_some();
        if !answered && file_age(&cancel, now) < SETTLE {
            return Ok(TakenBack::NotYet);
        }
        forget_words(&path, &prompt, "cancelledAt", now)?;
        Ok(TakenBack::Yes)
    }

    /// For the sweep: the words of `path`, left longer ago than they can be
    /// taken, are forgotten, and the file says nothing took them. False when
    /// that is not so, or cannot be known.
    pub(super) fn expire_untaken(path: &Path, prompt: &Value, now: SystemTime) -> bool {
        known(prompt).is_none()
            && prompt.get("text").is_some()
            && claim_back(path).unwrap_or(false)
            && forget_words(path, prompt, "expiredAt", now).is_ok()
    }

    /// Whether the file says nothing took its words (`expire_untaken`).
    pub(super) fn untaken(prompt: &Value) -> bool {
        prompt.get(UNTAKEN).is_some()
    }
}

/// What the file alone settles. A withdrawal or an expiry alone does not:
/// it may have been written over a `takenAt`.
fn known(prompt: &Value) -> Option<TakenBack> {
    if ClaudeChannel::untaken(prompt) {
        return Some(TakenBack::Yes);
    }
    if let Some(reason) = prompt.get("refused") {
        return Some(TakenBack::Refused(
            reason.as_str().unwrap_or_default().into(),
        ));
    }
    let taken = prompt.get("takenAt").is_some() || prompt.get("startedAt").is_some();
    // Claude Code's plugin took them, saw the withdrawal and submitted nothing.
    let withdrawn = prompt.get("cancelledAt").is_some() && prompt.get("startedAt").is_none();
    taken.then_some(if withdrawn {
        TakenBack::Yes
    } else {
        TakenBack::No
    })
}

/// Creates `<id>.claim` as this sender's own; true as well when an earlier
/// try that stopped halfway did. False when another has it.
fn claim_back(path: &Path) -> Result<bool, Refusal> {
    let claim = path.with_extension("claim");
    match crate::os::private_file(&claim, true) {
        Ok(mut file) => {
            file.write_all(OURS)?;
            file.sync_all()?;
            Ok(true)
        }
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            Ok(fs::read(&claim).is_ok_and(|bytes| bytes == OURS))
        }
        Err(error) => Err(error.into()),
    }
}

/// Writes the file without its words, marked `how` and as taken by nothing.
fn forget_words(path: &Path, prompt: &Value, how: &str, now: SystemTime) -> Result<(), Refusal> {
    let mut kept = serde_json::json!({});
    for key in ["id", "at", "expiresAt", "by"] {
        if let Some(value) = prompt.get(key) {
            kept[key] = value.clone();
        }
    }
    kept[how] = millis(now).into();
    kept[UNTAKEN] = millis(now).into();
    write_json(path, &kept)
}

fn read(path: &Path) -> Result<Option<Value>, Refusal> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|e| Refusal::Protocol(e.to_string())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

#[cfg(test)]
mod tests;
