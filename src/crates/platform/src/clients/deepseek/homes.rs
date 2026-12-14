//! The homes Harness runs in on this computer. The Harness app and command
//! line share one, `$DSH_HOME` or `~/.dsh`. Some desktop apps built on
//! Harness start it in a home of their own, through a `DSH_HOME` only that
//! process sees: what Agent HUD adds to `~/.dsh` alone never reaches them
//! (Open #266). So each block goes into every home that is here.
//!
//! A person may have copied a block into a profile's own patch, where it was
//! the only one such an app read. Harness loads both, so the copy comes out
//! when the home's own block goes in. Only a copy that still has Agent HUD's
//! marker lines is taken for one.
use super::patch::{items, with_newline, Block};
use std::path::{Path, PathBuf};

const PATCH: &str = "cordis.patch.yml";

/// The homes of the desktop apps that keep one of their own: DSH Desktop
/// (dataelement/dsh-desktop) in its app data folder, and the beta of the
/// other DSH Desktop (anywhere-labs/dsh-desktop), whose release uses `~/.dsh`.
fn of_desktops(home: &Path, app_data: &Path) -> [PathBuf; 2] {
    [
        app_data.join("dsh-desktop").join("harness"),
        home.join(".dsh-beta"),
    ]
}

/// Every home to write to: `main`, then each desktop app's that has run
/// (Harness has made its profiles there). `main` is left out only where it
/// is not there and another is.
pub(crate) fn all(main: &Path, home: &Path, app_data: &Path) -> Vec<PathBuf> {
    let mut homes = of_desktops(home, app_data)
        .into_iter()
        .filter(|other| other != main && other.join("profiles").is_dir())
        .collect::<Vec<_>>();
    if homes.is_empty() || main.is_dir() {
        homes.insert(0, main.to_path_buf());
    }
    homes
}

/// The home's own patch, which every profile in it reads.
pub(crate) fn patch_file(home: &Path) -> PathBuf {
    home.join(PATCH)
}

/// Runs `change` in every home, the later ones too when one fails. Returns
/// whether any changed, or the first error.
pub(crate) fn each(
    homes: &[PathBuf],
    mut change: impl FnMut(&Path) -> Result<bool, String>,
) -> Result<bool, String> {
    let mut changed = Ok(false);
    for home in homes {
        match (change(home), &mut changed) {
            (Ok(now), Ok(before)) => *before |= now,
            (Err(error), Ok(_)) => changed = Err(error),
            (_, Err(_)) => {}
        }
    }
    changed
}

/// The patches of the profiles in `home` that are there, with their text.
fn profiles(home: &Path) -> Vec<(PathBuf, String)> {
    let Ok(folders) = std::fs::read_dir(home.join("profiles")) else {
        return Vec::new();
    };
    let mut found = folders
        .flatten()
        .filter_map(|folder| {
            let file = folder.path().join(PATCH);
            let text = crate::hud_tools::read(&file).ok()??;
            Some((file, text))
        })
        .collect::<Vec<_>>();
    found.sort();
    found
}

impl Block {
    /// Whether a profile in `home` has a copy of this block.
    pub(crate) fn copied(&self, home: &Path) -> bool {
        profiles(home)
            .iter()
            .any(|(_, text)| self.current(text).is_some())
    }

    /// Whether `home` has a row of this kind, in its own patch or in a
    /// profile's, Agent HUD's or not.
    pub(crate) fn listed_in(&self, home: &Path) -> bool {
        let own = crate::hud_tools::read(&patch_file(home)).ok().flatten();
        self.listed(own.as_deref())
            || profiles(home)
                .iter()
                .any(|(_, text)| self.listed(Some(text)))
    }

    /// Puts `block` into `home`'s own patch (`Some`), or takes it out
    /// (`None`), and takes the copies out of its profiles. Returns whether a
    /// file changed. A home whose profile has a row of this kind with no
    /// markers is refused: it is not given a second one, nor is that one
    /// taken out.
    pub(crate) fn set(&self, home: &Path, block: Option<&str>) -> Result<bool, String> {
        let target = crate::hooks::settings_target(&patch_file(home))?;
        let original = crate::hud_tools::read(&target)?;
        let updated = self.edit(original.as_deref(), block)?;
        let ours = original.as_deref().and_then(|text| self.current(text));
        let mut copies = Vec::new();
        for (file, text) in profiles(home) {
            let (rest, found) = self
                .strip(&text)
                .map_err(|error| format!("{}: {error}", file.display()))?;
            if ours.is_none() && !found && self.listed(Some(&rest)) {
                return Err(format!("{}: {}", file.display(), self.by_hand));
            }
            if found {
                copies.push((file, still_a_list(rest)));
            }
        }
        // The copies go first: a running Harness reads each file as it
        // changes, and is never given the same row twice.
        for (file, rest) in &copies {
            let target = crate::hooks::settings_target(file)?;
            crate::hooks::write_settings(&target, Some(rest.as_bytes()))?;
        }
        if updated != original {
            crate::hooks::write_settings(&target, updated.as_deref().map(str::as_bytes))?;
        }
        Ok(updated != original || !copies.is_empty())
    }
}

/// `rest` as a patch Harness starts with: one that holds nothing is `[]`.
fn still_a_list(rest: String) -> String {
    if items(&rest).is_some() {
        rest
    } else {
        with_newline(rest) + "[]\n"
    }
}

#[cfg(test)]
mod tests;
