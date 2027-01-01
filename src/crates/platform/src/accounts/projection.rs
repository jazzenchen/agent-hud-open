//! What the app shows from the readings: quotas, balances and accounts,
//! stale or left out by their age, and each provider's status.
use super::{credentials, date_ms, status, web, AccountService, WINDOW_RETENTION_MS};
use agent_hud_agents as agents;
use agent_hud_core::{l10n::tr, AccountProjection};
use agents::account::Provider;
use serde_json::{json, Value};
use std::sync::PoisonError;

impl AccountService {
    pub fn projection(&self) -> AccountProjection {
        let state = self
            .shared
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let mut result = AccountProjection::default();
        let now = chrono::Utc::now().timestamp_millis();
        // Every provider the app knows, whatever this service reads.
        for &facts in agents::ACCOUNTS {
            let provider = facts.id;
            if !state.enabled.contains(provider) {
                continue;
            }
            let Some(entry) = state.entries.get(provider) else {
                let mut status = if super::schedule::waits_for_refresh(facts, &state) {
                    json!({"status":"unavailable","checkedAt":null,"notice":tr!("No quota or balance read yet")})
                } else {
                    json!({"status":"loading","checkedAt":null,"notice":tr!("Reading account usage")})
                };
                // A manual source can be selected before the first read.
                status["quotaSources"] = json!(self.quota_sources(facts, &[]));
                // The sign-in must be reachable even on a manual refresh schedule.
                if facts.live_web_only {
                    status["webSignIn"] = json!(web::status(&self.context, facts));
                }
                result.providers.insert(provider.into(), status);
                continue;
            };
            let mut quotas: Vec<Value> = entry
                .reading
                .quotas
                .iter()
                .filter(|row| !expired_report(facts, row, "observedAt", now))
                .cloned()
                .map(|mut row| {
                    row["windowKind"] =
                        json!(agents::account::window_kind::WindowKind::of_row(&row).as_str());
                    if row["observedAt"].is_null() {
                        row["observedAt"] = json!(entry.checked_at);
                    }
                    if row["accountId"].is_null() {
                        if let Some(account) = entry.reading.account.as_ref() {
                            row["accountId"] = account["id"].clone();
                        }
                    }
                    if entry.failed
                        || stale_report(facts, &row, "observedAt", now, &state.paces)
                        || row["resetAt"]
                            .as_str()
                            .and_then(date_ms)
                            .is_some_and(|at| at <= now)
                    {
                        row["status"] = json!("stale");
                    }
                    row
                })
                .collect();
            // The first reset ages the entire external observation, just
            // as it does when the file is first read.
            let local = agents::account::ways::local_only(
                facts,
                entry
                    .reading
                    .account
                    .as_ref()
                    .and_then(|account| account["readFrom"]["id"].as_str()),
            );
            let local_stale = local && quotas.iter().any(|row| row["status"] == "stale");
            if local_stale {
                for row in &mut quotas {
                    row["status"] = json!("stale");
                }
            }
            let mut accounts: Vec<Value> = Vec::new();
            result
                .billing
                .extend(entry.reading.billing.iter().cloned().map(|mut row| {
                    if row["accountId"].is_null() {
                        if let Some(account) = entry.reading.account.as_ref() {
                            row["accountId"] = account["id"].clone();
                        }
                    }
                    if entry.failed {
                        row["notice"] = json!(entry.notice);
                    }
                    row
                }));
            // Whether every account shown is a client's own report gone
            // stale (`Reported::stale_notice`); None while none is shown.
            let mut all_stale_reports = None;
            for account in entry
                .reading
                .account
                .iter()
                .chain(&entry.reading.additional_accounts)
            {
                if expired_report(facts, account, "checkedAt", now) {
                    continue;
                }
                // A failed read keeps the last reading; why stands under the
                // account it failed for, as a signed-out Claude Code asks to
                // be signed in again.
                let failure = entry.notice.as_ref().filter(|_| entry.failed).filter(|_| {
                    entry
                        .reading
                        .account
                        .as_ref()
                        .is_some_and(|read| std::ptr::eq(read, account))
                });
                let mut account = account.clone();
                if account["checkedAt"].is_null() {
                    account["checkedAt"] = json!(entry.checked_at);
                }
                account["stale"] = json!(
                    entry.failed
                        || local_stale
                        || account["stale"] == true
                        || stale_report(facts, &account, "checkedAt", now, &state.paces)
                );
                // An old report, not a failed read (that says why itself).
                let stale_report = facts.reported.filter(|reported| {
                    !entry.failed
                        && account["stale"] == true
                        && account["source"] == reported.source
                });
                if let Some(notice) = failure {
                    account["notice"] = json!(notice);
                } else if let Some(reported) = stale_report.filter(|_| account["notice"].is_null())
                {
                    // Under the account, where the panel shows it.
                    account["notice"] = json!((reported.stale_notice)());
                }
                let stale_report = stale_report.is_some();
                all_stale_reports = Some(all_stale_reports.unwrap_or(true) && stale_report);
                accounts.push(account);
            }
            self.together(facts, &mut accounts, &mut quotas);
            let has_visible_quota = !quotas.is_empty();
            result.quotas.append(&mut quotas);
            result.accounts.append(&mut accounts);
            result
                .session_records
                .extend(entry.reading.session_records.iter().cloned());
            result
                .services
                .extend(entry.reading.services.iter().cloned());
            let ready = if local {
                has_visible_quota && !local_stale
            } else {
                !entry.reading.quotas.is_empty() || !entry.reading.billing.is_empty()
            };
            // Old numbers shown as if nothing were wrong say where new ones
            // come from (Open #233).
            let notice = entry.notice.clone().or_else(|| {
                if local && !has_visible_quota {
                    return Some(agents::claude::external_quota::unavailable_notice());
                }
                if local_stale {
                    return Some(agents::claude::external_quota::stale_notice());
                }
                facts
                    .reported
                    .filter(|_| all_stale_reports == Some(true))
                    .map(|reported| (reported.stale_notice)())
            });
            // A failure shows with its kind, so what the agent's own state
            // is (signed out) stays apart from what only missed an answer.
            let last = entry.failure.as_ref();
            let failure = last.filter(|_| entry.failed).map(|error| error.kind());
            let failing_since = entry
                .failing_since
                .filter(|_| entry.failed)
                .and_then(chrono::DateTime::from_timestamp_millis)
                .map(|at| at.to_rfc3339());
            // What the vendor's status page says, while a component this
            // provider depends on is not operational.
            let service = facts.status.and_then(|page| {
                let read = state.pages.get(page.url)?;
                status::service(page, read.summary.as_ref()?, read.checked_at.as_deref()?)
            });
            // Where the user may sign in for this quota, and where they have;
            // the other clients that spend it show the same.
            let web_sign_in = web::status(&self.context, facts);
            if let Some(status) = &web_sign_in {
                for &source in facts.sources().iter().filter(|s| **s != facts.id) {
                    result.providers.entry(source.into()).or_insert_with(|| {
                        json!({"status":"unavailable","checkedAt":null,"notice":null,"webSignIn":status})
                    });
                }
            }
            // `unreviewedHooks`: Agent HUD's hooks the agent skips until the
            // user allows them in the agent itself, as its last good reading said.
            // Do not advertise the last successful attempt as still reading
            // after its observation has aged out. Keep actual failure reasons.
            let tried = if local && !ready && !entry.failed {
                &[][..]
            } else {
                &entry.reading.tried
            };
            let quota_sources = self.quota_sources(facts, tried);
            let mut status = json!({"quotaSources":quota_sources,"quotaAccounts":self.accounts_mode(facts),"status":if entry.failed {"error"}else if ready {"ready"}else{"unavailable"},"checkedAt":entry.checked_at,"notice":notice,"failure":failure,"failingSince":failing_since,"service":service,"webSignIn":web_sign_in,"unreviewedHooks":entry.reading.unreviewed_hooks});
            if let Some(error) = last.filter(|_| !entry.failed) {
                status["transientNotice"] = json!(error.reason());
            }
            result
                .providers
                .insert(entry.reading.provider.into(), status);
        }
        // Trust decisions are usable even without an account or a quota.
        if let Some(status) = result.providers.get_mut(agents::codex::AGENT.id) {
            if let Some(events) = self
                .context
                .hook_reviews
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .events()
            {
                status["unreviewedHooks"] = json!(events);
            }
        }
        for metadata in credentials::status(&self.context)["providers"]
            .as_array()
            .into_iter()
            .flatten()
        {
            if let Some(provider) = metadata["provider"].as_str() {
                let entry=result.providers.entry(provider.into()).or_insert_with(||json!({"status":"unavailable","checkedAt":null,"notice":tr!("API credentials can be configured in Agent HUD")}));
                entry["configurableFields"] = metadata["configurableFields"].clone();
                entry["configured"] = metadata["configured"].clone();
            }
        }
        // What the person asked to read that is not read yet.
        result.asking = state
            .asked
            .iter()
            .filter(|provider| state.enabled.contains(provider.as_str()))
            .cloned()
            .chain(state.asking.map(str::to_owned))
            .collect();
        result.asking.sort();
        result
    }
}

