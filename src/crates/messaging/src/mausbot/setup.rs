//! Local setup for the shared MausBot relay.
use super::{api::LocalApi, *};
use admin::Admin;
use login::{now, Login, Poll};
use registry::Registration;
use reqwest::Method;
use uuid::Uuid;

mod admin;
mod login;
mod registry;

const DEFAULT_URL: &str = "http://127.0.0.1:8799";

#[derive(Deserialize)]
#[serde(
    tag = "action",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum SetupRequest {
    Status,
    Discover { url: String },
    Install { url: String },
    RetryRevoke,
    SetPaused { paused: bool },
    Check,
    Cancel,
    Disconnect,
}

#[derive(Default)]
pub struct Setup {
    pending: Option<Login>,
    revoke: Option<Admin>,
}

impl Setup {
    pub fn handle(&mut self, data: &Path, exe: &Path, request: SetupRequest) -> Result<Value> {
        let path = pairing_path(data);
        let mut pairing = Pairing::read(&path)?;
        let mut registration = Registration::read(data)?;
        let expired = self
            .pending
            .take_if(|login| login.expires_at <= now())
            .is_some();
        match request {
            SetupRequest::Status => {}
            SetupRequest::Discover { url } => {
                let api = LocalApi::new(&url)?;
                let response = api
                    .request(Method::GET, "api/bots?messages=0")
                    .send()
                    .and_then(|response| response.error_for_status())
                    .and_then(|response| response.json::<Value>())
                    .map_err(|_| "Could not discover bots from the local MausBot")?;
                if !response["bots"].is_array() {
                    return Err("MausBot returned an invalid bot list".into());
                }
                return Ok(Value::Null);
            }
            SetupRequest::Install { url } => {
                if self.revoke.is_some() {
                    return Err(
                        "Revoke the previous installation permission before retrying".into(),
                    );
                }
                if self.pending.is_none() {
                    let url = LocalApi::new(&url)?.url;
                    if pairing.as_ref().is_some_and(|saved| {
                        LocalApi::new(&saved.url).is_ok_and(|api| api.url != url)
                    }) {
                        return Err("Use the connected MausBot address, or disconnect first".into());
                    }
                    delivery::private_dir(
                        path.parent().expect("fixed MausBot settings directory"),
                    )
                    .map_err(|_| "Agent HUD could not secure the MausBot settings folder. Check the owner and permissions of extensions/mausbot in the HUD data directory and keep any existing files.")?;
                    self.pending = Some(Login::begin(url.as_str())?);
                }
            }
            SetupRequest::Check => {
                if expired {
                    return Err(
                        "The MausBot login request expired. Start the installation again.".into(),
                    );
                }
                if let Some(login) = self.pending.as_ref() {
                    let local = LocalApi::new(&login.url)?;
                    match login.check()? {
                        Poll::Waiting => {}
                        Poll::Ended(reason) => {
                            self.pending = None;
                            return Err(reason.into());
                        }
                        Poll::Granted { token, admin } => {
                            self.pending = None;
                            let access = Admin::new(local, token);
                            let result = if admin {
                                access.install(data, exe, &mut pairing)
                            } else {
                                Err(
                                    "MausBot did not grant the requested installation permission"
                                        .into(),
                                )
                            };
                            if !access.revoke() {
                                self.revoke = Some(access);
                                const WARNING: &str = "MausBot did not confirm revocation of the temporary administrator session. Retry revocation here or revoke it in MausBot Devices.";
                                return Err(match result {
                                    Ok(()) => WARNING.into(),
                                    Err(error) => format!("{error}\n{WARNING}"),
                                });
                            }
                            result?;
                            registration = Registration::read(data)?;
                        }
                    }
                }
            }
            SetupRequest::RetryRevoke => {
                if let Some(access) = self.revoke.take() {
                    if !access.revoke() {
                        self.revoke = Some(access);
                        return Err("MausBot did not confirm revocation. Revoke the Agent HUD installation session in MausBot Devices.".into());
                    }
                }
            }
            SetupRequest::Cancel => {
                self.pending = None;
                return Ok(self.view(
                    pairing.as_ref(),
                    registration.as_ref(),
                    Some("If the login card is still open in MausBot, deny it or let it expire."),
                ));
            }
            SetupRequest::SetPaused { paused } => {
                let connected = pairing.as_mut().ok_or(UNPAIRED)?;
                connected.paused = paused;
                save(&path, connected)?;
            }
            SetupRequest::Disconnect => {
                self.pending = None;
                if let Some(connected) = pairing.take() {
                    if let Some(record) = registration.as_mut() {
                        record.verified = false;
                        record.save(data)?;
                    }
                    std::fs::remove_file(&path)
                        .map_err(|_| "Could not remove the local MausBot connection")?;
                    let ended = connected
                        .api()
                        .and_then(|api| api.authenticated(Method::POST, "api/auth/logout"))
                        .is_ok_and(|response| {
                            response.status().is_success() || response.status().as_u16() == 401
                        });
                    if !ended {
                        return Ok(self.view(None, registration.as_ref(), Some("Disconnected from HUD. Revoke its session in MausBot Devices if it is still listed.")));
                    }
                }
            }
        }
        Ok(self.view(pairing.as_ref(), registration.as_ref(), None))
    }

    fn view(
        &self,
        pairing: Option<&Pairing>,
        registration: Option<&Registration>,
        notice: Option<&str>,
    ) -> Value {
        let mut problem = None;
        let status = pairing.map(|paired| {
            let fleet = paired.api().and_then(|api| {
                api.check_chat()?;
                api.fleet()
            });
            problem = fleet.as_ref().err().cloned();
            let bots = fleet
                .as_ref()
                .ok()
                .and_then(|fleet| fleet["bots"].as_array());
            json!({
                "url": paired.url, "paused": paired.paused, "online": bots.is_some(),
            })
        });
        json!({
            "url": pairing.map(|paired| paired.url.as_str())
                .or_else(|| self.pending.as_ref().map(|login| login.url.as_str())).unwrap_or(DEFAULT_URL),
            "connection": status,
            "toolsRegistered": pairing.is_some_and(|pairing| pairing.shared_tools)
                && registration.is_some_and(|record| record.verified),
            "revokePending": self.revoke.is_some(),
            "challenge": self.pending.as_ref().map(|login| json!({
                "code":login.code, "expiresAt":login.expires_at, "intervalMs":login.interval_ms,
            })),
            "notice": notice.or(problem.as_deref()),
        })
    }
}

fn save(path: &Path, pairing: &Pairing) -> Result<()> {
    delivery::atomic_json(path, pairing)
        .map_err(|_| "Could not save the local MausBot connection".into())
}

#[cfg(test)]
mod tests;
