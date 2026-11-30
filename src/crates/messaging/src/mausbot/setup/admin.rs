//! Temporary, explicitly approved access for installing the local HUD tools.
use super::super::api::{chat_only, LocalApi};
use super::*;

pub(super) struct Admin {
    pub(super) api: LocalApi,
    token: String,
}

impl Admin {
    pub(super) fn new(api: LocalApi, token: String) -> Self {
        Self { api, token }
    }

    pub(super) fn json(&self, method: Method, path: &str, body: Option<&Value>) -> Result<Value> {
        self.checked(self.request(method, path, body))?
            .json()
            .map_err(|_| "MausBot returned an invalid installation response".into())
    }

    pub(super) fn write(&self, method: Method, path: &str, body: Option<&Value>) -> Result<()> {
        self.checked(self.request(method, path, body)).map(|_| ())
    }

    fn request(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> reqwest::blocking::RequestBuilder {
        let request = self.api.request(method, path).bearer_auth(&self.token);
        match body {
            Some(body) => request.json(body),
            None => request,
        }
    }

    fn checked(
        &self,
        request: reqwest::blocking::RequestBuilder,
    ) -> Result<reqwest::blocking::Response> {
        let response = request
            .send()
            .map_err(|_| "The local MausBot did not confirm the installation request")?;
        match response.error_for_status_ref() {
            Ok(_) if response.status().is_success() => Ok(response),
            _ => Err(format!(
                "MausBot refused the installation request (HTTP {})",
                response.status().as_u16()
            )),
        }
    }

    pub(super) fn revoke(&self) -> bool {
        let _ = self
            .request(Method::POST, "api/auth/logout", Some(&json!({})))
            .send();
        self.request(Method::GET, "api/auth/session", None)
            .send()
            .is_ok_and(|response| response.status().as_u16() == 401)
    }

    pub(super) fn install(
        &self,
        data: &Path,
        exe: &Path,
        pairing: &mut Option<Pairing>,
    ) -> Result<()> {
        let mut record = Registration::prepare(data)?;
        let next = pairing.get_or_insert_with(|| Pairing {
            url: self.api.url.to_string(),
            session_token: String::new(),
            relay_key: Uuid::new_v4(),
            paused: false,
            shared_tools: false,
        });
        let minted = next.session_token.is_empty() || next.api()?.check_chat().is_err();
        if minted {
            next.session_token = self.chat_session()?;
        }
        let saved = next
            .api()?
            .check_chat()
            .and_then(|()| save(&pairing_path(data), next));
        if let Err(error) = saved {
            if minted {
                let _ = next.api()?.authenticated(Method::POST, "api/auth/logout");
            }
            return Err(error);
        }
        record.install(self, next, exe, data)?;
        next.shared_tools = true;
        save(&pairing_path(data), next)?;
        record.verified = true;
        record.save(data)
    }

    pub(super) fn chat_session(&self) -> Result<String> {
        let invite = self.json(
            Method::POST,
            "api/auth/pairing",
            Some(&json!({
                "label":"Agent HUD chat", "scopes":["client"], "ttlMs":60_000,
            })),
        )?;
        let code = invite["code"]
            .as_str()
            .ok_or("MausBot did not issue a chat pairing code")?;
        let answer = self
            .api
            .request(Method::POST, "api/auth/pair")
            .json(&json!({"code":code, "label":"Agent HUD chat"}))
            .send()
            .and_then(|response| response.error_for_status())
            .and_then(|response| response.json::<Value>());
        // The server may already have consumed it. Cancel any unused invitation.
        if let Some(invite_id) = invite["id"].as_str().filter(|value| id(value)) {
            let _ = self.write(
                Method::DELETE,
                &format!("api/auth/pairing/{invite_id}"),
                None,
            );
        }
        let answer = answer.map_err(|_| "Could not redeem the local MausBot chat pairing")?;
        let token = answer["token"]
            .as_str()
            .filter(|token| token.starts_with("omb_sess_"))
            .ok_or("MausBot did not issue a chat session")?;
        if !chat_only(&answer["session"]) {
            let _ = self
                .api
                .request(Method::POST, "api/auth/logout")
                .bearer_auth(token)
                .json(&json!({}))
                .send();
            return Err("MausBot returned unexpected permissions for the chat session".into());
        }
        Ok(token.to_owned())
    }
}
