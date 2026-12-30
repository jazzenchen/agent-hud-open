use super::*;
impl BridgeHub {
    fn prepare_command(
        &self,
        agent_id: &str,
        command: &BridgeCommand,
    ) -> Result<(Arc<Connection>, String, Vec<u8>), String> {
        if !self.is_enabled(agent_id) {
            return Err(format!("Custom agent '{agent_id}' is not enabled"));
        }
        let owner_conn_id = command.session_id.as_deref().and_then(|sid| {
            self.session_owners
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .get(&(agent_id.to_owned(), sid.to_owned()))
                .copied()
        });
        let conn = {
            let connections = self
                .connections
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let list = connections
                .get(agent_id)
                .filter(|list| !list.is_empty())
                .ok_or_else(|| format!("Custom agent bridge '{agent_id}' is not connected"))?;
            owner_conn_id
                .and_then(|cid| list.iter().find(|c| c.conn_id == cid))
                .or_else(|| {
                    list.iter()
                        .rev()
                        .find(|c| c.info.capabilities.supports(&command.action))
                })
                .or_else(|| list.last())
                .cloned()
                .ok_or_else(|| format!("Custom agent bridge '{agent_id}' is not connected"))?
        };

        if !conn.info.capabilities.supports(&command.action) {
            return Err(format!(
                "Custom agent '{agent_id}' does not support '{}'",
                command.action
            ));
        }

        let id = format!("cmd_{}", uuid::Uuid::new_v4().simple());
        let mut envelope = json!({
            "type": "command",
            "id": id,
            "action": command.action,
        });
        if let Some(session_id) = command.session_id.as_deref().filter(|s| !s.is_empty()) {
            envelope["session_id"] = json!(session_id);
        }
        if let Some(text) = &command.text {
            envelope["text"] = json!(text);
        }
        if let Some(title) = command.title.as_deref().filter(|s| !s.is_empty()) {
            envelope["title"] = json!(title);
        }
        if command.require_reply {
            envelope["require_reply"] = json!(true);
        }
        if let Some(timeout_ms) = command.timeout_ms {
            envelope["timeout_ms"] = json!(timeout_ms);
        }
        if !command.attachments.is_empty() {
            envelope["attachments"] = json!(command.attachments);
        }

        let mut payload = serde_json::to_vec(&envelope).map_err(|e| e.to_string())?;
        payload.push(b'\n');
        if payload.len() > LINE_LIMIT {
            return Err("Custom bridge command exceeds maximum frame size".into());
        }
        Ok((conn, id, payload))
    }

    /// Starts an outbound command asynchronously, records it in the bounded
    /// in-memory command table (`state: "pending"`), and settles delivery in the
    /// background up to `total_timeout`. `on_reply` is invoked once when the
    /// command transitions to `"replied"` (either via an asynchronous upstream
    /// `session.turn.completed` event or directly via `command_result.reply`).
    pub fn start_command_async(
        self: &Arc<Self>,
        agent_id: &str,
        command: BridgeCommand,
        from: &str,
        want_reply: bool,
        total_timeout: Duration,
        on_reply: Option<Arc<dyn Fn(&CommandRecord) + Send + Sync>>,
    ) -> Result<CommandRecord, String> {
        let (conn, id, payload) = self.prepare_command(agent_id, &command)?;
        let now = now_ms();
        let record = CommandRecord {
            id: id.clone(),
            agent_id: agent_id.to_owned(),
            session_id: command.session_id.clone().filter(|s| !s.is_empty()),
            from: from.to_owned(),
            action: command.action.clone(),
            text: command.text.clone(),
            require_reply: want_reply || command.require_reply,
            created_at_ms: now,
            updated_at_ms: now,
            state: "pending".into(),
            reply: None,
            files: Vec::new(),
            error: None,
        };

        let (tx, rx) = mpsc::channel();
        self.pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(
                id.clone(),
                PendingCommand {
                    conn_id: conn.conn_id,
                    tx,
                },
            );
        if let Some(cb) = on_reply {
            self.reply_callbacks
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(id.clone(), cb);
        }

        {
            let mut records = self.records.lock().unwrap_or_else(PoisonError::into_inner);
            prune_records(&mut records, now);
            records.push_back(record.clone());
            while records.len() > MAX_COMMAND_RECORDS {
                if let Some(evicted) = records.pop_front() {
                    self.reply_callbacks
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .remove(&evicted.id);
                }
            }
        }

        if let Err(error) = (conn.write_line)(&payload) {
            self.pending
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(&id);
            let err_msg = format!("Failed to send command to '{agent_id}': {error}");
            self.settle_record(&id, None, Some(err_msg.clone()));
            return Err(err_msg);
        }

        let hub = Arc::clone(self);
        let wait_id = id.clone();
        let wait_agent = agent_id.to_owned();
        let _ = std::thread::Builder::new()
            .name("agenthud-bridge-cmd-wait".into())
            .spawn(move || match rx.recv_timeout(total_timeout) {
                Ok(res) => {
                    hub.settle_record(&wait_id, Some(res), None);
                }
                Err(RecvTimeoutError::Timeout) => {
                    hub.pending
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .remove(&wait_id);
                    hub.settle_record(
                        &wait_id,
                        None,
                        Some(format!(
                            "Custom agent '{wait_agent}' timed out waiting for command_result"
                        )),
                    );
                }
                Err(RecvTimeoutError::Disconnected) => {
                    hub.settle_record(
                        &wait_id,
                        None,
                        Some(format!(
                            "Custom agent '{wait_agent}' disconnected before replying"
                        )),
                    );
                }
            });

        Ok(record)
    }

