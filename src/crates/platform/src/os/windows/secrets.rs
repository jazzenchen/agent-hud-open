//! The GitHub CLI's existing generic Windows credential, after the Copilot
//! reader's consent gate. go-keyring stores UTF-8 bytes at `service:username`;
//! the empty-username slot is gh's active-token compatibility entry.
use agent_hud_agents::Answer;
use windows_sys::Win32::{
    Foundation::{GetLastError, ERROR_ACCESS_DENIED, ERROR_NOT_FOUND, ERROR_NO_SUCH_LOGON_SESSION},
    Security::Credentials::{CredFree, CredReadW, CREDENTIALW, CRED_TYPE_GENERIC},
};

const LIMIT: usize = 32 * 1024;

pub(crate) fn stored_secret(service: &str) -> Answer<String> {
    if service != "gh:github.com" {
        return Answer::Unsupported;
    }
    read_target(&format!("{service}:"))
}

struct Credential(*mut CREDENTIALW);
impl Drop for Credential {
    fn drop(&mut self) {
        unsafe { CredFree(self.0.cast()) };
    }
}

fn read_target(target: &str) -> Answer<String> {
    match read_blob(target) {
        Answer::Found(bytes) => String::from_utf8(bytes).map_or(Answer::Failed, Answer::Found),
        Answer::Missing => Answer::Missing,
        Answer::Denied => Answer::Denied,
        _ => Answer::Failed,
    }
}

/// The bytes of one generic credential, without their name or user.
fn read_blob(target: &str) -> Answer<Vec<u8>> {
    let target: Vec<_> = target.encode_utf16().chain([0]).collect();
    let mut credential = std::ptr::null_mut();
    if unsafe { CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut credential) } == 0 {
        return match unsafe { GetLastError() } {
            ERROR_NOT_FOUND => Answer::Missing,
            ERROR_ACCESS_DENIED | ERROR_NO_SUCH_LOGON_SESSION => Answer::Denied,
            _ => Answer::Failed,
        };
    }
    if credential.is_null() {
        return Answer::Failed;
    }
    let allocation = Credential(credential);
    let credential = unsafe { &*allocation.0 };
    if credential.CredentialBlobSize == 0 {
        return Answer::Found(Vec::new());
    }
    if credential.CredentialBlobSize as usize > LIMIT || credential.CredentialBlob.is_null() {
        return Answer::Failed;
    }
    Answer::Found(
        unsafe {
            std::slice::from_raw_parts(
                credential.CredentialBlob,
                credential.CredentialBlobSize as usize,
            )
        }
        .to_vec(),
    )
}

/// A stored password: UTF-16 where every other byte is zero, UTF-8 otherwise.
fn utf16_or_utf8(bytes: &[u8]) -> Answer<String> {
    let text = if bytes.len().is_multiple_of(2) && bytes.iter().skip(1).step_by(2).all(|&b| b == 0)
    {
        let units: Vec<u16> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect();
        String::from_utf16(&units).ok()
    } else {
        String::from_utf8(bytes.to_vec()).ok()
    };
    text.map_or(Answer::Failed, Answer::Found)
}

/// A desktop app's Chromium cookie: not decrypted on this host yet, so the
/// Claude desktop app's sign-in is not read here.
pub(crate) fn app_cookie(
    _app_data: &std::path::Path,
    _app: &str,
    _site: &str,
    _name: &str,
) -> Answer<String> {
    Answer::Unsupported
}

/// Opens Electron's `safeStorage.encryptString` (`v10` + 12-byte nonce +
/// AES-256-GCM ciphertext/tag) using the DPAPI key in `<app>/Local State`.
pub(crate) fn unseal_safe_storage(
    app_data: &std::path::Path,
    app: &str,
    encrypted: &[u8],
) -> Answer<String> {
    use agent_hud_agents::account::cipher::aes_256_gcm_open;
    use base64::{engine::general_purpose::STANDARD, Engine};
    use windows_sys::Win32::{
        Foundation::LocalFree,
        Security::Cryptography::{CryptUnprotectData, CRYPT_INTEGER_BLOB},
    };
    let Some(rest) = encrypted.strip_prefix(b"v10") else {
        return Answer::Failed;
    };
    if rest.len() < 28 {
        return Answer::Failed;
    }
    let folders: &[&str] = if app == "Qoder App" {
        &["com.qoder.app.stable", app]
    } else {
        std::slice::from_ref(&app)
    };
    let Some(text) = folders
        .iter()
        .find_map(|folder| std::fs::read_to_string(app_data.join(folder).join("Local State")).ok())
    else {
        return Answer::Missing;
    };
    let Ok(state) = serde_json::from_str::<serde_json::Value>(&text) else {
        return Answer::Failed;
    };
    let Some(encoded) = state["os_crypt"]["encrypted_key"].as_str() else {
        return Answer::Missing;
    };
    let Ok(raw) = STANDARD.decode(encoded.trim()) else {
        return Answer::Failed;
    };
    let Some(dpapi) = raw.strip_prefix(b"DPAPI") else {
        return Answer::Failed;
    };
    let input = CRYPT_INTEGER_BLOB {
        cbData: dpapi.len() as u32,
        pbData: dpapi.as_ptr().cast_mut(),
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    if unsafe {
        CryptUnprotectData(
            &input,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null(),
            0,
            &mut output,
        )
    } == 0
    {
        return Answer::Denied;
    }
    struct Guard(*mut u8);
    impl Drop for Guard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { LocalFree(self.0.cast()) };
            }
        }
    }
    let _guard = Guard(output.pbData);
    if output.cbData != 32 || output.pbData.is_null() {
        return Answer::Failed;
    }
    let key: [u8; 32] = unsafe { std::slice::from_raw_parts(output.pbData, 32) }
        .try_into()
        .unwrap();
    let nonce: &[u8; 12] = rest[..12].try_into().unwrap();
    aes_256_gcm_open(&key, nonce, b"", &rest[12..])
        .and_then(|plain| String::from_utf8(plain).ok())
        .map_or(Answer::Failed, Answer::Found)
}

