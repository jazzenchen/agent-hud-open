//! The picture behind the app's windows, kept as a file beside `settings.json`.
//! Settings carry only a short name for it, so the shared settings snapshot and
//! the render key never hash or send the picture's bytes.
use super::*;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use sha2::{Digest, Sha256};

const PREFIX: &str = "data:image/jpeg;base64,";
/// The largest data URI the front end makes of a chosen picture.
const MAX_URI: usize = 256_000;
/// The largest decoded JPEG that can come from such a URI.
const MAX_BYTES: usize = 192_000;

impl AgentHudCore {
    /// Only names this module writes: `bg-` plus sixteen hex digits and `.jpg`.
    pub(crate) fn is_background_name(name: &str) -> bool {
        let Some(hex) = name
            .strip_prefix("bg-")
            .and_then(|rest| rest.strip_suffix(".jpg"))
        else {
            return false;
        };
        hex.len() == 16 && hex.bytes().all(|byte| byte.is_ascii_hexdigit())
    }

    fn background_path(&self, name: &str) -> Option<PathBuf> {
        if !Self::is_background_name(name) {
            return None;
        }
        Some(self.settings_path.parent()?.join(name))
    }

    /// Keeps the JPEG the front end made beside the settings file, and saves
    /// only its name in settings. Replacing it drops the file it replaces.
    pub(crate) fn set_background_image(&mut self, data_uri: &str) -> Result<(), String> {
        let encoded = data_uri
            .strip_prefix(PREFIX)
            .ok_or("The picture must be a JPEG the front end made")?;
        if data_uri.len() > MAX_URI {
            return Err("This picture is too large to keep.".into());
        }
        let bytes = STANDARD
            .decode(encoded)
            .map_err(|_| "The picture could not be read.".to_string())?;
        if bytes.is_empty() || bytes.len() > MAX_BYTES || !bytes.starts_with(&[0xff, 0xd8, 0xff]) {
            return Err("The picture could not be read.".into());
        }
        let digest = Sha256::digest(&bytes);
        let name = format!(
            "bg-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}.jpg",
            digest[0], digest[1], digest[2], digest[3], digest[4], digest[5], digest[6], digest[7]
        );
        let path = self
            .background_path(&name)
            .ok_or("Application data is not available")?;
        let previous = self.settings["appBackgroundImage"]
            .as_str()
            .unwrap_or("")
            .to_owned();
        let previous_path = self.background_path(&previous);
        let created = if path.exists() {
            false
        } else {
            let temp = path.with_extension("jpg.tmp");
            fs::write(&temp, &bytes)
                .map_err(|error| format!("This picture could not be kept: {error}"))?;
            if let Err(error) = fs::rename(&temp, &path) {
                let _ = fs::remove_file(&temp);
                return Err(format!("This picture could not be kept: {error}"));
            }
            true
        };
        if let Err(error) = self.apply_setting("appBackgroundImage", &json!(name)) {
            if created {
                let _ = fs::remove_file(&path);
            }
            return Err(error);
        }
        if let Some(old) = previous_path {
            if old != path {
                let _ = fs::remove_file(&old);
            }
        }
        Ok(())
    }

    /// Takes the picture away, from settings and from the data folder.
    pub(crate) fn clear_background_image(&mut self) -> Result<(), String> {
        let previous = self.settings["appBackgroundImage"]
            .as_str()
            .unwrap_or("")
            .to_owned();
        self.apply_setting("appBackgroundImage", &json!(null))?;
        if let Some(path) = self.background_path(&previous) {
            let _ = fs::remove_file(&path);
        }
        Ok(())
    }

