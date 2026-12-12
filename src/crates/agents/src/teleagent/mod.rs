//! TeleAgent account points reader: obtains a session via Agent HUD's own
//! web sign-in window (`WebSignIn`). Local sessions remain read from the
//! plaintext SQLite database by `opencode::TELEAGENT`.
pub mod account;
