//! The paired desktop API used by OpenMausBot's own send_bot_message tool.
use super::*;
use reqwest::{
    blocking::{Client, RequestBuilder, Response},
    redirect::Policy,
    Method, Url,
};
use std::{net::IpAddr, time::Duration};

impl Pairing {
    pub(super) fn api(&self) -> Result<Api<'_>> {
        Ok(Api {
            local: LocalApi::new(&self.url)?,
            pairing: self,
        })
    }
}

pub(super) struct LocalApi {
    client: Client,
    pub(super) url: Url,
}

impl LocalApi {
    pub(super) fn new(address: &str) -> Result<Self> {
        Self::with_timeout(address, Duration::from_secs(10))
    }

    pub(super) fn with_timeout(address: &str, timeout: Duration) -> Result<Self> {
        let url = Url::parse(address.trim()).map_err(|_| "Invalid MausBot loopback URL")?;
        let local = url.host_str().is_some_and(|host| {
            host.trim_matches(['[', ']'])
                .parse::<IpAddr>()
                .is_ok_and(|ip| ip.is_loopback())
        });
        if !local
            || url.scheme() != "http"
            || !url.username().is_empty()
            || url.password().is_some()
            || url.path() != "/"
            || url.query().is_some()
            || url.fragment().is_some()
        {
            return Err("Use the local MausBot HTTP origin with a loopback IP".into());
        }
        let client = Client::builder()
            .no_proxy()
            .redirect(Policy::none())
            .timeout(timeout)
            .build()
            .map_err(|_| "Could not initialize the MausBot connection")?;
        Ok(Self { client, url })
    }

    pub(super) fn request(&self, method: Method, path: &str) -> RequestBuilder {
        self.client
            .request(method, self.url.join(path).expect("fixed MausBot API path"))
    }
}

pub(super) struct Api<'a> {
    local: LocalApi,
    pairing: &'a Pairing,
}

impl Api<'_> {
    pub(super) fn fleet(&self) -> Result<Value> {
        const UNAVAILABLE: &str = "Could not verify the task with the paired local MausBot";
        let response = self.authenticated(Method::GET, "api/bots?messages=0")?;
        if !response.status().is_success() {
            return Err(UNAVAILABLE.into());
        }
        response.json::<Value>().map_err(|_| UNAVAILABLE.into())
    }

    pub(super) fn bot(&self, bot: &str) -> Result<Value> {
        let answer = self.read(&format!("api/bots/{bot}?messages=0"))?;
        if answer["bot"]["id"] != bot {
            return Err("Could not verify the specified MausBot bot".into());
        }
        Ok(answer["bot"].clone())
    }

    pub(super) fn messages(&self, thread: &str) -> Result<Value> {
        self.read(&format!("api/threads/{thread}/messages?limit=200"))
    }

    pub(super) fn message_at(&self, thread: &str, message: &str) -> Result<Value> {
        self.read(&format!(
            "api/threads/{thread}/messages?around={message}&limit=1"
        ))
    }

    fn read(&self, path: &str) -> Result<Value> {
        self.authenticated(Method::GET, path)?
            .error_for_status()
            .and_then(|response| response.json())
            .map_err(|_| "Could not read the authorized MausBot conversation".into())
    }

    pub(super) fn authenticated(&self, method: Method, path: &str) -> Result<Response> {
        let write = method == Method::POST;
        let mut request = self
            .local
            .request(method, path)
            .bearer_auth(&self.pairing.session_token);
        if write {
            request = request.json(&json!({}));
        }
        request
            .send()
            .map_err(|_| "Could not reach the local MausBot".into())
    }

    pub(super) fn check_chat(&self) -> Result<()> {
        let response = self.authenticated(Method::GET, "api/auth/session")?;
        if !response.status().is_success() {
            return Err("MausBot did not accept the saved session".into());
        }
        let session = response
            .json::<Value>()
            .map_err(|_| "MausBot returned an invalid session")?;
        if session["kind"] == "session" && chat_only(&session) {
            Ok(())
        } else {
            Err(
                "The saved session is not chat-only. Disconnect and reconnect from this page."
                    .into(),
            )
        }
    }

    fn send_to(&self, bot: &str, task: &str, send_id: &str, text: &str) -> RequestBuilder {
        let path = format!("api/bots/{bot}/messages");
        self.local
            .request(Method::POST, &path)
            .bearer_auth(&self.pairing.session_token)
            .json(&json!({"text":text, "threadId":task, "sendId":send_id, "answer":"never"}))
    }
}

