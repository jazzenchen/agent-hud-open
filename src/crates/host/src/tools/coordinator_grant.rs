//! A grant for a local external coordinator. The grant is deliberately
//! separate from caller metadata: knowing a session ID never grants access.
use serde_json::{json, Value};
use std::sync::{Mutex, PoisonError, TryLockError};
use std::time::{Duration, Instant};
use uuid::Uuid;

pub(super) const CLIENT: &str = "external-coordinator";
const MAX_TEXT: usize = 32_768;
const LEASE: Duration = Duration::from_secs(30 * 60);

/// Serializes grant replacement/revocation with coordinator authorization and
/// dispatch. Revocation cannot acknowledge while an already-authorized call
/// is still publishing an operation or reading a reply.
#[derive(Default)]
pub(crate) struct CoordinatorGrants(pub(super) Mutex<Option<Grant>>);

impl CoordinatorGrants {
    pub(crate) fn expire(&self, now: Instant) -> Option<String> {
        let mut guard = match self.0.try_lock() {
            Ok(guard) => guard,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => return None,
        };
        if guard.as_ref().is_some_and(|grant| now >= grant.expires) {
            return guard.take().map(|grant| grant.id);
        }
        None
    }

    pub(super) fn dispatch(
        &self,
        request: &Value,
        snapshot: &Value,
        now: impl Fn() -> Instant,
        run: impl FnOnce(&Value) -> Result<Value, String>,
    ) -> Result<Value, String> {
        let guard = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let grant = guard
            .as_ref()
            .ok_or("No owner-approved coordinator grant")?;
        let operation = grant.authorize(request, snapshot, now())?;
        let result = if request["name"] == "list_sessions" {
            Ok(operation)
        } else {
            run(&operation)
        };
        // A slow read must not disclose reply/session content after expiry.
        // A send already accepted by a recipient may not be retractable.
        if request["name"] != "send_message" && now() >= grant.expires {
            return Err("Coordinator grant expired".into());
        }
        result
    }
}

pub(super) struct Grant {
    token: String,
    id: String,
    targets: Vec<(String, String)>,
    expires: Instant,
}

