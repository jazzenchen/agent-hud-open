//! Native key stores sign TLS without exporting the private key. Only the
//! public certificate is copied into Rustls.
use super::*;
use std::{path::Path, sync::Arc};
#[derive(Clone)]
pub struct Identity {
    pub certificate: Vec<u8>,
    pub fingerprint: String,
    pub tls: Arc<rustls::ServerConfig>,
}
impl Identity {
    pub fn from_signer(
        certificate: Vec<u8>,
        key: Arc<dyn rustls::sign::SigningKey>,
    ) -> Result<Self> {
        use sha2::Digest;
        let fingerprint = format!("{:x}", sha2::Sha256::digest(&certificate));
        let certified = rustls::sign::CertifiedKey::new(
            vec![rustls::pki_types::CertificateDer::from(certificate.clone())],
            key,
        );
        let resolver = rustls::sign::SingleCertAndKey::from(certified);
        let tls = rustls::ServerConfig::builder_with_provider(Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .map_err(|_| "TLS protocol versions")?
        .with_no_client_auth()
        .with_cert_resolver(Arc::new(resolver));
        Ok(Self {
            certificate,
            fingerprint,
            tls: Arc::new(tls),
        })
    }
    /// The host's stored TLS identity for this device.
    pub fn load(device: &str, directory: &Path) -> Result<Self> {
        host::load(device, directory)
    }
}

#[cfg(any(test, feature = "fixtures", target_os = "macos", target_os = "windows"))]
mod certificate;

/// Use the native certificate format with an in-memory key for loopback clients.
#[cfg(any(test, feature = "fixtures"))]
pub fn test_identity() -> Identity {
    use ring::signature::{EcdsaKeyPair, KeyPair, ECDSA_P256_SHA256_ASN1_SIGNING};
    let random = ring::rand::SystemRandom::new();
    let algorithm = &ECDSA_P256_SHA256_ASN1_SIGNING;
    let document = EcdsaKeyPair::generate_pkcs8(algorithm, &random).unwrap();
    let pair = EcdsaKeyPair::from_pkcs8(algorithm, document.as_ref(), &random).unwrap();
    let certificate = certificate::certificate(pair.public_key().as_ref(), "fixture", |message| {
        Ok(pair.sign(&random, message).unwrap().as_ref().to_vec())
    })
    .unwrap();
    let key = rustls::crypto::ring::sign::any_ecdsa_type(&rustls::pki_types::PrivateKeyDer::Pkcs8(
        document.as_ref().to_vec().into(),
    ))
    .unwrap();
    Identity::from_signer(certificate, key).unwrap()
}

// Where the TLS identity's private key lives.
#[cfg(target_os = "macos")]
#[path = "identity/macos.rs"]
mod host;
#[cfg(target_os = "windows")]
#[path = "identity/windows.rs"]
mod host;
#[cfg(target_os = "linux")]
#[path = "identity/linux.rs"]
mod host;
