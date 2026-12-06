//! Pairing and grants: the pairing invitation, the signed-in account's own
//! connection, revoking the paired phones, and the connections those end.
use super::{addresses::with_alternates, LanServer};
use crate::{handoff, Record, Result};
use serde_json::{json, Value};
use std::{
    net::Shutdown,
    sync::{atomic::Ordering, PoisonError},
};

impl<R: Record + Send + 'static> LanServer<R> {
    pub fn revoke(&self) -> Result<()> {
        self.shared
            .credentials
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .revoke()?;
        self.disconnect();
        Ok(())
    }
    pub fn set_account(&self, account: Option<&str>) -> Result<Option<Value>> {
        let mut credentials = self
            .shared
            .credentials
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        credentials.invalidate_automatic();
        if let Some(account) = account {
            credentials.automatic_token(account)?;
        }
        drop(credentials);
        self.disconnect();
        Ok(self.local_connection())
    }
    pub fn local_connection(&self) -> Option<Value> {
        let endpoint = self
            .shared
            .endpoint
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let token = self
            .shared
            .credentials
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .automatic_credential()
            .map(str::to_owned);
        match (token, endpoint) {
            (Some(token), Some(endpoint)) => Some(with_alternates(
                json!({"endpoint":endpoint,"certificateSHA256":self.shared.identity.fingerprint,"token":token}),
                &self.shared,
            )),
            _ => None,
        }
    }
    /// A pairing invitation, replacing any earlier one: the full link and its
    /// QR code, which every phone app reads, and the short code
    /// (`crate::handoff`) that newer ones read and exchange on this network
    /// for the same link. They are one invitation: one token, five minutes,
    /// and whichever is used spends both. A phone pairs on this network only;
    /// neither names another way here.
    pub fn invitation(&self, now: i64) -> Result<Value> {
        use base64::Engine;
        if self.shared.stop.load(Ordering::Acquire) {
            return Err("Turn on local network sharing before pairing".into());
        }
        let endpoint = self
            .shared
            .endpoint
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
            .ok_or("No active local network address")?;
        let mut credentials = self
            .shared
            .credentials
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let (token, expires) = credentials.invite(now);
        let invitation = with_alternates(
            json!({"schemaVersion":1,"deviceID":self.shared.device,"deviceName":self.shared.name,"endpoint":endpoint,"certificateSHA256":self.shared.identity.fingerprint,"token":token,"expiresAtMs":expires}),
            &self.shared,
        );
        let uri = format!(
            "agenthud://pair?payload={}",
            base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(invitation.to_string())
        );
        let secret = handoff::secret()?;
        let short = match handoff::link(&secret, &endpoint) {
            Some(link) => {
                let (id, key) = handoff::derive(&secret);
                let sealed = handoff::seal(&id, &key, uri.as_bytes())?;
                credentials.offer(handoff::Offer::new(id, sealed, expires));
                json!({"uri":link,"image":picture(&link)?})
            }
            None => Value::Null,
        };
        drop(credentials);
        let image = picture(&uri)?;
        // What may keep a phone out here, said beside the code (Windows).
        let blocked = endpoint
            .strip_prefix("https://")
            .and_then(|at| at.rsplit_once(':'))
            .and_then(|(ip, port)| Some((ip.parse().ok()?, port.parse().ok()?)))
            .and_then(|(ip, port)| crate::os::blocked(ip, port));
        Ok(json!({"invitation":invitation,"uri":uri,"image":image,"short":short,"blocked":blocked}))
    }
    /// Whose credential `token` is, for a host that was handed it some other
    /// way than this listener.
    pub fn authorization(&self, token: &str) -> Option<crate::credentials::Authorization> {
        self.shared
            .credentials
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .authorization(token)
    }
    fn disconnect(&self) {
        self.shared.generation.fetch_add(1, Ordering::AcqRel);
        self.shared.signal.bump();
        self.shared
            .streams
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        for peer in self
            .shared
            .peers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .values_mut()
        {
            peer.online = false;
        }
        for socket in self
            .shared
            .sockets
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .values()
        {
            let _ = socket.shutdown(Shutdown::Both);
        }
    }
}

/// What became of a pairing request.
pub(super) enum Paired {
    /// The answer `POST /v1/pair` gives, and the client's own new credential.
    Done(Value, String),
    /// The invitation was used, replaced or has run out.
    Spent,
    /// This computer has no address to answer with just now; the invitation
    /// is spent all the same.
    NoAddress,
}
/// Pairs `client` with the invitation `token`.
pub(super) fn pair<R>(
    shared: &super::Shared<R>,
    token: &str,
    client: &str,
    now: i64,
) -> Result<Paired> {
    let token = shared
        .credentials
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .pair(token, client, now)?;
    let Some(token) = token else {
        return Ok(Paired::Spent);
    };
    let endpoint = shared
        .endpoint
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    let Some(endpoint) = endpoint else {
        return Ok(Paired::NoAddress);
    };
    let body = with_alternates(
        json!({"deviceID":shared.device,"deviceName":shared.name,"endpoint":endpoint,"certificateSHA256":shared.identity.fingerprint,"token":token}),
        shared,
    );
    Ok(Paired::Done(body, token))
}

/// The pairing QR code for `link`. It is drawn on a screen, never printed, so
/// the lowest error correction (L, 7%) is enough and makes the code the
/// fewest modules across, each the largest at a given size: the full link is
/// about 750 characters, version 19 or 20 (93 or 97 modules) at L against 24
/// (113) at M; the short one is version 3 (29). Links are base64url, which
/// only byte mode holds, so `QrCode` picks it. The picture keeps the
/// four-module white margin a camera needs.
pub(super) fn code(link: &str) -> Result<qrcode::QrCode> {
    Ok(
        qrcode::QrCode::with_error_correction_level(link.as_bytes(), qrcode::EcLevel::L)
            .map_err(|_| "Pairing QR is too large")?,
    )
}
fn picture(link: &str) -> Result<String> {
    use base64::Engine;
    let svg = code(link)?
        .render::<qrcode::render::svg::Color>()
        .module_dimensions(4, 4)
        .quiet_zone(true)
        .build();
    Ok(format!(
        "data:image/svg+xml;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(svg)
    ))
}
