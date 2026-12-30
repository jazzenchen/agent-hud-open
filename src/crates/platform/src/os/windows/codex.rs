//! Windows Codex Desktop installation facts, shared by discovery and accounts.
//!
//! Official ChatGPT 26.1016.61520 app.asar, application-network-startup-BG13czUt.js:
//! Xe/He locate resources/codex.exe; rt relocates a Store runtime into
//! LOCALAPPDATA/OpenAI/Codex/bin/<first 16 SHA-256 hex digits> with these siblings.
//! The current user's package entry comes from its HKCU AppModel registry entry
//! and AppxManifest.xml. If the AppModel store is inaccessible, retain the
//! existing bounded Get-AppxPackage query.
//! Package name: learn.chatgpt.com/docs/enterprise/windows-deployment.
mod launch;
pub(crate) use launch::launch_shared_codex_desktop;

use super::{local_app, variable, Environment};
use sha2::{Digest, Sha256};
use std::{
    ffi::{OsStr, OsString},
    fs,
    io::Read,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{mpsc, Mutex, OnceLock, PoisonError},
    time::{Duration, Instant, SystemTime},
};
use windows_sys::Win32::{
    Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_NO_MORE_ITEMS, ERROR_SUCCESS},
    Storage::Packaging::Appx::GetPackagePathByFullName,
    System::Registry::{
        RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
    },
};

const CACHE_FILES: [&str; 4] = [
    "codex.exe",
    "codex-code-mode-host.exe",
    "codex-windows-sandbox-setup.exe",
    "codex-command-runner.exe",
];

pub(super) struct Installation {
    pub installed: bool,
    pub engines: Vec<PathBuf>,
    /// The app's own programs, to start it: a running or shortcut copy
    /// first, then the Store package's, then the usual folders'.
    pub applications: Vec<PathBuf>,
}

pub(super) fn installation(home: &Path, env: &Environment) -> Installation {
    let mut found = locate(home, env, &registered_applications());
    // A copy anywhere else, found from its process or its shortcut, such as
    // one unpacked to D:\ChatGPT\app (VirPoe, agent-hud-open#34).
    if let Some(application) = super::apps::found_executable("com.openai.codex") {
        let engine = application.with_file_name("resources/codex.exe");
        if engine.is_file() && !found.engines.contains(&engine) {
            found.engines.push(engine);
        }
        found.applications.retain(|known| *known != application);
        found.applications.insert(0, application);
        found.installed = true;
    }
    found
}

fn runtime_cache(home: &Path, env: &Environment) -> PathBuf {
    local_app(home, env).join("OpenAI/Codex/bin")
}

/// The desktop executable and its bundled CLI at each standard install location.
fn desktop_candidates(home: &Path, env: &Environment) -> impl Iterator<Item = (PathBuf, PathBuf)> {
    [
        local_app(home, env).join("Programs"),
        variable(env, "ProgramFiles").unwrap_or_else(|| PathBuf::from("C:/Program Files")),
    ]
    .into_iter()
    .flat_map(|directory| {
        ["Codex", "ChatGPT"].map(|name| {
            let app = directory.join(name);
            (
                app.join(format!("{name}.exe")),
                app.join("resources/codex.exe"),
            )
        })
    })
}

fn locate(home: &Path, env: &Environment, registered: &[PathBuf]) -> Installation {
    let mut installed = false;
    let mut engines = Vec::new();
    let mut applications = Vec::new();
    let cache = runtime_cache(home, env);
    // Older Store builds relocate their runtime; app-contained-core builds
    // can use the package directly. Prefer the official copy of these exact
    // package binaries when present, before the bundled executable itself.
    for application in registered.iter().filter(|path| path.is_file()) {
        installed = true;
        applications.push(application.clone());
        if let Some(directory) = application.parent() {
            let resources = directory.join("resources");
            if cache.is_dir() {
                if let Some(hash) = runtime_hash(&resources) {
                    let copied = cache.join(hash);
                    if complete_runtime(&copied) {
                        engines.push(copied.join("codex.exe"));
                    }
                }
            }
            let engine = resources.join("codex.exe");
            if engine.is_file() {
                engines.push(engine);
            }
        }
    }
    for (program, engine) in desktop_candidates(home, env) {
        installed |= program.parent().is_some_and(Path::is_dir);
        if program.is_file() {
            applications.push(program);
        }
        if engine.is_file() && !engines.contains(&engine) {
            engines.push(engine);
        }
    }
    // rt writes .staging-<hash>-* first, then atomically renames a complete
    // runtime. Do not pick its staging directory or an incomplete copy.
    let mut cached = fs::read_dir(cache)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|entry| {
            entry.file_name().to_str().is_some_and(|name| {
                name.len() == 16 && name.bytes().all(|byte| byte.is_ascii_hexdigit())
            }) && complete_runtime(&entry.path())
        })
        .map(|entry| {
            let engine = entry.path().join("codex.exe");
            let modified = fs::metadata(&engine)
                .and_then(|file| file.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH);
            (modified, engine)
        })
        .collect::<Vec<_>>();
    cached.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    for (_, engine) in cached {
        if !engines.contains(&engine) {
            engines.push(engine);
        }
    }
    Installation {
        installed: installed || !engines.is_empty(),
        engines,
        applications,
    }
}

