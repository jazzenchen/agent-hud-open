//! Owns only the dedicated MausBot MCP registration. Ordinary HUD agents use their existing paths.
use super::*;
use sha2::{Digest, Sha256};

const SERVERS: &str = "api/mcp/servers";
const CONFLICT: &str = "The hud-mausbot entry in MausBot belongs to another HUD installation. Use that HUD data directory or review the existing entry in MausBot before retrying.";

#[derive(Deserialize, serde::Serialize)]
pub(super) struct Registration {
    owner: Uuid,
    pub(super) verified: bool,
}

impl Registration {
    pub(super) fn read(data: &Path) -> Result<Option<Self>> {
        match std::fs::read(Self::path(data)) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map(Some)
                .map_err(|_| "Invalid MausBot registration record".into()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err("Could not read the MausBot registration record".into()),
        }
    }

    pub(super) fn prepare(data: &Path) -> Result<Self> {
        if let Some(saved) = Self::read(data)? {
            return Ok(saved);
        }
        let record = Self {
            owner: Uuid::new_v4(),
            verified: false,
        };
        record.save(data)?;
        Ok(record)
    }

    pub(super) fn path(data: &Path) -> PathBuf {
        data.join("extensions/mausbot/registration.json")
    }

    pub(super) fn save(&self, data: &Path) -> Result<()> {
        delivery::atomic_json(&Self::path(data), self)
            .map_err(|_| "Could not save the MausBot registration record".into())
    }

    fn marker(&self) -> String {
        format!("--mausbot-install={}", self.owner)
    }

    fn owns(&self, server: &Value) -> bool {
        server["args"]
            .as_array()
            .is_some_and(|args| args.contains(&json!(self.marker())))
    }

    pub(super) fn server(&self, admin: &Admin, name: &str) -> Result<Option<Value>> {
        let found = find_server(&admin.json(Method::GET, SERVERS, None)?, name)?;
        match found {
            Some(server) if !self.owns(&server) => Err(CONFLICT.into()),
            other => Ok(other),
        }
    }

    pub(super) fn install(
        &self,
        admin: &Admin,
        paired: &Pairing,
        exe: &Path,
        data: &Path,
    ) -> Result<()> {
        let path = format!("{SERVERS}/{SHARED_SERVER}");
        let env = json!({
            "AGENTHUD_DATA_DIR":data,
            "AGENTHUD_MAUSBOT_RELAY_KEY":paired.relay_key,
            "AGENTHUD_MAUSBOT_SERVER":SHARED_SERVER,
        });
        let config = format!(
            "--mausbot-config={:x}",
            Sha256::digest(env.to_string().as_bytes())
        );
        let args = json!(["--mcp", "--client=mausbot", self.marker(), config]);
        let expected = |server: &Value| {
            server["bot"].is_null()
                && server["runsOn"].is_null()
                && server["command"] == json!(exe)
                && server["args"] == args
        };
        let existing = self.server(admin, SHARED_SERVER)?;
        if existing
            .as_ref()
            .is_some_and(|entry| !entry["bot"].is_null())
        {
            return Err("The shared HUD tools name is already in use by a MausBot bot".into());
        }
        let mut descriptor = json!({"command":exe,"args":args,"env":env});
        if let Some(entry) = existing {
            if !expected(&entry) {
                descriptor["runsOn"] = Value::Null;
                admin.write(Method::PUT, &path, Some(&descriptor))?;
            }
        } else {
            descriptor["name"] = json!(SHARED_SERVER);
            admin.write(Method::POST, SERVERS, Some(&descriptor))?;
        }
        let server = self
            .server(admin, SHARED_SERVER)?
            .filter(|server| expected(server))
            .ok_or("MausBot did not save the shared HUD tools")?;
        if server["enabled"] != true {
            admin.write(Method::PATCH, &path, Some(&json!({"enabled":true})))?;
        }
        if !self
            .server(admin, SHARED_SERVER)?
            .is_some_and(|server| expected(&server) && server["enabled"] == true)
        {
            return Err("MausBot did not enable the shared HUD tools".into());
        }

        Ok(())
    }
}

fn find_server(list: &Value, name: &str) -> Result<Option<Value>> {
    let rows = list["servers"]
        .as_array()
        .ok_or("MausBot returned an invalid tool list")?;
    Ok(rows.iter().find(|server| server["name"] == name).cloned())
}

#[cfg(test)]
#[path = "registry_tests.rs"]
mod tests;