impl Grant {
    /// Only the owner's native settings UI should call this constructor.
    pub(super) fn issue(
        name: &str,
        targets: Vec<(String, String)>,
        now: Instant,
    ) -> Result<Self, String> {
        if name.is_empty()
            || name.len() > 32
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b' ' | b'_' | b'-'))
        {
            return Err(
                "Coordinator name: 1–32 letters, numbers, spaces, underscores or hyphens".into(),
            );
        }
        if targets.is_empty() || targets.len() > 20 {
            return Err("Choose between one and twenty sessions".into());
        }
        if targets
            .iter()
            .any(|(source, id)| source.starts_with("custom-") || id.starts_with("custom-"))
        {
            return Err("Custom bridge sessions cannot be granted coordinator access".into());
        }
        Ok(Self {
            token: format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple()),
            id: format!("external-coordinator:{}:{}", name, Uuid::new_v4().simple()),
            targets,
            expires: now + LEASE,
        })
    }

    pub(super) fn token(&self) -> &str {
        &self.token
    }

    pub(super) fn session_id(&self) -> &str {
        &self.id
    }

    fn authorized(&self, token: &str, now: Instant) -> bool {
        if now >= self.expires || token.len() != self.token.len() {
            return false;
        }
        let diff = self
            .token
            .bytes()
            .zip(token.bytes())
            .fold(0u8, |acc, (a, b)| acc | (a ^ b));
        diff == 0
    }

    pub(super) fn permits(&self, source: &str, id: &str) -> bool {
        self.targets.iter().any(|(s, i)| s == source && i == id)
    }

    /// Produce a narrowly scoped operation for the host. Never pass through
    /// arbitrary caller metadata, session actions or model/permission choices.
    pub(super) fn authorize(
        &self,
        request: &Value,
        snapshot: &Value,
        now: Instant,
    ) -> Result<Value, String> {
        if !self.authorized(request["token"].as_str().unwrap_or_default(), now) {
            return Err("Coordinator grant missing, expired or invalid".into());
        }
        if snapshot["settings"]["agentMessages"] != true {
            return Err("Agent messaging is disabled".into());
        }
        let caller = json!({"client":CLIENT,"sessionId":self.id});
        let args = &request["arguments"];
        match request["name"].as_str() {
            Some("list_sessions") => {
                let sessions: Vec<_> = snapshot["sessions"].as_array().into_iter().flatten()
                    .filter(|s| s["parentId"].is_null() && s["archived"] != true)
                    .filter(|s| self.permits(s["source"].as_str().unwrap_or_default(), s["id"].as_str().unwrap_or_default()))
                    .map(|s| json!({"id":s["id"],"source":s["source"],"title":s["title"],"state":s["state"]}))
                    .collect();
                Ok(json!({"sessions":sessions}))
            }
            Some("send_message") => {
                let to = args["to"].as_str().ok_or("Specify a granted session")?;
                let text = args["text"]
                    .as_str()
                    .filter(|text| !text.trim().is_empty() && text.len() <= MAX_TEXT)
                    .ok_or("Message must contain 1 to 32768 bytes")?;
                // Require a unique, live root target, not an alias or archived session.
                let mut sessions = snapshot["sessions"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|s| s["id"] == to);
                let session = sessions.next().ok_or("Target session unavailable")?;
                if sessions.next().is_some()
                    || !session["parentId"].is_null()
                    || session["archived"] == true
                    || !self.permits(session["source"].as_str().unwrap_or_default(), to)
                {
                    return Err("Target session is not authorized".into());
                }
                // Scope retry identifiers to this grant. No collision with the
                // journal of a different caller is possible through this API.
                let request_id = args["request_id"]
                    .as_str()
                    .ok_or("request_id is required")?;
                let request_id =
                    Uuid::parse_str(request_id).map_err(|_| "request_id must be a UUID")?;
                Ok(
                    json!({"name":"send_message","caller":caller,"call":format!("{}:{}",self.id,request_id),
                    "arguments":{"to":to,"text":text,"delivery":"queue","require_reply":true,"expected_source":session["source"]}}),
                )
            }
            Some("get_message" | "get_replies") => {
                let id = args["id"]
                    .as_str()
                    .ok_or("Message receipt ID is required")?;
                Ok(
                    json!({"name":"get_message","caller":caller,"arguments":{"id":id,"again":args["again"]==true}}),
                )
            }
            _ => Err("Coordinator operation not permitted".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (Grant, Instant, Value) {
        let now = Instant::now();
        let grant = Grant::issue(
            "Test coordinator",
            vec![("claude".into(), "allowed".into())],
            now,
        )
        .unwrap();
        let snapshot = json!({"settings":{"agentMessages":true},"sessions":[
            {"id":"allowed","source":"claude","title":"Test","state":"idle"},
            {"id":"other","source":"codex","title":"Private","state":"idle"}
        ]});
        (grant, now, snapshot)
    }
    #[test]
    fn missing_expired_or_wrong_token_is_denied() {
        let (g, now, s) = fixture();
        for token in ["", "bad"] {
            assert!(g
                .authorize(&json!({"name":"list_sessions","token":token}), &s, now)
                .is_err());
        }
        assert!(g
            .authorize(
                &json!({"name":"list_sessions","token":g.token()}),
                &s,
                now + LEASE
            )
            .is_err());
    }
    #[test]
    fn new_grant_invalidates_the_old_token_and_name_is_validated() {
        let (g, now, s) = fixture();
        let targets = vec![("claude".into(), "allowed".into())];
        assert!(Grant::issue("bad]\nlabel", targets.clone(), now).is_err());
        let replacement = Grant::issue("Another coordinator", targets, now).unwrap();
        assert_ne!(g.session_id(), replacement.session_id());
        assert!(replacement
            .authorize(&json!({"name":"list_sessions","token":g.token()}), &s, now)
            .is_err());
    }
    #[test]
    fn custom_bridge_targets_are_denied() {
        let now = Instant::now();
        for (source, id) in [("custom-muse", "native"), ("claude", "custom-muse:native")] {
            assert!(Grant::issue("Test", vec![(source.into(), id.into())], now).is_err());
        }
    }
    #[test]
    fn list_only_granted_sessions() {
        let (g, now, s) = fixture();
        let result = g
            .authorize(&json!({"name":"list_sessions","token":g.token()}), &s, now)
            .unwrap();
        assert_eq!(result["sessions"].as_array().unwrap().len(), 1);
        assert_eq!(result["sessions"][0]["id"], "allowed");
    }
    #[test]
    fn sends_are_queued_and_identity_is_server_assigned() {
        let (g, now, s) = fixture();
        let result = g
            .authorize(
                &json!({"name":"send_message","token":g.token(),
            "caller":{"client":"codex","sessionId":"forged"},
            "arguments":{"to":"allowed","text":"test","request_id":Uuid::new_v4().to_string(),
                "delivery":"steer","model":"other","reply_to":"private"}}),
                &s,
                now,
            )
            .unwrap();
        assert_eq!(result["caller"]["client"], CLIENT);
        assert_eq!(result["caller"]["sessionId"], g.session_id());
        assert_eq!(result["arguments"]["delivery"], "queue");
        assert!(result["arguments"]["model"].is_null());
        assert!(result["arguments"]["reply_to"].is_null());
    }
    #[test]
    fn refuses_out_of_scope_or_disabled_operations() {
        let (g, now, mut s) = fixture();
        for name in ["start_session", "archive_session", "call_result", "approve"] {
            assert!(g
                .authorize(&json!({"name":name,"token":g.token()}), &s, now)
                .is_err());
        }
        let req = json!({"name":"send_message","token":g.token(),"arguments":{"to":"other","text":"test","request_id":Uuid::new_v4().to_string()}});
        assert!(g.authorize(&req, &s, now).is_err());
        s["settings"]["agentMessages"] = false.into();
        assert!(g
            .authorize(&json!({"name":"list_sessions","token":g.token()}), &s, now)
            .is_err());
    }
}
