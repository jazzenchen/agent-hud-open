//! The cookies a sign-in window holds for its site.
//!
//! On macOS, wry's `cookies_for_url` keeps a cookie only when
//! `cookie.domain()` equals the url's domain. A login cookie is often set
//! for a parent domain (`.trae.ai`, while the page is `www.trae.ai`). That
//! check drops it, so the window never sees a sign-in it already holds and
//! never closes. Read every cookie and keep the ones RFC 6265 would send to
//! the site. Where the full list cannot be read, `cookies_for_url` remains.

/// Whether a cookie set for `domain` is sent to `host` (RFC 6265).
///
/// A leading dot is the parent-domain form and is ignored. The host matches
/// the domain itself, or a subdomain of it: `www.trae.ai` matches `.trae.ai`,
/// and `nottrae.ai` does not match `trae.ai`. A domain of one label (`com`)
/// is not a parent, so a cookie cannot cover every host under a public suffix.
pub(super) fn cookie_matches_host(domain: Option<&str>, host: &str) -> bool {
    let Some(domain) = domain else {
        return false;
    };
    let domain = domain.trim().trim_start_matches('.').to_ascii_lowercase();
    let host = host.trim().to_ascii_lowercase();
    if domain.is_empty() || host.is_empty() {
        return false;
    }
    if host == domain {
        return true;
    }
    domain.contains('.')
        && host.len() > domain.len()
        && host.ends_with(&domain)
        && host.as_bytes()[host.len() - domain.len() - 1] == b'.'
}

/// The `Cookie` header of `cookies`, as a request to the site would send it.
pub(super) fn header(cookies: &[tauri::webview::cookie::Cookie<'static>]) -> String {
    cookies
        .iter()
        .filter(|cookie| !cookie.name().is_empty())
        .map(|cookie| format!("{}={}", cookie.name(), cookie.value()))
        .collect::<Vec<_>>()
        .join("; ")
}

/// The `Cookie` header the sign-in window would send to `host`.
///
/// Parent-domain cookies come from the window's whole store. The url's own
/// list is the fallback when that store cannot be read, or holds nothing
/// for the site yet.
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
    fn a_parent_domain_cookie_matches_the_site_and_its_subdomains() {
        assert!(cookie_matches_host(Some(".trae.ai"), "trae.ai"));
        assert!(cookie_matches_host(Some(".trae.ai"), "www.trae.ai"));
        assert!(cookie_matches_host(Some("trae.ai"), "www.trae.ai"));
        assert!(cookie_matches_host(Some("www.trae.ai"), "www.trae.ai"));
        assert!(cookie_matches_host(Some(".qoder.com.cn"), "qoder.com.cn"));
        assert!(cookie_matches_host(Some("TRAE.AI"), "www.trae.ai"));
    }

    #[test]
    fn a_cookie_does_not_match_another_site_or_a_public_suffix() {
        assert!(!cookie_matches_host(Some("www.trae.ai"), "trae.ai"));
        assert!(!cookie_matches_host(Some("www.trae.ai"), "api.trae.ai"));
        assert!(!cookie_matches_host(Some(".trae.ai"), "nottrae.ai"));
        assert!(!cookie_matches_host(Some("trae.ai"), "nottrae.ai"));
        assert!(!cookie_matches_host(Some(".com"), "trae.com"));
        assert!(!cookie_matches_host(Some("com"), "trae.com"));
        assert!(!cookie_matches_host(None, "trae.ai"));
        assert!(!cookie_matches_host(Some(""), "trae.ai"));
        assert!(!cookie_matches_host(Some(".trae.ai"), ""));
    }
}
