//! Keep the tray, discovery and the restart copy on the same consent file.
use agent_hud_agents::{account::UsagePage, account_provider};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::Path,
};

pub(crate) fn granted(data: &Path, page: UsagePage) -> bool {
    if page.os != crate::os::OS {
        return false;
    }
    let path = data.join(page.consent_file);
    if !path.symlink_metadata().is_ok_and(|meta| meta.is_file()) {
        return false;
    }
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|f| f.take(2).read_to_end(&mut bytes))
        .is_ok()
        && bytes == UsagePage::GRANTED
}

/// A tray action. Only the selected reader may change its own marker.
pub fn set_page_consent(data: &Path, id: &str, enable: bool) -> io::Result<()> {
    let page = account_provider(id)
        .and_then(|provider| provider.usage_page)
        .filter(|page| page.os == crate::os::OS)
        .ok_or(io::ErrorKind::Unsupported)?;
    let path = data.join(page.consent_file);
    if !enable {
        return match fs::remove_file(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        };
    }
    let mut file = match File::create_new(&path) {
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists && granted(data, page) => return Ok(()),
        other => other?,
    };
    if let Err(e) = file.write_all(UsagePage::GRANTED) {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(e);
    }
    Ok(())
}
