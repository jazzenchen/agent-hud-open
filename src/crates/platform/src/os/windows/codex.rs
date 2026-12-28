//! Windows Codex Desktop installation facts, shared by discovery and accounts.
//!
//! Official ChatGPT 26.1016.61520 app.asar, application-network-startup-BG13czUt.js:
//! Xe/He locate resources/codex.exe; rt relocates a Store runtime into
//! LOCALAPPDATA/OpenAI/Codex/bin/<first 16 SHA-256 hex digits> with these siblings.
//! The current user's package entry comes from its HKCU AppModel registry entry
//! and AppxManifest.xml, with no PowerShell or guessed WindowsApps scan.
//! Package name: learn.chatgpt.com/docs/enterprise/windows-deployment.
use super::{local_app, variable, Environment};
use sha2::{Digest, Sha256};
use std::{
    ffi::{OsStr, OsString},
    fs,
    io::Read,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock, PoisonError},
    time::{Duration, Instant, SystemTime},
};
use windows_sys::Win32::{
    Foundation::{ERROR_NO_MORE_ITEMS, ERROR_SUCCESS},
    System::Registry::{
        RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
        RRF_RT_REG_SZ,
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

fn locate(home: &Path, env: &Environment, registered: &[PathBuf]) -> Installation {
    let mut installed = false;
    let mut engines = Vec::new();
    let mut applications = Vec::new();
    let cache = local_app(home, env).join("OpenAI/Codex/bin");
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
    for directory in [
        local_app(home, env).join("Programs"),
        variable(env, "ProgramFiles").unwrap_or_else(|| PathBuf::from("C:/Program Files")),
    ] {
        for name in ["Codex", "ChatGPT"] {
            let app = directory.join(name);
            installed |= app.is_dir();
            let program = app.join(format!("{name}.exe"));
            if program.is_file() {
                applications.push(program);
            }
            let engine = app.join("resources/codex.exe");
            if engine.is_file() && !engines.contains(&engine) {
                engines.push(engine);
            }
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

/// Reads `<Application ... Executable="...">` paths from an `AppxManifest.xml`.
fn manifest_executables(manifest: &str) -> Vec<String> {
    manifest
        .match_indices("<Application")
        .filter_map(|(at, _)| {
            let tag = &manifest[at + "<Application".len()..];
            if !tag.starts_with(char::is_whitespace) {
                return None; // Skip `<Applications>`.
            }
            let tag = &tag[..tag.find('>')?];
            let executable = xml_attribute(tag, "Executable")?;
            (!executable.trim().is_empty()).then_some(executable)
        })
        .collect()
}

/// Reads an XML attribute value inside a start tag, in single or double quotes.
fn xml_attribute(tag: &str, name: &str) -> Option<String> {
    let mut rest = tag;
    while let Some(at) = rest.find(name) {
        let before = rest[..at].chars().next_back();
        let after = rest[at + name.len()..].trim_start();
        rest = &rest[at + name.len()..];
        if !before.is_some_and(char::is_whitespace) {
            continue;
        }
        let Some(value) = after.strip_prefix('=').map(str::trim_start) else {
            continue;
        };
        let quote = value.chars().next().filter(|c| *c == '"' || *c == '\'')?;
        let value = &value[1..];
        return Some(value[..value.find(quote)?].to_owned());
    }
    None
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
        for entry in manifest_executables(&manifest) {
            let relative = entry.trim().replace('/', "\\");
            let candidate = root.join(relative);
            if candidate.is_absolute() && candidate.is_file() && !found.contains(&candidate) {
                found.push(candidate);
            }
        }
    }
    found
}

fn read_registry_string(parent: HKEY, subkey: &str, value_name: &str) -> Option<String> {
    let subkey_w = wide_nul(subkey);
    let value_w = wide_nul(value_name);
    let mut buffer = vec![0u16; 4096];
    let mut bytes = (buffer.len() * 2) as u32;
    // SAFETY: `subkey_w` and `value_w` are NUL-terminated UTF-16 strings and
    // `buffer` holds `bytes` bytes for `RRF_RT_REG_SZ`.
    let status = unsafe {
        RegGetValueW(
            parent,
            subkey_w.as_ptr(),
            value_w.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let units = (bytes as usize / 2).min(buffer.len());
    let length = buffer[..units]
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(units);
    let text = OsString::from_wide(&buffer[..length])
        .to_string_lossy()
        .into_owned();
    (!text.is_empty()).then_some(text)
}

/// Reads the current user's registered `OpenAI.Codex` packages directly from
/// HKCU's AppModel repository without spawning PowerShell.
fn query_registered_applications() -> Vec<PathBuf> {
    let subkey_w = wide_nul(APPMODEL_PACKAGES_SUBKEY);
    let mut raw_key = std::ptr::null_mut();
    // SAFETY: `subkey_w` is NUL-terminated and `raw_key` receives the opened handle.
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey_w.as_ptr(),
            0,
            KEY_READ,
            &mut raw_key,
        )
    };
    if status != ERROR_SUCCESS || raw_key.is_null() {
        return Vec::new();
    }
    let packages_key = RegistryKey(raw_key);
    let mut packages = Vec::new();
    let mut index = 0u32;
    let mut name_buf = [0u16; 260];
    loop {
        let mut name_len = name_buf.len() as u32;
        // SAFETY: `packages_key.0` is an open registry key and `name_buf` has
        // `name_len` UTF-16 units available.
        let status = unsafe {
            RegEnumKeyExW(
                packages_key.0,
                index,
                name_buf.as_mut_ptr(),
                &mut name_len,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        if status == ERROR_NO_MORE_ITEMS {
            break;
        }
        index += 1;
        if status != ERROR_SUCCESS {
            continue;
        }
        let full_name = OsString::from_wide(&name_buf[..name_len as usize])
            .to_string_lossy()
            .into_owned();
        if parse_codex_package_version(&full_name).is_none() {
            continue;
        }
        if let Some(root) = read_registry_string(packages_key.0, &full_name, "PackageRootFolder") {
            packages.push((full_name, PathBuf::from(root)));
        }
    }
    applications_from_packages(&packages)
}

#[cfg(test)]
mod tests;