fn complete_runtime(directory: &Path) -> bool {
    CACHE_FILES.iter().all(|name| {
        fs::metadata(directory.join(name)).is_ok_and(|file| file.is_file() && file.len() > 0)
    })
}

/// OpenAI's rt/at hash: each executable name, NUL, its SHA-256 hex digest,
/// NUL, then the first 16 digits of the combined SHA-256. Registered package
/// paths are versioned; file stamps avoid rereading large binaries each poll.
fn runtime_hash(directory: &Path) -> Option<String> {
    struct Hashed {
        directory: PathBuf,
        stamps: Vec<(u64, SystemTime)>,
        hash: String,
    }
    static HASH: OnceLock<Mutex<Option<Hashed>>> = OnceLock::new();
    let stamps = CACHE_FILES
        .iter()
        .map(|name| {
            let file = fs::metadata(directory.join(name)).ok()?;
            (file.is_file() && file.len() > 0).then_some((file.len(), file.modified().ok()?))
        })
        .collect::<Option<Vec<_>>>()?;
    let mut cache = HASH
        .get_or_init(|| Mutex::new(None))
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    if let Some(found) = cache
        .as_ref()
        .filter(|found| found.directory == directory && found.stamps == stamps)
    {
        return Some(found.hash.clone());
    }
    let mut combined = Sha256::new();
    let mut bytes = [0; 64 * 1024];
    for name in CACHE_FILES {
        let mut file = fs::File::open(directory.join(name)).ok()?;
        let mut digest = Sha256::new();
        loop {
            let count = file.read(&mut bytes).ok()?;
            if count == 0 {
                break;
            }
            digest.update(&bytes[..count]);
        }
        combined.update(name.as_bytes());
        combined.update(b"\0");
        combined.update(format!("{:x}", digest.finalize()).as_bytes());
        combined.update(b"\0");
    }
    let hash = format!("{:x}", combined.finalize())[..16].to_owned();
    *cache = Some(Hashed {
        directory: directory.to_path_buf(),
        stamps,
        hash: hash.clone(),
    });
    Some(hash)
}

struct Registered {
    checked: Instant,
    applications: Vec<PathBuf>,
}
impl Registered {
    fn reusable(&self, now: Instant) -> bool {
        let lifetime = if self.applications.is_empty() {
            60
        } else {
            300
        };
        now.saturating_duration_since(self.checked) < Duration::from_secs(lifetime)
            && self.applications.iter().all(|path| path.is_file())
    }
}

fn registered_applications() -> Vec<PathBuf> {
    static CACHE: OnceLock<Mutex<Option<Registered>>> = OnceLock::new();
    let mut cache = CACHE
        .get_or_init(|| Mutex::new(None))
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let now = Instant::now();
    if let Some(found) = cache.as_ref().filter(|found| found.reusable(now)) {
        return found.applications.clone();
    }
    let applications = query_registered_applications();
    *cache = Some(Registered {
        checked: Instant::now(),
        applications: applications.clone(),
    });
    applications
}

const APPMODEL_PACKAGES_SUBKEY: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";
const CODEX_PACKAGE_PREFIX: &str = "openai.codex_";

struct RegistryKey(HKEY);

impl Drop for RegistryKey {
    fn drop(&mut self) {
        // SAFETY: `self.0` was opened by `RegOpenKeyExW` and is closed once on drop.
        unsafe { RegCloseKey(self.0) };
    }
}

fn wide_nul(text: &str) -> Vec<u16> {
    OsStr::new(text).encode_wide().chain(Some(0)).collect()
}

/// Parses the 4-part version from an `OpenAI.Codex_<major>.<minor>.<build>.<rev>_...`
/// package full name, matching `Get-AppxPackage -Name 'OpenAI.Codex'`.
fn parse_codex_package_version(full_name: &str) -> Option<[u64; 4]> {
    let rest = full_name
        .get(..CODEX_PACKAGE_PREFIX.len())
        .filter(|prefix| prefix.eq_ignore_ascii_case(CODEX_PACKAGE_PREFIX))
        .map(|_| &full_name[CODEX_PACKAGE_PREFIX.len()..])?;
    let version = rest.split('_').next()?;
    let mut parts = version.split('.').map(|part| part.parse::<u64>().ok());
    let parsed = [
        parts.next()??,
        parts.next()??,
        parts.next()??,
        parts.next()??,
    ];
    parts.next().is_none().then_some(parsed)
}

