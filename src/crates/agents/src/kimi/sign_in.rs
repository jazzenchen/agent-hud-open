//! Kimi Code's sign-in, which Kimi Code alone renews.
//!
//! Its access token lives 15 minutes. Each renewal replaces the refresh token
//! too, and Kimi later refuses the old one, so whoever renewed it apart from
//! Kimi Code would in time sign Kimi Code out. Agent HUD therefore sends no
//! refresh token and writes nothing. It has Kimi Code's own server read its
//! account, for which Kimi Code renews the sign-in first, under its own lock,
//! and then reads the file again.
use crate::account::{Host, Occasion};

/// Has Kimi Code renew its expired sign-in. A server the person runs is asked
/// at any reading; one is started only when the person asked for this one.
pub(crate) fn renew(host: &dyn Host) -> Result<(), String> {
    host.renew_sign_in(super::AGENT.id, host.occasion() == Occasion::Asked)
}
