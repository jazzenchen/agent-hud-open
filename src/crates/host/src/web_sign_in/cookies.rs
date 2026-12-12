//! Cookie filtering and `Cookie` header construction for web sign-in windows.
//!
//! wry's `cookies_for_url` on macOS `WKWebView` checks strict equality
//! (`cookie.domain() == url.domain()`), dropping parent-domain cookies such as
//! `.doubao.com` and `.teleai.com.cn`. Read `window.cookies()` first and match
//! against the target host per RFC 6265.

/// Returns whether a cookie's domain matches `host` per RFC 6265.
pub(super) fn cookie_matches_host(domain: Option<&str>, host: &str) -> bool {
    let Some(domain) = domain else {
        return false;
    };
    let domain = domain.trim().trim_start_matches('.').to_ascii_lowercase();
    let host = host.trim().to_ascii_lowercase();
    if domain.is_empty() || host.is_empty() {
        return false;
    }
    host == domain
        || (host.len() > domain.len()
            && host.ends_with(&domain)
            && host.as_bytes()[host.len() - domain.len() - 1] == b'.')
}

/// Formats cookies as an HTTP `Cookie` header value.
pub(super) fn header(cookies: &[tauri::webview::cookie::Cookie<'static>]) -> String {
    cookies
        .iter()
        .filter(|cookie| !cookie.name().is_empty())
        .map(|cookie| format!("{}={}", cookie.name(), cookie.value()))
        .collect::<Vec<_>>()
        .join("; ")
}

/// Reads cookies belonging to `host` (including parent domains) from the sign-in
/// window and joins them into a `Cookie` header.
pub(super) fn site_cookie_header(
    window: &tauri::WebviewWindow,
    site: &tauri::Url,
    host: &str,
) -> Option<String> {
    if let Ok(all) = window.cookies() {
        let matched: Vec<_> = all
            .into_iter()
            .filter(|cookie| cookie_matches_host(cookie.domain(), host))
            .collect();
        if !matched.is_empty() {
            return Some(header(&matched));
        }
    }
    window
        .cookies_for_url(site.clone())
        .ok()
        .map(|cookies| header(&cookies))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cookie_header_joins_each_cookie_once() {
        let cookies = vec![
            tauri::webview::cookie::Cookie::new("sid", "abc"),
            tauri::webview::cookie::Cookie::new("lang", "en"),
        ];
        assert_eq!(header(&cookies), "sid=abc; lang=en");
        assert_eq!(header(&[]), "");
    }

    #[test]
    fn parent_and_exact_domain_cookies_match_target_host() {
        assert!(cookie_matches_host(Some(".doubao.com"), "www.doubao.com"));
        assert!(cookie_matches_host(Some("doubao.com"), "www.doubao.com"));
        assert!(cookie_matches_host(
            Some("www.doubao.com"),
            "www.doubao.com"
        ));
        assert!(cookie_matches_host(
            Some(".teleai.com.cn"),
            "agent.teleai.com.cn"
        ));
        assert!(cookie_matches_host(
            Some("agent.teleai.com.cn"),
            "agent.teleai.com.cn"
        ));
        assert!(!cookie_matches_host(
            Some("evil-doubao.com"),
            "www.doubao.com"
        ));
        assert!(!cookie_matches_host(Some("other.com"), "www.doubao.com"));
        assert!(!cookie_matches_host(None, "www.doubao.com"));
    }
}
