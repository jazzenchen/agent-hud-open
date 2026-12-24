//! A manager keeps its original session. Only the working directory handed to
//! the host on resume changes. A binding never grants ownership of a session.
use super::{antigravity_cascade_id, Failure, LocalClients, Provider, Result};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, LazyLock, Mutex, PoisonError, RwLock, Weak},
};

#[derive(Clone)]
enum Binding {
    Folder(PathBuf),
    Shared,
}

#[derive(Default)]
pub(super) struct ManagerFolders(RwLock<HashMap<(Provider, String), Binding>>);

/// A single, provisioned directory under `<home>/.agenthud/workspaces`.
/// Starts require the configured home. A resume rechecks the host's binding
/// in case one of these directories has since been replaced by a link.
pub(super) fn valid(folder: &Path, home: Option<&Path>) -> bool {
    let Some(base) = folder.ancestors().nth(3) else {
        return false;
    };
    folder.is_absolute()
        && home.is_none_or(|expected| expected == base)
        && folder.parent() == Some(base.join(".agenthud/workspaces").as_path())
        && folder.file_name().is_some()
        && folder
            .ancestors()
            .take(3)
            .all(|dir| dir.symlink_metadata().is_ok_and(|m| m.is_dir()))
}

// Native and Remote construct separate LocalClients for the same profile.
// Use the same boundary as the shared Claude session pool.
pub(super) fn for_channel(channel: &Path) -> Arc<ManagerFolders> {
    static PROFILES: LazyLock<Mutex<HashMap<PathBuf, Weak<ManagerFolders>>>> =
        LazyLock::new(Default::default);
    let mut profiles = PROFILES.lock().unwrap_or_else(PoisonError::into_inner);
    profiles.retain(|_, value| value.strong_count() > 0);
    if let Some(folders) = profiles.get(channel).and_then(Weak::upgrade) {
        return folders;
    }
    let folders = Arc::new(ManagerFolders::default());
    profiles.insert(channel.to_owned(), Arc::downgrade(&folders));
    folders
}

fn key(provider: Provider, session: &str) -> (Provider, String) {
    let id = match provider {
        Provider::Antigravity => antigravity_cascade_id(session),
        _ => session,
    };
    (provider, id.to_owned())
}

impl LocalClients {
    /// Replace the profile's complete set of manager working directories.
    /// Only sessions being resumed by Agent HUD consult these bindings.
    pub fn set_manager_folders(&self, folders: Vec<(Provider, String, PathBuf)>) {
        let mut next = HashMap::new();
        for (provider, session, folder) in folders {
            next.entry(key(provider, &session))
                .and_modify(|binding| *binding = Binding::Shared)
                .or_insert(Binding::Folder(folder));
        }
        *self
            .manager_folders
            .0
            .write()
            .unwrap_or_else(PoisonError::into_inner) = next;
    }
}

impl ManagerFolders {
    pub(super) fn get(&self, provider: Provider, session: &str) -> Result<Option<PathBuf>> {
        let binding = self
            .0
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key(provider, session))
            .cloned();
        match binding {
            None => Ok(None),
            Some(Binding::Shared) => Err(Failure::Unavailable(
                "Rebind the shared manager to a separate session for each workspace.".into(),
            )),
            Some(Binding::Folder(path)) if valid(&path, None) => Ok(Some(path)),
            Some(Binding::Folder(_)) => Err(Failure::Unavailable(
                "Manager working directory is unavailable".into(),
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::delivery::LocalClientPaths;

    #[test]
    fn manager_folders_are_scoped_to_one_profile_and_replaced_together() {
        let tmp = tempfile::tempdir().unwrap();
        let client = |profile: &str| {
            let root = tmp.path().join(profile);
            LocalClients::new(
                LocalClientPaths {
                    claude_channel: root.join("channel"),
                    codex_data: root.join("codex"),
                    receipts: root.join("receipts"),
                },
                vec![],
            )
            .unwrap()
        };
        let native = client("a");
        let remote = client("a");
        let other = client("b");
        let folder = tmp.path().join(".agenthud/workspaces/manager");
        crate::os::private_directory(&folder).unwrap();
        native.set_manager_folders(vec![(Provider::Codex, "id".into(), folder.clone())]);
        let read = |clients: &LocalClients| clients.manager_folders.get(Provider::Codex, "id");
        assert_eq!(read(&remote).unwrap(), Some(folder.clone()));
        assert!(read(&other).unwrap().is_none());
        assert!(remote
            .manager_folders
            .get(Provider::Claude, "id")
            .unwrap()
            .is_none());
        assert!(remote
            .manager_folders
            .get(Provider::Codex, "other")
            .unwrap()
            .is_none());
        std::fs::remove_dir(&folder).unwrap();
        assert!(read(&native).is_err());
        native.set_manager_folders(vec![
            (Provider::Antigravity, "id".into(), folder.clone()),
            (Provider::Antigravity, "antigravity:id".into(), folder),
        ]);
        assert!(read(&remote).unwrap().is_none());
        assert!(
            matches!(remote.manager_folders.get(Provider::Antigravity, "id"),
            Err(Failure::Unavailable(why)) if why.contains("shared manager"))
        );
        remote.set_manager_folders(vec![]);
        assert!(native
            .manager_folders
            .get(Provider::Antigravity, "id")
            .unwrap()
            .is_none());
    }
}

#[cfg(all(test, unix))]
mod unix {
    use super::*;
    #[test]
    fn a_replaced_workspace_parent_is_rejected_on_resume() {
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path().join(".agenthud/workspaces/manager");
        crate::os::private_directory(&folder).unwrap();
        let folders = ManagerFolders::default();
        folders
            .0
            .write()
            .unwrap()
            .insert(key(Provider::Codex, "id"), Binding::Folder(folder.clone()));
        assert_eq!(
            folders.get(Provider::Codex, "id").unwrap(),
            Some(folder.clone())
        );
        let parent = folder.parent().unwrap();
        let old = tmp.path().join("old");
        std::fs::rename(parent, &old).unwrap();
        std::os::unix::fs::symlink(old, parent).unwrap();
        assert!(folders.get(Provider::Codex, "id").is_err());
    }
}
