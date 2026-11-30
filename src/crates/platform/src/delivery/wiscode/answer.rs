//! Result readback through the same signed WisCode control protocol.
use super::*;

impl LocalClients {
    /// Reads the terminal result bound to an already-journaled HUD delivery.
    /// Result text is returned to the journal owner in memory only.
    pub fn wiscode_answer(&self, session: &str, request: &str) -> Result<Option<String>> {
        let Some(receipt) = self.receipt(Provider::WisCode, session, request)? else {
            return Ok(None);
        };
        let Some(session) = session_id(&receipt.session_id) else {
            return Ok(None);
        };
        if !matches!(
            receipt.state,
            DeliveryState::Queued | DeliveryState::Started | DeliveryState::Uncertain
        ) || !installed()
        {
            return Ok(None);
        }
        let deadline = Instant::now() + self.timeout;
        verify_installation(deadline)?;
        native_answer(session, &receipt.client_request_id, deadline)
    }
}

fn native_answer(session: &str, request: &str, deadline: Instant) -> Result<Option<String>> {
    let record = control(&["requests", "get", request], deadline)?;
    let Some(attempt) = record["attemptId"]
        .as_str()
        .filter(|id| valid_uuid(id))
        .filter(|_| {
            record["status"] == "completed"
                && record["requestId"] == request
                && record["sessionId"] == session
                && record["operation"] == "continue"
        })
    else {
        return Ok(None);
    };
    // The local control API paginates complete turns newest first. Search
    // only a bounded recent window and use native ids, never a time guess.
    let mut offset = 0;
    for _ in 0..4 {
        let page = control(
            &[
                "sessions",
                "messages",
                session,
                "--complete-turns",
                "--limit",
                "40",
                "--offset",
                &offset.to_string(),
            ],
            deadline,
        )?;
        if page["sessionId"] != session || page["offset"] != offset {
            return Ok(None);
        }
        let Some(rows) = page["messages"].as_array() else {
            return Ok(None);
        };
        if let Some(answer) = exact_answer(rows, request, attempt) {
            return Ok(Some(answer.to_owned()));
        }
        if page["hasMore"] != true {
            break;
        }
        let Some(next) = page["nextOffset"].as_u64().filter(|next| *next > offset) else {
            break;
        };
        offset = next;
    }
    Ok(None)
}

fn exact_answer<'a>(rows: &'a [Value], request: &str, attempt: &str) -> Option<&'a str> {
    let rows = rows.iter().filter(|row| row["clientTaskId"] == request);
    fn only<'a>(mut rows: impl Iterator<Item = &'a Value>) -> Option<&'a Value> {
        let found = rows.next()?;
        rows.next().is_none().then_some(found)
    }
    let submit = only(
        rows.clone()
            .filter(|row| row["kind"] == "text" && row["role"] == "user"),
    )?;
    let completion = only(rows.clone().filter(|row| row["kind"] == "complete"))?;
    if completion["attemptId"] != attempt
        || completion["state"] != "completed"
        || completion["success"] != true
    {
        return None;
    }
    let turn = submit["providerTurnId"]
        .as_str()
        .filter(|id| valid_uuid(id))?;
    let start = submit["sequence"].as_u64()?;
    let end = completion["sequence"].as_u64()?;
    let final_reply = only(rows.filter(|row| {
        row["kind"] == "text"
            && row["role"] == "assistant"
            && row["isFinal"] == true
            && row["providerTurnId"] == turn
    }))?;
    let at = final_reply["sequence"].as_u64()?;
    final_reply["content"]
        .as_str()
        .map(str::trim)
        .filter(|text| start < at && at < end && !text.is_empty() && text.len() <= 256 * 1024)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_completed_answer_belongs_to_the_native_request_attempt_and_turn() {
        let turn = "9a1d8ade-6ba8-4e02-a41d-6ab431bb481c";
        let mut rows = vec![
            json!({"kind":"text", "role":"user", "clientTaskId":"request", "providerTurnId":turn, "sequence":1}),
            json!({"kind":"text", "role":"assistant", "isFinal":true, "clientTaskId":"request", "providerTurnId":turn, "sequence":2, "content":"result"}),
            json!({"kind":"complete", "clientTaskId":"request", "attemptId":"attempt", "state":"completed", "success":true, "sequence":3}),
        ];
        assert_eq!(exact_answer(&rows, "request", "attempt"), Some("result"));
        assert_eq!(exact_answer(&rows, "request", "other-attempt"), None);
        assert_eq!(exact_answer(&rows, "other-request", "attempt"), None);
        rows[1]["providerTurnId"] = json!("another turn");
        assert_eq!(exact_answer(&rows, "request", "attempt"), None);
    }
}