impl AccountService {
    /// The provider's ways as Settings shows them (`ways::status`).
    fn quota_sources(&self, facts: &Provider, tried: &[Value]) -> Option<Value> {
        use agents::account::Host;
        let choice = self.context.quota_source(facts.id);
        let level = self.context.quota_reading(facts.id);
        agents::account::ways::status(facts, level, choice.as_deref(), tried)
    }

    /// Whether the person asked for the provider's accounts as one.
    fn asked_together(&self, facts: &Provider) -> bool {
        self.context
            .accounts_together
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains(facts.id)
    }

    /// `apart` or `merged`, as the setting names the provider.
    fn accounts_mode(&self, facts: &Provider) -> &'static str {
        use agents::account::together::{APART, MERGED};
        if self.asked_together(facts) {
            MERGED
        } else {
            APART
        }
    }

    /// Where the person asked for it and there is more than one account
    /// with a window: the windows become the merged ones, and a row for all
    /// the accounts comes first, each account naming it (`mergedInto`).
    fn together(&self, facts: &Provider, accounts: &mut Vec<Value>, quotas: &mut Vec<Value>) {
        use agents::account::together::together;
        if !self.asked_together(facts) {
            return;
        }
        let Some((account, windows)) = together(facts.id, accounts, quotas) else {
            return;
        };
        for row in accounts.iter_mut() {
            if account["accounts"]
                .as_array()
                .is_some_and(|ids| ids.contains(&row["id"]))
            {
                row["mergedInto"] = account["id"].clone();
            }
        }
        accounts.insert(0, account);
        *quotas = windows;
    }
}