    /// Reads the kept picture for the windows that draw it. The bytes stay in
    /// this answer and in the page's memory; they never enter settings.
    pub(crate) fn background_image(&self) -> Result<Value, String> {
        let name = self.settings["appBackgroundImage"].as_str().unwrap_or("");
        let Some(path) = self.background_path(name) else {
            return Ok(json!({"image": null}));
        };
        match fs::read(&path) {
            Ok(bytes) => Ok(json!({"image": format!("{PREFIX}{}", STANDARD.encode(bytes))})),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                Ok(json!({"image": null}))
            }
            Err(error) => Err(format!("This picture could not be read: {error}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jpeg(filler: u8) -> String {
        let mut bytes = vec![0xff, 0xd8, 0xff, 0xe0];
        bytes.extend(std::iter::repeat_n(filler, 128));
        bytes.extend([0xff, 0xd9]);
        format!("{PREFIX}{}", STANDARD.encode(bytes))
    }

    #[test]
    fn a_background_picture_is_a_file_and_a_short_reference() {
        let home = tempfile::tempdir().unwrap();
        let mut core = AgentHudCore::new(vec![], home.path().to_owned());
        assert_eq!(core.settings["appBackgroundImage"], json!(null));
        assert_eq!(core.background_image().unwrap()["image"], json!(null));
        let picture = jpeg(0x11);
        core.set_background_image(&picture).unwrap();
        let name = core.settings["appBackgroundImage"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(AgentHudCore::is_background_name(&name), "{name}");
        assert!(name.len() < 32);
        assert!(home.path().join(&name).exists());
        assert_eq!(core.background_image().unwrap()["image"], json!(picture));
        // The reference survives a restart, and the file comes back with it.
        let reopened = AgentHudCore::new(vec![], home.path().to_owned());
        assert_eq!(reopened.settings["appBackgroundImage"], json!(name));
        assert_eq!(
            reopened.background_image().unwrap()["image"],
            json!(picture)
        );
    }

    #[test]
    fn replacing_and_clearing_a_background_picture_leaves_no_old_file() {
        let home = tempfile::tempdir().unwrap();
        let mut core = AgentHudCore::new(vec![], home.path().to_owned());
        let first = jpeg(0x11);
        let second = jpeg(0x22);
        core.set_background_image(&first).unwrap();
        let first_name = core.settings["appBackgroundImage"]
            .as_str()
            .unwrap()
            .to_owned();
        core.set_background_image(&second).unwrap();
        let second_name = core.settings["appBackgroundImage"]
            .as_str()
            .unwrap()
            .to_owned();
        assert_ne!(first_name, second_name);
        assert!(!home.path().join(&first_name).exists());
        assert!(home.path().join(&second_name).exists());
        assert_eq!(core.background_image().unwrap()["image"], json!(second));
        core.clear_background_image().unwrap();
        assert_eq!(core.settings["appBackgroundImage"], json!(null));
        assert!(!home.path().join(&second_name).exists());
        assert_eq!(core.background_image().unwrap()["image"], json!(null));
        let reopened = AgentHudCore::new(vec![], home.path().to_owned());
        assert_eq!(reopened.settings["appBackgroundImage"], json!(null));
        assert_eq!(reopened.background_image().unwrap()["image"], json!(null));
    }

    #[test]
    fn the_snapshot_carries_a_short_name_and_never_the_picture() {
        let home = tempfile::tempdir().unwrap();
        let mut core = AgentHudCore::new(vec![], home.path().to_owned());
        let picture = jpeg(0x11);
        let snapshot = core
            .request("set_background_image", json!({"image": picture}))
            .unwrap();
        let name = snapshot["settings"]["appBackgroundImage"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(AgentHudCore::is_background_name(&name), "{name}");
        assert!(
            !snapshot
                .to_string()
                .contains(picture.strip_prefix(PREFIX).unwrap()),
            "the picture's bytes must stay out of the shared snapshot"
        );
        assert_eq!(
            core.request("background_image", json!({})).unwrap()["image"],
            json!(picture)
        );
        let cleared = core.request("clear_background_image", json!({})).unwrap();
        assert_eq!(cleared["settings"]["appBackgroundImage"], json!(null));
        assert_eq!(
            core.request("background_image", json!({})).unwrap()["image"],
            json!(null)
        );
    }

    #[test]
    fn settings_take_only_short_references_and_the_file_takes_only_jpegs() {
        let home = tempfile::tempdir().unwrap();
        let mut core = AgentHudCore::new(vec![], home.path().to_owned());
        let picture = jpeg(0x11);
        core.set_background_image(&picture).unwrap();
        let name = core.settings["appBackgroundImage"].clone();
        for invalid in [
            json!(picture),
            json!("data:text/html;base64,PHNjcmlwdD4="),
            json!("https://example.com/picture.jpg"),
            json!("/work/picture.jpg"),
            json!("bg-not-hex.jpg"),
            json!(""),
            json!(7),
            json!(true),
        ] {
            assert!(
                core.apply_setting("appBackgroundImage", &invalid).is_err(),
                "{invalid}"
            );
            assert_eq!(core.settings["appBackgroundImage"], name);
        }
        for invalid in [
            "data:image/png;base64,iVBORw0KGgo=",
            "data:image/jpeg;base64,not-base64",
            &format!("data:image/jpeg;base64,{}", STANDARD.encode(b"not a jpeg")),
            &format!("data:image/jpeg;base64,{}", "a".repeat(MAX_URI)),
        ] {
            assert!(core.set_background_image(invalid).is_err(), "{invalid}");
            assert_eq!(core.settings["appBackgroundImage"], name);
        }
    }
}
