//! Separate account providers for Qoder (`qoder`), Qoder CN (`qoder-cn`),
//! and QoderWork (`qoder-work`). Each reads its own local credentials
//! (`auth.v1.dat` or `state.vscdb`) in read-only mode and queries
//! `/sash/api/v2/me/usage`, falling back to cached `creditUsage` or `WebSignIn`.
use crate::account::{
    account_id, Host, HttpFailure, HttpRequest, Provider, Reading, Unread, WebSession, WebSignIn,
    WebSite,
};
use crate::l10n::tr;
use std::time::Duration;

mod local;
mod parse;

use local::{read_local, LocalSpec, QoderLocal};
use parse::{
    finish_reading, is_enterprise_usage, parse, parse_organization_shared_usage, OrganizationQuota,
    Summary,
};

const GLOBAL_SITE: WebSite = WebSite {
    host: "qoder.com",
    name: "Qoder",
    sign_in: "https://qoder.com/account/usage",
};
const CHINA_SITE: WebSite = WebSite {
    host: "qoder.com.cn",
    name: "Qoder CN",
    sign_in: "https://qoder.com.cn/account/usage",
};

pub static WEB_GLOBAL: WebSignIn = WebSignIn {
    sites: &[GLOBAL_SITE],
};
pub static WEB_CHINA: WebSignIn = WebSignIn {
    sites: &[CHINA_SITE],
};

pub static QODER: Provider = Provider {
    // QoderWork spends the same qoder.com credits.
    work_sources: &["qoder", "qoder-work"],
    web: Some(&WEB_GLOBAL),
    ..Provider::new("qoder", read_qoder)
};

pub static QODER_CN: Provider = Provider {
    work_sources: &["qoder-cn"],
    web: Some(&WEB_CHINA),
    ..Provider::new("qoder-cn", read_qoder_cn)
};

pub static QODER_WORK: Provider = Provider {
    work_sources: &["qoder-work"],
    ..Provider::new("qoder-work", read_qoder_work)
};

const SPEC_QODER: LocalSpec = LocalSpec {
    provider: "qoder",
    label: "Qoder",
    china: false,
    dat_dirs: &["com.qoder.app.stable"],
    dat_apps: &["Qoder App", "Qoder"],
    vscdb_dirs: &["Qoder"],
    vscdb_apps: &["Qoder", "Qoder App"],
};
const SPEC_QODER_CN: LocalSpec = LocalSpec {
    provider: "qoder-cn",
    label: "Qoder CN",
    china: true,
    dat_dirs: &["com.qoder.cn.stable"],
    dat_apps: &["Qoder CN", "QoderCN", "Qoder App"],
    vscdb_dirs: &["QoderCN", "Qoder CN"],
    vscdb_apps: &["QoderCN", "Qoder CN", "Qoder"],
};
const SPEC_QODER_WORK: LocalSpec = LocalSpec {
    provider: "qoder-work",
    label: "QoderWork",
    china: false,
    dat_dirs: &["com.qoder.work.stable"],
    dat_apps: &["QoderWork", "Qoder Work"],
    vscdb_dirs: &["QoderWork"],
    vscdb_apps: &["QoderWork", "Qoder"],
};

pub fn read_qoder(host: &dyn Host) -> Result<Reading, Unread> {
    read_one(host, &SPEC_QODER, Some(&GLOBAL_SITE))
}

pub fn read_qoder_cn(host: &dyn Host) -> Result<Reading, Unread> {
    read_one(host, &SPEC_QODER_CN, Some(&CHINA_SITE))
}

pub fn read_qoder_work(host: &dyn Host) -> Result<Reading, Unread> {
    read_one(host, &SPEC_QODER_WORK, None)
}

enum LocalReadError {
    EnterpriseRedirect,
    Unread(Unread),
}

fn find_web_session(host: &dyn Host, spec: &LocalSpec, site: &WebSite) -> Option<WebSession> {
    host.web_session(spec.provider, site.host).or_else(|| {
        spec.china
            .then(|| host.web_session("qoder", site.host))
            .flatten()
    })
}