pub(super) fn chat_only(session: &Value) -> bool {
    session["scopes"] == json!(["client"])
}

pub(crate) struct Reply {
    pub pairing: PathBuf,
    pub session: String,
    pub send_id: String,
    pub text: String,
}

impl Reply {
    pub fn deliver(&self) -> (&'static str, Option<String>) {
        self.post().unwrap_or_else(|error| ("refused", Some(error)))
    }

    fn post(&self) -> Result<(&'static str, Option<String>)> {
        let pairing = Pairing::load(&self.pairing)?;
        if pairing.paused {
            return Err(DISABLED.into());
        }
        let api = pairing.api()?;
        let (bot, task) = pairing.route_identity(&self.session).ok_or(NO_ROUTE)?;
        api.check_chat()?;
        if !context::threads(&api.bot(bot)?).contains(task) {
            return Err(NO_ROUTE.into());
        }
        let uncertain = || {
            ("uncertain", Some(
            "MausBot did not confirm delivery. Retry with the same arguments to reuse its send ID.".into(),
        ))
        };
        let Ok(response) = api.send_to(bot, task, &self.send_id, &self.text).send() else {
            return Ok(uncertain());
        };
        let status = response.status();
        if status.is_client_error() {
            return Err(format!(
                "MausBot refused the message (HTTP {})",
                status.as_u16()
            ));
        }
        if status.is_success()
            && response
                .json::<Value>()
                .is_ok_and(|receipt| accepted(&receipt, task))
        {
            return Ok(("queued", None));
        }
        Ok(uncertain())
    }
}

fn accepted(receipt: &Value, task: &str) -> bool {
    receipt["threadId"].as_str().is_none_or(|id| id == task)
        && (receipt["queued"] == true || receipt["message"]["id"].is_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn callback_pins_the_original_task_and_uses_the_same_wire_id_on_retry() {
        let mut pairing = Pairing {
            url: "http://127.0.0.1:18080".into(),
            session_token: "test-session-token".into(),
            relay_key: uuid::Uuid::new_v4(),
            paused: false,
            shared_tools: false,
        };
        let api = pairing.api().unwrap();
        let reply = Reply {
            pairing: PathBuf::new(),
            session: "boss/original".into(),
            send_id: "hud-stable-callback-id".into(),
            text: "Result".into(),
        };
        for _ in 0..2 {
            let request = api
                .send_to("boss", "original", &reply.send_id, &reply.text)
                .build()
                .unwrap();
            assert_eq!(request.url().path(), "/api/bots/boss/messages");
            assert_eq!(
                request.headers()["authorization"],
                "Bearer test-session-token"
            );
            let body: Value =
                serde_json::from_slice(request.body().unwrap().as_bytes().unwrap()).unwrap();
            assert_eq!(
                body,
                json!({
                    "threadId":"original", "sendId":"hud-stable-callback-id", "text":"Result", "answer":"never",
                })
            );
        }
        assert!(accepted(
            &json!({"threadId":"original","queued":true}),
            "original"
        ));
        assert!(accepted(&json!({"message":{"id":"message-1"}}), "original"));
        assert!(!accepted(
            &json!({"threadId":"new-selection","queued":true}),
            "original"
        ));
        assert!(!accepted(&json!({"ok":true}), "original"));
        for url in [
            "https://example.org",
            "http://127.0.0.1@remote.invalid",
            "http://127.0.0.1/api",
        ] {
            pairing.url = url.into();
            assert!(pairing.api().is_err());
        }
    }
}