/// ZCode's encryption key, which its `@napi-rs/keyring` (keyring-store's
/// Windows store) keeps as a generic credential named `<account>.<service>`,
/// with the password as UTF-16. Other apps' items are not read on this host
/// yet.
pub(crate) fn app_secret(service: &str, account: &str) -> Answer<String> {
    if service != "ZCode Credential Encryption" {
        return Answer::Unsupported;
    }
    match read_blob(&format!("{account}.{service}")) {
        Answer::Found(bytes) => utf16_or_utf8(&bytes),
        Answer::Missing => Answer::Missing,
        Answer::Denied => Answer::Denied,
        _ => Answer::Failed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::Security::Credentials::{
        CredDeleteW, CredWriteW, CRED_PERSIST_SESSION,
    };

    #[test]
    fn generic_credential_reads_only_the_named_fixture_as_utf8() {
        let unique = tempfile::tempdir().unwrap();
        let target = format!("agenthud-test:{}:", unique.path().display());
        let wide: Vec<_> = target.encode_utf16().chain([0]).collect();
        assert_eq!(read_target(&target), Answer::Missing);
        let mut bytes = "fixture-令牌".as_bytes().to_vec(); // l10n-ignore: test data
        let credential = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: wide.as_ptr().cast_mut(),
            Persist: CRED_PERSIST_SESSION,
            CredentialBlobSize: bytes.len() as u32,
            CredentialBlob: bytes.as_mut_ptr(),
            ..unsafe { std::mem::zeroed() }
        };
        assert_ne!(unsafe { CredWriteW(&credential, 0) }, 0);
        struct Cleanup(Vec<u16>);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                unsafe { CredDeleteW(self.0.as_ptr(), CRED_TYPE_GENERIC, 0) };
            }
        }
        let _cleanup = Cleanup(wide);
        assert_eq!(read_target(&target), Answer::Found("fixture-令牌".into())); // l10n-ignore: test data
        assert_eq!(stored_secret("unrelated-service"), Answer::Unsupported);
    }

    #[test]
    fn zcode_key_is_read_from_its_utf16_entry_only() {
        const SERVICE: &str = "ZCode Credential Encryption";
        let unique = tempfile::tempdir().unwrap();
        let account = format!("agenthud-test:{}", unique.path().display());
        let target = format!("{account}.{SERVICE}");
        let wide: Vec<_> = target.encode_utf16().chain([0]).collect();
        assert_eq!(app_secret(SERVICE, &account), Answer::Missing);
        // 32 bytes in base64url without padding: the form ZCode keeps its key in.
        let encoded = "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8"; // l10n-ignore: test data
        let mut bytes: Vec<_> = encoded.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let credential = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: wide.as_ptr().cast_mut(),
            Persist: CRED_PERSIST_SESSION,
            CredentialBlobSize: bytes.len() as u32,
            CredentialBlob: bytes.as_mut_ptr(),
            ..unsafe { std::mem::zeroed() }
        };
        assert_ne!(unsafe { CredWriteW(&credential, 0) }, 0);
        struct Cleanup(Vec<u16>);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                unsafe { CredDeleteW(self.0.as_ptr(), CRED_TYPE_GENERIC, 0) };
            }
        }
        let _cleanup = Cleanup(wide);
        assert_eq!(app_secret(SERVICE, &account), Answer::Found(encoded.into())); // l10n-ignore: test data
        assert_eq!(app_secret(SERVICE, "another-account"), Answer::Missing); // l10n-ignore: test data
        assert_eq!(
            app_secret("unrelated-service", &account),
            Answer::Unsupported
        );
    }
}