    fn settle_record(
        &self,
        id: &str,
        result: Option<CommandResult>,
        transport_error: Option<String>,
    ) -> Option<CommandRecord> {
        let now = now_ms();
        let mut records = self.records.lock().unwrap_or_else(PoisonError::into_inner);
        let rec = records.iter_mut().find(|r| r.id == id)?;
        // If an async `session.turn.completed` already marked this record
        // replied before `command_result` arrived, keep the reply intact.
        if rec.state == "replied" {
            return Some(rec.clone());
        }
        rec.updated_at_ms = now;
        match result {
            Some(res) if res.ok => {
                if let Some(sid) = res.session_id.filter(|s| !s.is_empty()) {
                    rec.session_id = Some(sid);
                }
                let reply = res.reply.filter(|s| !s.is_empty());
                if reply.is_some() {
                    rec.reply = reply;
                }
                if !res.files.is_empty() {
                    rec.files = res.files;
                }
                rec.error = None;
                rec.state = if rec.reply.is_some() || !rec.files.is_empty() {
                    "replied".into()
                } else if rec.action == "start_session" {
                    "started".into()
                } else {
                    "delivered".into()
                };
            }
            Some(res) => {
                rec.state = "failed".into();
                rec.error = Some(
                    res.error
                        .unwrap_or_else(|| format!("Custom agent rejected {}", rec.action)),
                );
            }
            None => {
                rec.state = "failed".into();
                rec.error = transport_error.or_else(|| Some("Custom agent command failed".into()));
            }
        }
        let cloned = rec.clone();
        drop(records);
        self.record_notify.notify_all();
        if cloned.state == "replied" {
            if let Some(cb) = self
                .reply_callbacks
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(id)
            {
                cb(&cloned);
            }
        } else if cloned.state == "failed" {
            self.reply_callbacks
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(id);
        }
        Some(cloned)
    }