fn read_one(
    host: &dyn Host,
    spec: &LocalSpec,
    web_site: Option<&'static WebSite>,
) -> Result<Reading, Unread> {
    let mut local_failure = None;
    let mut enterprise_redirect = false;
    match read_local(host, spec) {
        Ok(Some(local)) => match fetch_local_reading(host, spec, &local) {
            Ok(reading) => return Ok(reading),
            Err(LocalReadError::EnterpriseRedirect) => enterprise_redirect = true,
            Err(LocalReadError::Unread(why)) => local_failure = Some(why),
        },
        Ok(None) => {}
        Err(why) => local_failure = Some(why),
    }
    if let Some(site) = web_site {
        if let Some(session) = find_web_session(host, spec, site) {
            return read_web(host, spec, site, &session, enterprise_redirect);
        }
        if enterprise_redirect {
            return Ok(Reading::empty(spec.provider));
        }
    } else if enterprise_redirect {
        return Err(format_err(spec.label));
    }
    if let Some(why) = local_failure {
        return Err(why);
    }
    Ok(Reading::empty(spec.provider))
}

fn fetch_local_reading(
    host: &dyn Host,
    spec: &LocalSpec,
    local: &QoderLocal,
) -> Result<Reading, LocalReadError> {
    let key = local
        .user_id
        .as_deref()
        .or(local.email.as_deref())
        .unwrap_or(spec.provider);
    let id = account_id(spec.provider, &[key]);
    let label = local
        .email
        .as_deref()
        .or(local.name.as_deref())
        .unwrap_or(spec.label);

    if let Some(token) = local.token.as_deref() {
        let endpoints = openapi_endpoints(spec, local);
        let bearer = format!("Bearer {token}");
        let mut last_err = None;
        for base in endpoints {
            match host.http_json(&HttpRequest {
                url: &format!("{base}/sash/api/v2/me/usage"),
                secrets: &[("Authorization", &bearer)],
                headers: &[("Accept", "application/json")],
                body: None,
                timeout: Duration::from_secs(15),
            }) {
                Ok(body) => {
                    if is_enterprise_usage(&body) {
                        return Err(LocalReadError::EnterpriseRedirect);
                    }
                    let summary = parse(&body)
                        .ok_or_else(|| LocalReadError::Unread(format_err(spec.label)))?;
                    let plan = summary.plan.clone().or_else(|| local.cached_plan.clone());
                    return Ok(finish_reading(
                        spec,
                        &id,
                        label,
                        &local.email,
                        plan,
                        "local",
                        summary,
                    ));
                }
                Err(HttpFailure::Status(401 | 403)) => {
                    last_err = Some(Unread::SignedOut(tr!(
                        "{{name}}'s saved sign-in has ended; sign in again in {{name}}.",
                        name = spec.label
                    )));
                }
                Err(other) => {
                    last_err = Some(other.unread());
                    break;
                }
            }
        }
        // A refused token is a sign-out and a failed call is that failure:
        // neither is hidden behind the client's cached usage, which is read
        // only when there is no token to ask with.
        if let Some(why) = last_err {
            return Err(LocalReadError::Unread(why));
        }
    }
    if let Some(cached) = local.cached_usage.as_ref().and_then(parse) {
        let plan = cached.plan.clone().or_else(|| local.cached_plan.clone());
        return Ok(finish_reading(
            spec,
            &id,
            label,
            &local.email,
            plan,
            "local",
            cached,
        ));
    }
    Err(LocalReadError::Unread(format_err(spec.label)))
}

fn openapi_endpoints(spec: &LocalSpec, local: &QoderLocal) -> Vec<String> {
    let source = local.login_source.as_deref().unwrap_or_default();
    if source.eq_ignore_ascii_case("dedicated_qodercn") {
        if let Some(url) = &local.dedicated_openapi {
            return vec![url.clone()];
        }
    }
    if spec.china || source.eq_ignore_ascii_case("qodercn") {
        return vec!["https://openapi.qoder.com.cn".into()];
    }
    if !source.is_empty() {
        return vec!["https://openapi.qoder.sh".into()];
    }
    vec![
        "https://openapi.qoder.sh".into(),
        "https://openapi.qoder.com.cn".into(),
    ]
}

