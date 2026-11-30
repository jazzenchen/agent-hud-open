//! MausBot terminal login, with the verifier kept in the app.
use super::super::api::LocalApi;
use super::*;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use sha2::{Digest, Sha256};

pub(super) struct Login {
    pub(super) url: String,
    id: String,
    verifier: String,
    pub(super) code: String,
    pub(super) expires_at: i64,
    pub(super) interval_ms: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Challenge {
    id: String,
    code: String,
    expires_at: i64,
    interval_ms: u64,
}

pub(super) fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

pub(super) enum Poll {
    Waiting,
    Ended(&'static str),
    Granted { token: String, admin: bool },
}

impl Login {
    pub(super) fn begin(url: &str) -> Result<Self> {
        let api = LocalApi::new(url)?;
        let environment = api
            .request(Method::GET, ".well-known/openmausbot/environment")
            .send()
            .and_then(|response| response.error_for_status())
            .and_then(|response| response.json::<Value>())
            .map_err(|_| "MausBot did not answer at this local address")?;
        if !environment["environmentId"].is_string() {
            return Err("MausBot did not answer at this local address".into());
        }
        let verifier = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
        let hash = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        let result = api
            .request(Method::POST, "api/auth/cli-login")
            .json(&json!({"label":"Agent HUD (install HUD tools)","scope":"admin","verifierHash":hash}))
            .send()
            .map_err(|_| "Could not reach the local MausBot")?;
        match result.status().as_u16() {
            201 => {}
            429 => return Err("MausBot has pending login requests. Allow or deny them there, or wait for them to expire.".into()),
            404 => return Err("This MausBot version does not expose the terminal login card".into()),
            _ => return Err("MausBot refused to start the installation login request".into()),
        }
        let challenge = result
            .json::<Challenge>()
            .map_err(|_| "MausBot returned an invalid login challenge")?;
        if !(16..=64).contains(&challenge.id.len())
            || !id(&challenge.id)
            || challenge.expires_at <= now()
        {
            return Err("MausBot returned an invalid login challenge".into());
        }
        Ok(Self {
            url: api.url.to_string(),
            id: challenge.id,
            code: challenge.code,
            verifier,
            expires_at: challenge.expires_at,
            interval_ms: challenge.interval_ms.clamp(500, 5000),
        })
    }

    pub(super) fn check(&self) -> Result<Poll> {
        let api = LocalApi::new(&self.url)?;
        let path = format!("api/auth/cli-login/{}", self.id);
        let response = api
            .request(Method::POST, &path)
            .json(&json!({"verifier":self.verifier}))
            .send()
            .map_err(|_| "Could not check the MausBot login request")?;
        match response.status().as_u16() {
            202 => Ok(Poll::Waiting),
            403 => Ok(Poll::Ended("MausBot did not allow the login request")),
            404 => Ok(Poll::Ended(
                "The MausBot login request ended. Start a new connection.",
            )),
            200 => {
                let answer = response
                    .json::<Value>()
                    .map_err(|_| "MausBot returned an invalid login response")?;
                let token = answer["token"]
                    .as_str()
                    .filter(|token| token.starts_with("omb_sess_"));
                match token {
                    Some(token) => {
                        let scopes = answer["session"]["scopes"].as_array();
                        let admin = scopes.is_some_and(|scopes| {
                            scopes.len() == 2
                                && scopes.contains(&json!("admin"))
                                && scopes.contains(&json!("client"))
                        });
                        Ok(Poll::Granted {
                            token: token.into(),
                            admin,
                        })
                    }
                    None => Ok(Poll::Ended(
                        "MausBot did not return an installation session",
                    )),
                }
            }
            _ => Err("Could not check the MausBot login request".into()),
        }
    }
}