    /// Correlates an asynchronous upstream `session.turn.completed` event
    /// (carrying `message` and optional downloaded `files`) to the newest
    /// awaiting `CommandRecord` for `agent_id` + `native_session_id`, waking
    /// `get_message(..., wait)` waiters and firing the return `hud:flight`.
    pub fn complete_turn_for_session(
        &self,
        agent_id: &str,
        native_session_id: &str,
        message: Option<String>,
        files: Vec<DownloadedFile>,
    ) {
        fn is_ephemeral_session(sid: Option<&str>) -> bool {
            match sid {
                None | Some("") | Some("default") | Some("new") => true,
                Some(s) => {
                    s.starts_with("tab-")
                        || s.starts_with("pending-")
                        || s.starts_with("muse-home")
                        || s.starts_with("chatgpt-home")
                }
            }
        }
        let now = now_ms();
        let matched = {
            let mut records = self.records.lock().unwrap_or_else(PoisonError::into_inner);
            prune_records(&mut records, now);
            let awaiting = |r: &CommandRecord| {
                r.agent_id == agent_id
                    && matches!(r.state.as_str(), "delivered" | "started" | "pending")
            };
            // Pass 1: exact native session_id match.
            let exact_idx = (!native_session_id.is_empty())
                .then(|| {
                    records.iter().rposition(|r| {
                        awaiting(r) && r.session_id.as_deref() == Some(native_session_id)
                    })
                })
                .flatten();
            // Pass 2: fallback for start_session or ephemeral session IDs (e.g. "tab-123" -> real conv ID).
            let target_idx = exact_idx.or_else(|| {
                records.iter().rposition(|r| {
                    awaiting(r)
                        && (r.action == "start_session"
                            || is_ephemeral_session(r.session_id.as_deref()))
                })
            });
            target_idx.map(|idx| {
                let r = &mut records[idx];
                if !native_session_id.is_empty() {
                    r.session_id = Some(native_session_id.to_owned());
                }
                if let Some(text) = message.filter(|s| !s.is_empty()) {
                    r.reply = Some(text);
                }
                if !files.is_empty() {
                    r.files = files;
                }
                r.state = "replied".into();
                r.updated_at_ms = now;
                r.clone()
            })
        };
        let Some(rec) = matched else {
            return;
        };
        self.record_notify.notify_all();
        if let Some(cb) = self
            .reply_callbacks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&rec.id)
        {
            cb(&rec);
        }
    }

    /// Waits up to `max_wait` for command `id` to leave `"pending"` (fast
    /// delivery ack). Returns `None` if `id` is not a known custom-bridge record.
    pub fn wait_command(&self, id: &str, max_wait: Duration) -> Option<CommandRecord> {
        let deadline = Instant::now() + max_wait;
        let mut records = self.records.lock().unwrap_or_else(PoisonError::into_inner);
        prune_records(&mut records, now_ms());
        loop {
            let current = records.iter().find(|r| r.id == id)?.clone();
            if current.state != "pending" {
                return Some(current);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Some(current);
            }
            let (guard, _) = self
                .record_notify
                .wait_timeout(records, left)
                .unwrap_or_else(PoisonError::into_inner);
            records = guard;
        }
    }

    /// Waits up to `max_wait` for command `id` to reach `"replied"` or `"failed"`
    /// (used by `get_message(id, wait)`). Wakes immediately on `Condvar` when
    /// `session.turn.completed` arrives.
    pub fn wait_for_reply(&self, id: &str, max_wait: Duration) -> Option<CommandRecord> {
        let deadline = Instant::now() + max_wait;
        let mut records = self.records.lock().unwrap_or_else(PoisonError::into_inner);
        prune_records(&mut records, now_ms());
        loop {
            let current = records.iter().find(|r| r.id == id)?.clone();
            if matches!(current.state.as_str(), "replied" | "failed") {
                return Some(current);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Some(current);
            }
            let (guard, _) = self
                .record_notify
                .wait_timeout(records, left)
                .unwrap_or_else(PoisonError::into_inner);
            records = guard;
        }
    }

    /// Returns recent custom-bridge command records, newest first.
    pub fn recent_commands(&self, limit: usize) -> Vec<CommandRecord> {
        let mut records = self.records.lock().unwrap_or_else(PoisonError::into_inner);
        prune_records(&mut records, now_ms());
        records.iter().rev().take(limit).cloned().collect()
    }

    /// Dispatch a downstream command to a connected, enabled custom agent
    /// bridge and wait up to `timeout` for its `command_result`.
    /// When `command.session_id` matches a live connection in `session_owners`,
    /// routes strictly to that connection; otherwise routes to the most recently
    /// registered live connection for `agent_id`.
    pub fn send_command(
        &self,
        agent_id: &str,
        command: BridgeCommand,
        timeout: Duration,
    ) -> Result<CommandResult, String> {
        let (conn, id, payload) = self.prepare_command(agent_id, &command)?;

        let (tx, rx) = mpsc::channel();
        self.pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(
                id.clone(),
                PendingCommand {
                    conn_id: conn.conn_id,
                    tx,
                },
            );

        if let Err(error) = (conn.write_line)(&payload) {
            self.pending
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(&id);
            return Err(format!("Failed to send command to '{agent_id}': {error}"));
        }

        match rx.recv_timeout(timeout) {
            Ok(result) => Ok(result),
            Err(RecvTimeoutError::Timeout) => {
                self.pending
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .remove(&id);
                Err(format!(
                    "Custom agent '{agent_id}' timed out waiting for command_result"
                ))
            }
            Err(RecvTimeoutError::Disconnected) => Err(format!(
                "Custom agent '{agent_id}' disconnected before replying"
            )),
        }
    }
}
fn prune_records(records: &mut VecDeque<CommandRecord>, now: i64) {
    while let Some(front) = records.front() {
        if now.saturating_sub(front.updated_at_ms) > RECORD_RETENTION_MS {
            records.pop_front();
        } else {
            break;
        }
    }
}