fn web_http_err(site: &WebSite, failure: HttpFailure) -> Unread {
    match failure {
        HttpFailure::Status(401 | 403) => Unread::SignedOut(tr!(
            "{{site}}'s sign-in in Agent HUD has ended. Sign in again on the agent's page under Settings > Quota, or below its quota in the HUD panel.",
            site = site.name
        )),
        other => other.unread(),
    }
}

fn fetch_web_organization_shared_usage(
    host: &dyn Host,
    site: &WebSite,
    session: &WebSession,
) -> Result<Option<OrganizationQuota>, Unread> {
    let origin = format!("https://{}", site.host);
    let referer = format!("{origin}/account/usage");
    let body = match host.http_json(&HttpRequest {
        url: &format!("{origin}/api/v1/me/organization-shared-usages/big_model_credits"),
        secrets: &[("Cookie", &session.cookie)],
        headers: &[
            ("Accept", "application/json, text/plain, */*"),
            ("User-Agent", &session.user_agent),
            ("Origin", &origin),
            ("Referer", &referer),
            ("X-Requested-With", "XMLHttpRequest"),
        ],
        body: None,
        timeout: Duration::from_secs(15),
    }) {
        Ok(body) => body,
        // The main web request just succeeded with the same cookie, so 403/404
        // here means the account has no organization shared usage rather than
        // a sign-out or hard HTTP error.
        Err(HttpFailure::Status(403 | 404)) => return Ok(None),
        Err(failure) => return Err(web_http_err(site, failure)),
    };
    Ok(parse_organization_shared_usage(&body))
}

fn read_web(
    host: &dyn Host,
    spec: &LocalSpec,
    site: &WebSite,
    session: &WebSession,
    enterprise_redirect: bool,
) -> Result<Reading, Unread> {
    let origin = format!("https://{}", site.host);
    let referer = format!("{origin}/account/usage");
    let body = host
        .http_json(&HttpRequest {
            url: &format!("{origin}/api/v2/me/usages/big_model_credits"),
            secrets: &[("Cookie", &session.cookie)],
            headers: &[
                ("Accept", "application/json, text/plain, */*"),
                ("User-Agent", &session.user_agent),
                ("Origin", &origin),
                ("Referer", &referer),
                ("X-Requested-With", "XMLHttpRequest"),
            ],
            body: None,
            timeout: Duration::from_secs(15),
        })
        .map_err(|failure| web_http_err(site, failure))?;
    let mut summary = parse(&body);
    let has_personal = summary.as_ref().is_some_and(Summary::has_personal_credits);
    let has_organization = summary
        .as_ref()
        .is_some_and(|parsed| parsed.organization.is_some());
    let includes_shared = summary
        .as_ref()
        .is_some_and(|parsed| parsed.includes_shared);
    let needs_organization =
        !has_organization && !includes_shared && (enterprise_redirect || !has_personal);
    if needs_organization {
        match fetch_web_organization_shared_usage(host, site, session) {
            Ok(Some(quota)) => match &mut summary {
                Some(parsed) => parsed.organization = Some(quota),
                None => summary = Some(Summary::from_organization(quota)),
            },
            Ok(None) => {}
            Err(why) if !has_personal => return Err(why),
            Err(_) => {}
        }
    }
    let summary = summary.ok_or_else(|| format_err(spec.label))?;
    let id = account_id(spec.provider, &[site.host]);
    let plan = summary.plan.clone();
    Ok(finish_reading(
        spec, &id, site.name, &None, plan, "web", summary,
    ))
}

fn format_err(label: &str) -> Unread {
    Unread::from(tr!(
        "{{name}}'s credit usage has an unsupported format.",
        name = label
    ))
}

#[cfg(test)]
#[path = "account_tests.rs"]
mod tests;
