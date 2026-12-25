//! Embedded Antigravity code-mode window stub on Windows.
//! Windows Gemini Desktop v1.29.x is an Electron wrapper of gemini.google.com
//! and does not embed a local Antigravity cascade WebView.
use crate::delivery::Failure;

pub(crate) fn current() -> Option<String> {
    None
}

pub(crate) fn send(_session: &str, _message: &str) -> Result<(), Failure> {
    Err(Failure::Unsupported(
        "Embedded Antigravity code-mode is not exposed in Gemini Desktop on Windows.".into(),
    ))
}