/// How old a row a client reported by itself is (`Provider::reported`).
fn report_age(facts: &Provider, row: &Value, time_key: &str, now: i64) -> Option<i64> {
    let reported = facts.reported?;
    (row["source"] == reported.source)
        .then(|| {
            row[time_key]
                .as_str()
                .and_then(date_ms)
                .map(|at| now.saturating_sub(at))
        })
        .flatten()
}

/// Whether a row a client reported by itself is too old to stand. One read
/// through a way that keeps its own clock (`pace::WAY_CLOCKS`: Antigravity's
/// agy /usage) is as old as its pace makes it: stale only past a step and
/// its spread, and a minute more for the reading itself; never by its age
/// while it reads only on Refresh.
fn stale_report(
    facts: &Provider,
    row: &Value,
    time_key: &str,
    now: i64,
    paces: &std::collections::HashMap<String, agents::account::Pace>,
) -> bool {
    if agents::account::ways::local_only(facts, row["readFrom"]["id"].as_str()) {
        return row[time_key].as_str().and_then(date_ms).is_none_or(|at| {
            now.saturating_sub(at) >= agents::account::ways::LOCAL_RECORD_FRESH_MS
        });
    }
    let Some(reported) = facts.reported else {
        return false;
    };
    let clock = agents::account::pace::clock_of(facts.id, row["readFrom"]["id"].as_str());
    let limit = if clock == facts.id {
        Some(reported.stale_after_seconds * 1000)
    } else {
        let pace = paces
            .get(clock)
            .copied()
            .unwrap_or_else(|| agents::account::pace::default(clock));
        pace.interval()
            .map(|every| (every + pace.spread_most()).as_millis() as i64 + 60_000)
    };
    limit.is_some_and(|limit| report_age(facts, row, time_key, now).is_some_and(|age| age > limit))
}

fn expired_report(facts: &Provider, row: &Value, time_key: &str, now: i64) -> bool {
    if agents::account::ways::local_only(facts, row["readFrom"]["id"].as_str()) {
        return row[time_key].as_str().and_then(date_ms).is_none_or(|at| {
            at > now || now.saturating_sub(at) >= agents::account::ways::LOCAL_RECORD_RETENTION_MS
        });
    }
    report_age(facts, row, time_key, now).is_some_and(|age| age >= WINDOW_RETENTION_MS)
}
