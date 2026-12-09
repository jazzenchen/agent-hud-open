//! A JSON request a reader asks the host to make, and why one failed.
use super::Unread;
use crate::l10n::tr;
use serde_json::Value;
use std::time::Duration;

/// A request for a JSON document: GET, or POST with a JSON body.
pub struct HttpRequest<'a> {
    pub url: &'a str,
    /// Headers that carry credentials, such as `Authorization` and `Cookie`.
    /// The host marks them sensitive, so they never appear in logs or
    /// diagnostics.
    pub secrets: &'a [(&'a str, &'a str)],
    pub headers: &'a [(&'a str, &'a str)],
    /// Sent as JSON with POST; without one the request is a GET.
    pub body: Option<&'a Value>,
    pub timeout: Duration,
}

/// Why a JSON request failed. Bodies and credentials never become diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HttpFailure {
    /// A header value the HTTP layer refuses, such as one with control characters.
    BadHeader,
    /// No answer: offline, name lookup, TLS, a refused connection or the timeout.
    Unreachable,
    /// An answer with a status other than 2xx.
    Status(u16),
    /// 429: the service asks to slow down, for `retry_after` seconds when it
    /// said how long.
    Limited { retry_after: Option<u32> },
    /// A browser check (Cloudflare's challenge) in place of the data: a
    /// browser passes it, a plain request can't. It says nothing about the
    /// sign-in sent with the request.
    Challenged,
    /// The body could not be read.
    Unreadable,
    /// The body exceeded `MAX_BODY`; `size` is how long it was, when it
    /// could be counted to its end.
    TooLarge { size: Option<u64> },
    /// The body is not JSON.
    NotJson,
}
/// Open's ProviderHTTP reads at most 16 MB of a body.
pub const MAX_BODY: u64 = 16 * 1024 * 1024;
impl HttpFailure {
    /// The failure as Open's ProviderHTTP words it; the provider's section
    /// already names whose reading it is. A reader words `Unreachable` and
    /// `BadHeader` itself when it knows better what it asked.
    pub fn message(self) -> String {
        match self {
            HttpFailure::BadHeader => tr!("The credential cannot be used in a request"),
            HttpFailure::Unreachable => {
                tr!("The quota service could not be reached")
            }
            HttpFailure::Status(401 | 403) => {
                tr!("Existing sign-in expired or quota access is unavailable")
            }
            // Better than Open's bare status: a rate limit passes by itself.
            HttpFailure::Status(429) | HttpFailure::Limited { .. } => {
                tr!("The quota service is rate limiting requests; retrying later")
            }
            HttpFailure::Challenged => {
                tr!("The quota service asked for a browser check; retrying later")
            }
            HttpFailure::Status(code) => {
                tr!("Quota service returned HTTP {{code}}", code = code)
            }
            HttpFailure::Unreadable => tr!("The quota service's response could not be read"),
            HttpFailure::TooLarge { .. } => {
                tr!("The quota service's response exceeded the size limit")
            }
            HttpFailure::NotJson => tr!("The quota service returned an unsupported format"),
        }
    }
    /// The failure as a reading's `Unread`, with `message` as its reason. No
    /// answer, a server error, a rate limit or a browser check is transient;
    /// everything else is a plain failure. What a 401 or 403 means is the
    /// provider's to say, so it is never taken for a sign-out here.
    pub fn unread(self) -> Unread {
        self.unread_as(self.message())
    }
    /// `unread`, with the reader's own wording.
    pub fn unread_as(self, reason: String) -> Unread {
        match self {
            HttpFailure::Unreachable
            | HttpFailure::Unreadable
            | HttpFailure::Challenged
            | HttpFailure::Status(429 | 500..=599) => Unread::transient(reason),
            HttpFailure::Limited { retry_after } => Unread::Transient {
                reason,
                retry_after: retry_after.map(|seconds| Duration::from_secs(seconds.into())),
            },
            _ => Unread::Failed(reason),
        }
    }
}
