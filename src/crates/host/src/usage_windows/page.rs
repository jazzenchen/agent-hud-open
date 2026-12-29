//! Allow only the provider-specific login and reading destinations.
//! Background views never follow sign-in challenges or open conversations.
use std::sync::atomic::{AtomicBool, AtomicUsize};

pub(super) struct Page {
    pub id: &'static str,
    pub name: &'static str,
    pub login: &'static str,
    pub reader: &'static str,
    pub home: &'static str,
    pub connecting: AtomicBool,
    pub ticket: AtomicUsize,
}

pub(super) static PAGES: [Page; 2] = [
    Page {
        id: "muse",
        name: "Meta Muse",
        login: "web-sign-in-muse-connect",
        reader: "web-sign-in-muse-background",
        home: "https://muse.ai/",
        connecting: AtomicBool::new(false),
        ticket: AtomicUsize::new(0),
    },
    Page {
        id: "gemini-web",
        name: "Gemini Web",
        login: "web-sign-in-gemini-web-connect",
        reader: "web-sign-in-gemini-web-background",
        home: "https://gemini.google.com/usage",
        connecting: AtomicBool::new(false),
        ticket: AtomicUsize::new(0),
    },
];

fn secure(url: &tauri::Url) -> bool {
    url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
}
impl Page {
    pub fn site(&self, url: &tauri::Url) -> bool {
        if !secure(url) {
            return false;
        }
        match (self.id, url.host_str()) {
            ("muse", Some("muse.ai")) => url.path() == "/",
            ("gemini-web", Some("gemini.google.com")) => {
                let path = url.path().strip_suffix('/').unwrap_or(url.path());
                path == "/usage"
                    || path
                        .strip_prefix("/u/")
                        .and_then(|s| s.strip_suffix("/usage"))
                        .is_some_and(|account| {
                            !account.is_empty() && account.bytes().all(|b| b.is_ascii_digit())
                        })
            }
            _ => false,
        }
    }
    pub fn login_url(&self, url: &tauri::Url) -> bool {
        if !secure(url) {
            return false;
        }
        match self.id {
            "gemini-web" => {
                self.site(url)
                    || matches!(
                        url.host_str(),
                        Some("accounts.google.com" | "consent.google.com")
                    )
            }
            "muse" => url.host_str().is_some_and(|s| {
                [
                    "muse.ai",
                    "meta.com",
                    "facebook.com",
                    "instagram.com",
                    "accounts.google.com",
                    "appleid.apple.com",
                    "account.apple.com",
                ]
                .iter()
                .any(|h| s == *h || s.ends_with(&format!(".{h}")))
            }),
            _ => false,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_selected_usage_page_is_read() {
        let [muse, gemini] = PAGES.each_ref();
        for p in &PAGES {
            assert!(p.site(&p.home.parse().unwrap()));
            assert!(crate::web_sign_in::foreign(p.reader) && crate::web_sign_in::foreign(p.login));
            assert!(crate::web_sign_in::foreign(&format!(
                "{}-popup-test",
                p.login
            )));
            for url in [
                "http://muse.ai/",
                "https://muse.ai.evil.test/",
                "https://other.test/",
                "https://example.com@muse.ai/",
                "https://muse.ai:7331/",
                "http://gemini.google.com/usage",
                "https://gemini.google.com.evil.test/usage",
                "https://gemini.google.com:83/usage",
                "https://accounts.google.com.example.net/",
                "https://gemini.google.com/app/chat",
                "https://gemini.google.com/u/x/usage",
            ] {
                let u = url.parse().unwrap();
                assert!(!p.site(&u) && !p.login_url(&u));
            }
        }
        let slot = "https://gemini.google.com/u/12/usage/".parse().unwrap();
        assert!(gemini.site(&slot) && !muse.site(&slot));
        assert!(!gemini.login_url(&muse.home.parse().unwrap()));
        assert!(!muse.site(&"https://muse.ai/conversations/123".parse().unwrap()));
        assert!(muse.login_url(&"https://auth.meta.com/".parse().unwrap()));
        assert!(!muse.site(&"https://auth.meta.com/".parse().unwrap()));
        let login = "https://accounts.google.com/".parse().unwrap();
        assert!(gemini.login_url(&login) && !gemini.site(&login));
    }
}
