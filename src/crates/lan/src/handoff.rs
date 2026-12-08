//! The short pairing code: what a phone needs to fetch the full invitation
//! from this computer on its own network, and nothing more.
//!
//! `agenthud://pair?c=` and 22 bytes in base64url: a fresh 16-byte secret,
//! then this computer's IPv4 address and port. That is QR version 3 (29
//! modules) where the full invitation is version 20 (97). The secret gives
//! the hand-off's name (`id`) and its key; the phone asks for
//! `GET /v1/handoff/<id hex>` before it knows this computer's certificate,
//! so the invitation comes sealed (ChaCha20-Poly1305, the name as associated
//! data): no one else on the network can read or replace it. The phone then
//! checks that the certificate it was answered with is the one the
//! invitation names, and pairs as with the full code. A phone pairs on the
//! same network only: pairing hands it this computer's seats (owner
//! 2026-12-07), and it is told the Tailscale address and the relay once
//! paired.
use crate::Result;
use base64::Engine;
use ring::{aead, hkdf, rand::SecureRandom};
use std::net::Ipv4Addr;

const SALT: &[u8] = b"agenthud-pair-v1";
const SCHEME: &str = "agenthud://pair?c=";

/// The secret's two keys: the hand-off's name and the key that seals it.
pub fn derive(secret: &[u8; 16]) -> ([u8; 16], [u8; 32]) {
    let prk = hkdf::Salt::new(hkdf::HKDF_SHA256, SALT).extract(secret);
    let mut id = [0u8; 16];
    let mut key = [0u8; 32];
    for (info, out) in [
        (b"id".as_slice(), &mut id[..]),
        (b"key".as_slice(), &mut key[..]),
    ] {
        prk.expand(&[info], Bytes(out.len()))
            .and_then(|okm| okm.fill(out))
            .expect("HKDF output within limits");
    }
    (id, key)
}
struct Bytes(usize);
impl hkdf::KeyType for Bytes {
    fn len(&self) -> usize {
        self.0
    }
}

pub fn secret() -> Result<[u8; 16]> {
    let mut secret = [0u8; 16];
    ring::rand::SystemRandom::new()
        .fill(&mut secret)
        .map_err(|_| "OS secure random unavailable")?;
    Ok(secret)
}

/// The short link for `secret`, naming the address in `endpoint`
/// (`https://<IPv4>:<port>`); none when that address is no IPv4 address.
pub fn link(secret: &[u8; 16], endpoint: &str) -> Option<String> {
    let (host, port) = endpoint.strip_prefix("https://")?.rsplit_once(':')?;
    let ip: Ipv4Addr = host.parse().ok()?;
    let port: u16 = port.parse().ok()?;
    let mut bytes = secret.to_vec();
    bytes.extend(ip.octets());
    bytes.extend(port.to_be_bytes());
    Some(format!(
        "{SCHEME}{}",
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
    ))
}

/// What a short link carries: the secret and the address to ask at.
pub fn parse(link: &str) -> Option<([u8; 16], Ipv4Addr, u16)> {
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(link.strip_prefix(SCHEME)?)
        .ok()?;
    let bytes: [u8; 22] = bytes.try_into().ok()?;
    let secret = bytes[..16].try_into().ok()?;
    let ip = Ipv4Addr::new(bytes[16], bytes[17], bytes[18], bytes[19]);
    Some((secret, ip, u16::from_be_bytes([bytes[20], bytes[21]])))
}

/// `invitation` sealed for the phone that holds the secret: a 12-byte nonce,
/// then the ciphertext and its tag.
pub fn seal(id: &[u8; 16], key: &[u8; 32], invitation: &[u8]) -> Result<Vec<u8>> {
    let mut nonce = [0u8; 12];
    ring::rand::SystemRandom::new()
        .fill(&mut nonce)
        .map_err(|_| "OS secure random unavailable")?;
    let key = aead::LessSafeKey::new(
        aead::UnboundKey::new(&aead::CHACHA20_POLY1305, key).map_err(|_| "Hand-off key")?,
    );
    let mut sealed = invitation.to_vec();
    key.seal_in_place_append_tag(
        aead::Nonce::assume_unique_for_key(nonce),
        aead::Aad::from(id),
        &mut sealed,
    )
    .map_err(|_| "Hand-off sealing")?;
    Ok([nonce.as_slice(), &sealed].concat())
}

/// The invitation `sealed` holds, if it was sealed with `key` for `id`.
pub fn open(id: &[u8; 16], key: &[u8; 32], sealed: &[u8]) -> Option<Vec<u8>> {
    let (nonce, rest) = sealed.split_at_checked(12)?;
    let key = aead::LessSafeKey::new(aead::UnboundKey::new(&aead::CHACHA20_POLY1305, key).ok()?);
    let mut rest = rest.to_vec();
    let plain = key
        .open_in_place(
            aead::Nonce::try_assume_unique_for_key(nonce).ok()?,
            aead::Aad::from(id),
            &mut rest,
        )
        .ok()?;
    Some(plain.to_vec())
}

/// The one open hand-off: given out once, before it runs out.
pub(crate) struct Offer {
    id: [u8; 16],
    sealed: Vec<u8>,
    expires: i64,
}
impl Offer {
    pub(crate) fn new(id: [u8; 16], sealed: Vec<u8>, expires: i64) -> Self {
        Self {
            id,
            sealed,
            expires,
        }
    }
    /// Whether `name` (hex) names this hand-off and it is still open.
    pub(crate) fn answers(&self, name: &str, now: i64) -> bool {
        let hex: String = self.id.iter().map(|b| format!("{b:02x}")).collect();
        now < self.expires && crate::credentials::constant_eq(hex.as_bytes(), name.as_bytes())
    }
    pub(crate) fn into_sealed(self) -> Vec<u8> {
        self.sealed
    }
}
