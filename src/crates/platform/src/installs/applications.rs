//! Where a client's desktop app or IDE is: the place set in Settings, or
//! the host's own places.
use super::{programs::same_path, Problem};
use crate::os::{self, Environment};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{PoisonError, RwLock},
};

/// The application places set in Settings, by client id.
static MANUAL_APPS: RwLock<BTreeMap<String, PathBuf>> = RwLock::new(BTreeMap::new());

/// Takes the application places saved in Settings (`applicationPaths`:
/// client id to where its desktop app or IDE is).
pub fn set_application_paths(saved: &serde_json::Value) {
    let manual = saved
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(client, path)| {
            let path = path.as_str().filter(|path| !path.is_empty())?;
            Some((client.clone(), PathBuf::from(path)))
        })
        .collect();
    *MANUAL_APPS.write().unwrap_or_else(PoisonError::into_inner) = manual;
}

/// What a lookup of a client's desktop app or IDE gave.
#[derive(Clone, Debug, Default)]
pub struct Application {
    pub found: bool,
    /// None where the host only says that it is installed (a Store package).
    pub path: Option<PathBuf>,
    pub looked: Vec<PathBuf>,
    /// The place set in Settings, a reminder about it, and what the lookup
    /// finds without it, as [`Programs`] has them.
    pub written: Option<PathBuf>,
    pub problem: Option<(Problem, String)>,
    pub elsewhere: Option<PathBuf>,
}

/// A client's desktop app or IDE, as everything here takes it: at the place
/// set in Settings for the client when there is one, and nowhere else then.
pub fn client_application(
    home: &Path,
    env: &Environment,
    client: &str,
    apps: &[&str],
    bundles: &[&str],
) -> Application {
    let manual = MANUAL_APPS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(client)
        .cloned();
    application_given(home, env, apps, bundles, manual.as_deref())
}

/// [`client_application`] with the place set in Settings stated.
pub fn application_given(
    home: &Path,
    env: &Environment,
    apps: &[&str],
    bundles: &[&str],
    manual: Option<&Path>,
) -> Application {
    let found = application(home, env, apps, bundles);
    let Some(manual) = manual else {
        return found;
    };
    let shown = manual.display();
    let problem = if !manual.is_absolute() {
        Some((
            Problem::NotFullPath,
            format!("{shown} is not a full path. Write the whole path to the application."),
        ))
    } else if !manual.exists() {
        Some((Problem::Missing, format!("{shown} does not exist.")))
    } else {
        None
    };
    let mut looked = vec![manual.to_path_buf()];
    looked.extend(found.looked);
    Application {
        found: problem.is_none(),
        path: Some(manual.to_path_buf()),
        looked,
        written: Some(manual.to_path_buf()),
        problem,
        elsewhere: found.path.filter(|path| !same_path(path, manual)),
    }
}

/// Whether one of a client's apps is installed, by name and then, where the
/// host has them, by bundle identifier.
pub fn application(home: &Path, env: &Environment, apps: &[&str], bundles: &[&str]) -> Application {
    let mut out = Application::default();
    for name in apps {
        let places = os::application_places(home, env, name);
        let here = places.iter().find(|place| place.exists()).cloned();
        out.looked.extend(places);
        if here.is_some() || os::application_installed(home, env, name) {
            out.found = true;
            out.path = here;
            return out;
        }
    }
    for id in bundles {
        if os::registered_bundle(id) {
            out.found = true;
            out.path = os::bundle_path(id);
            return out;
        }
    }
    out
}

/// The apps that are editors: an IDE is an end of its own.
pub(super) const IDES: [&str; 12] = [
    "Antigravity IDE",
    "Cursor",
    "Qoder",
    "Qoder CN",
    "QoderCN",
    "Trae",
    "TRAE",
    "Trae CN",
    "TRAE CN",
    "Windsurf",
    "CodeBuddy",
    "CodeBuddy CN",
];

/// A macOS application's version, from its `Info.plist` when that is text.
pub(super) fn application_version(app: &Path) -> Option<String> {
    let plist = app.join("Contents/Info.plist");
    if !std::fs::metadata(&plist).is_ok_and(|meta| meta.len() <= 1024 * 1024) {
        return None;
    }
    plist_version(&std::fs::read_to_string(plist).ok()?)
}

pub(super) fn plist_version(plist: &str) -> Option<String> {
    let (_, rest) = plist.split_once("<key>CFBundleShortVersionString</key>")?;
    let (_, rest) = rest.split_once("<string>")?;
    let (version, _) = rest.split_once("</string>")?;
    let version = version.trim();
    (!version.is_empty() && version.len() <= 64).then(|| version.to_owned())
}
