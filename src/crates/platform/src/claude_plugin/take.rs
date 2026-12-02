//! The one claim routine every claimer of the prompts folder uses: the
//! oldest waiting prompts first, each claimed once by whoever makes its
//! `<id>.claim`.
use super::*;

impl ClaudeChannel {
    /// Claims the waiting prompts for `session` that `wanted` picks from
    /// their files, oldest first and at most `limit`, as `take_next` claims
    /// one: a withdrawal asked for or a lifetime ended on the way is written
    /// down instead.
    pub(crate) fn take_where(
        &self,
        session: &str,
        now: SystemTime,
        limit: Option<usize>,
        wanted: impl Fn(&Value) -> bool,
    ) -> Result<Vec<(String, String)>, Refusal> {
        if !valid_name(session) {
            return Err(Refusal::InvalidInput("identity".into()));
        }
        // No folder is an empty queue; one that cannot be read is not.
        let files = match fs::read_dir(self.directory().join("prompts").join(session)) {
            Ok(files) => files,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error.into()),
        };
        let mut items: Vec<(u64, String, PathBuf, Value)> = files
            .filter_map(|entry| {
                let path = entry.ok()?.path();
                let id = path.file_stem()?.to_str()?.to_string();
                if path.extension()?.to_str()? != "json" || !valid_name(&id) {
                    return None;
                }
                let value: Value = serde_json::from_slice(&fs::read(&path).ok()?).ok()?;
                Some((value["at"].as_u64().unwrap_or(0), id, path, value))
            })
            .collect();
        items.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
        let at = millis(now);
        let mut taken = Vec::new();
        for (_, id, path, value) in items {
            if limit.is_some_and(|limit| taken.len() >= limit) {
                break;
            }
            match self.take_one(session, (&id, &path, value), at, &wanted) {
                Ok(Some(text)) => taken.push((id, text)),
                Ok(None) => {}
                // What was claimed before is the caller's: it is marked taken.
                Err(_) if !taken.is_empty() => break,
                Err(error) => return Err(error),
            }
        }
        Ok(taken)
    }

    /// Claims one prompt `take_where` looks at, with its text; None when it
    /// is not one to take now.
    fn take_one(
        &self,
        session: &str,
        (id, path, mut value): (&str, &Path, Value),
        at: u64,
        wanted: &impl Fn(&Value) -> bool,
    ) -> Result<Option<String>, Refusal> {
        if !wanted(&value)
            || [
                "cancelledAt",
                "expiredAt",
                "refused",
                "startedAt",
                "takenAt",
            ]
            .iter()
            .any(|key| value.get(*key).is_some())
        {
            return Ok(None);
        }
        let cancel = self.cancel_path(session, id)?;
        if cancel.exists() {
            value["cancelledAt"] = serde_json::json!(at);
            write_json(path, &value)?;
            let _ = fs::remove_file(cancel);
            return Ok(None);
        }
        if value["expiresAt"].as_u64().is_some_and(|exp| exp <= at) {
            value["expiredAt"] = serde_json::json!(at);
            write_json(path, &value)?;
            return Ok(None);
        }
        let Some(text) = value["text"].as_str().map(str::to_owned) else {
            return Ok(None);
        };
        match crate::os::private_file(&path.with_extension("claim"), true) {
            Ok(_) => {}
            // Another process claimed it a moment ago.
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => return Ok(None),
            Err(error) => return Err(error.into()),
        }
        value["takenAt"] = serde_json::json!(at);
        value["startedAt"] = serde_json::json!(at);
        write_json(path, &value)?;
        Ok(Some(text))
    }
}