/// Resolves installed executables from `(package_full_name, install_root)` pairs
/// ordered by descending package version, skipping missing or non-absolute paths.
fn applications_from_packages(packages: &[(String, PathBuf)]) -> Vec<PathBuf> {
    let mut matched = packages
        .iter()
        .filter_map(|(full_name, root)| {
            Some((
                parse_codex_package_version(full_name)?,
                full_name.as_str(),
                root.as_path(),
            ))
        })
        .collect::<Vec<_>>();
    matched.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(a.1)));

    let mut found = Vec::new();
    for (_, _, root) in matched {
        let Ok(manifest) = fs::read_to_string(root.join("AppxManifest.xml")) else {
            continue;
        };
        let Some(entries) = super::apps::package_programs(super::apps::CODEX, &manifest) else {
            continue;
        };
        for relative in entries {
            let candidate = root.join(relative);
            if candidate.is_absolute() && candidate.is_file() && !found.contains(&candidate) {
                found.push(candidate);
            }
        }
    }
    found
}

/// Use the current user's registrations as names only. Windows resolves the
/// installed root, so a writable PackageRootFolder value never selects an exe.
fn package_root(name: &str) -> Option<PathBuf> {
    let name = wide_nul(name);
    let mut size = 0;
    // SAFETY: the name is terminated and the zero-capacity call requests the size.
    let result =
        unsafe { GetPackagePathByFullName(name.as_ptr(), &mut size, std::ptr::null_mut()) };
    if result != ERROR_INSUFFICIENT_BUFFER || size == 0 {
        return None;
    }
    let mut path = vec![0; size as usize];
    // SAFETY: path has the requested number of UTF-16 units, including the terminator.
    let result = unsafe { GetPackagePathByFullName(name.as_ptr(), &mut size, path.as_mut_ptr()) };
    if result != ERROR_SUCCESS {
        return None;
    }
    let units = path.get(..size as usize)?.strip_suffix(&[0])?;
    let root = PathBuf::from(OsString::from_wide(units));
    root.is_absolute().then_some(root)
}

fn query_registered_applications() -> Vec<PathBuf> {
    registered_desktops().unwrap_or_else(query_appx)
}

fn registered_desktops() -> Option<Vec<PathBuf>> {
    let subkey = wide_nul(APPMODEL_PACKAGES_SUBKEY);
    let mut handle = std::ptr::null_mut();
    // SAFETY: subkey is NUL-terminated and handle receives an owned key.
    let status =
        unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut handle) };
    if status != ERROR_SUCCESS || handle.is_null() {
        return None;
    }
    let key = RegistryKey(handle);
    let names = package_names(|index, name, len| {
        // SAFETY: key remains open during enumeration. The length is reset to
        // the capacity of the UTF-16 name buffer before each call.
        unsafe {
            RegEnumKeyExW(
                key.0,
                index,
                name.as_mut_ptr(),
                len,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        }
    })?;
    if names.is_empty() {
        return Some(Vec::new());
    }
    let packages = names
        .into_iter()
        .filter_map(|name| {
            let path = package_root(&name)?;
            Some((name, path))
        })
        .collect::<Vec<_>>();
    let apps = applications_from_packages(&packages);
    (!apps.is_empty()).then_some(apps)
}

/// End of enumeration is different from a failed read. On failure do not
/// retry indefinitely or publish a partial result under the cache lock.
fn package_names(mut next: impl FnMut(u32, &mut [u16], &mut u32) -> u32) -> Option<Vec<String>> {
    let mut names = Vec::new();
    let mut buffer = [0u16; 260];
    for index in 0..u32::MAX {
        let mut len = buffer.len() as u32;
        match next(index, &mut buffer, &mut len) {
            ERROR_NO_MORE_ITEMS => return Some(names),
            ERROR_SUCCESS => {
                let name = String::from_utf16_lossy(buffer.get(..len as usize)?);
                if parse_codex_package_version(&name).is_some() {
                    names.push(name);
                }
            }
            _ => return None,
        }
    }
    None
}

fn query_appx() -> Vec<PathBuf> {
    let Some(system) = std::env::var_os("SystemRoot") else {
        return Vec::new();
    };
    let mut command =
        Command::new(PathBuf::from(system).join("System32/WindowsPowerShell/v1.0/powershell.exe"));
    super::configure_command(&mut command);
    command
        .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command"])
        .arg(include_str!(
            "../../../scripts/windows/codex-installation.ps1"
        ))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let Ok(mut child) = super::spawn(&mut command) else {
        return Vec::new();
    };
    let stdout = child.stdout.take().unwrap();
    let (sender, receiver) = mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let result = stdout.take(64 * 1024 + 1).read_to_end(&mut bytes);
        let _ = sender.send((result, bytes));
    });
    let deadline = Instant::now() + Duration::from_secs(10);
    let success = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(10)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break false;
            }
        }
    };
    let Ok((Ok(_), bytes)) = receiver.recv_timeout(Duration::from_millis(100)) else {
        return Vec::new();
    };
    if !success || bytes.len() > 64 * 1024 {
        return Vec::new();
    }
    String::from_utf8_lossy(&bytes)
        .trim_start_matches('\u{feff}')
        .lines()
        .filter_map(|line| serde_json::from_str::<String>(line).ok())
        .map(PathBuf::from)
        .filter(|path| {
            path.is_absolute()
                && super::apps::names_application(super::apps::CODEX, path)
                && path.is_file()
        })
        .collect()
}

#[cfg(test)]
mod tests;
