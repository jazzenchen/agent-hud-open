//! Antigravity's quota (Open's AntigravityService and AntigravityClient):
//! CLI status-line callbacks identify each account; running language servers
//! supply accounts without callbacks. Anonymous `/usage` is the last fallback,
//! and is not run on a timer (`usage`).
//! Each account names the clients it was read through (`readBy`): the CLI
//! for its reports and its fallback, and the desktop app, the IDE or the CLI
//! for the language server each one runs; an account several of them are
//! signed in to is shown once, with all of them. The CLI counts too while it
//! is not running, for the account its saved sign-in names.
use super::hooks::HOOKS;
use super::merge::{add_reader, drop_stale, merge};
use super::quota_ways::{LANGUAGE_SERVER, STATUS_LINE, USAGE};
use super::quotas::parse;
use super::{ACCOUNT_SERVICE, AGENT};
use crate::access::{Access, Use};
use crate::account::{
    read_by, read_json_bounded, resolve, ways, Host, Provider, Reading, Reported, Unread,
};
use crate::l10n::tr;
use crate::split::ANTIGRAVITY_CLI;
use crate::Location;
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

/// Antigravity's plan, from its CLI's status-line reports and its running
/// language servers. A CLI report goes stale when the CLI stops reporting.
pub static PROVIDER: Provider = Provider {
    reported: Some(REPORTED),
    fallback_way: Some(&USAGE),
    ways: &[&STATUS_LINE, &LANGUAGE_SERVER, &USAGE],
    ..Provider::new("antigravity", read)
};

/// The rows the CLI gave at a time of its own: its status-line reports, and
/// its last `/usage`.
pub(super) const REPORTED: Reported = Reported {
    source: "antigravity_cli",
    stale_after_seconds: super::statusline::STALE_AFTER_SECONDS,
    stale_notice,
};

/// Agent HUD never starts `agy` beside a report, however old it is: starting
/// it resumes conversations another `agy` is running. So an old report stays
/// until the CLI's status line sends a new one, and says so.
fn stale_notice() -> String {
    tr!("Out of date: Antigravity's quota updates only while you use its CLI (agy) in a terminal.")
}

pub fn read(host: &dyn Host) -> Result<Reading, Unread> {
    Ok(read_with(host, Access::BUILT_IN))
}

/// Keep failures on the reading so the account worker receives this attempt's
/// diagnostics even when it must retain the previous account and windows.
pub(super) fn read_with(host: &dyn Host, access: Access) -> Reading {
    let open = |what| access.closed_for_all(AGENT.id, what).is_none();
    let mut reading = Reading::empty("antigravity");
    let mut partial = false;
    for report in host.account_reports("antigravity") {
        match super::statusline::parse(&report) {
            Some(mut next) => {
                read_by(&mut next, ANTIGRAVITY_CLI);
                ways::mark(&mut next, &STATUS_LINE);
                merge(&mut reading, next);
            }
            None => {
                partial = true;
                ways::unread(
                    &mut reading,
                    &STATUS_LINE,
                    &Unread::Failed(tr!("Some Antigravity accounts could not be read.")),
                );
            }
        }
    }
    // With the service closed the CLI's reports are all there is, and with
    // none, its own `/usage` where that is open.
    if !open(Use::LocalService) {
        let command = reading.account.is_none() && open(Use::QuotaCommand);
        let executable = command.then(|| super::cli::find(host)).flatten();
        if let Some(cli) = executable.as_deref().and_then(|cli| usage(host, cli)) {
            return cli_result(reading, cli);
        }
        reading.notice = if partial {
            Some(tr!("Some Antigravity accounts could not be read."))
        } else if reading.account.is_none() {
            Some(nothing_read(host, access, command, executable))
        } else if reading.quotas.is_empty() {
            Some(tr!(
                "Antigravity is connected but reports no quota percentage."
            ))
        } else {
            None
        };
        return reading;
    }
    if !ACCOUNT_SERVICE.runs_on(host.os()) && reading.account.is_none() {
        reading.notice = Some(format!(
            "{} ({})",
            tr!("Antigravity local-service discovery is not implemented here"),
            host.os().name()
        ));
        return reading;
    }
    // The CLI supplies exact windows; GetUserStatus only supplies model-family
    // totals with unknown duration. Do not show both as separate subscriptions
    // or replace a sampled CLI window with an incomparable family total.
    // That holds for a current report. One the CLI stopped sending is only
    // what the account last looked like: it gives way to a service that reads
    // the same account now (`drop_stale`).
    let stale: Vec<(String, String)> = reading
        .account
        .iter()
        .chain(&reading.additional_accounts)
        .filter(|row| row["stale"] == true)
        .filter_map(|row| {
            Some((
                row["id"].as_str()?.to_owned(),
                row["label"].as_str().unwrap_or_default().to_lowercase(),
            ))
        })
        .collect();
    let reported: BTreeSet<String> = reading
        .quotas
        .iter()
        .filter_map(|quota| quota["accountId"].as_str().map(str::to_owned))
        .filter(|id| !stale.iter().any(|(stale, _)| stale == id))
        .collect();
    // The CLI names its account by email alone, where a desktop or IDE
    // language server adds the account's team: an email a current CLI report
    // names is that account, however the server names it.
    let reported_emails: BTreeSet<String> = reading
        .account
        .iter()
        .chain(&reading.additional_accounts)
        .filter(|row| row["stale"] != true)
        .filter_map(|row| row["label"].as_str().map(str::to_lowercase))
        .collect();
    // A live account may replace every row from a stale report.
    if !stale.is_empty() {
        ways::record_read(&mut reading, &STATUS_LINE);
    }
    let native = ACCOUNT_SERVICE
        .runs_on(host.os())
        .then(|| ask_servers(host));
    let mut executable = None;
    if let Some(native) = native {
        let error = match native {
            Ok(body) => {
                executable = body["cliExecutable"].as_str().map(str::to_owned);
                partial |= body["partial"].as_bool().unwrap_or(false);
                if let Some(accounts) = body["accounts"].as_array() {
                    if accounts.is_empty() {
                        ways::unread(&mut reading, &LANGUAGE_SERVER, &no_service());
                    }
                    for account in accounts {
                        let Some(scope) =
                            account["source"].as_str().filter(|value| !value.is_empty())
                        else {
                            partial = true;
                            ways::unread(&mut reading, &LANGUAGE_SERVER, &bad_account());
                            continue;
                        };
                        // The client whose language server answered.
                        let client = account["client"].as_str().unwrap_or(AGENT.id);
                        match parse(scope, &account["status"], &account["summary"]) {
                            Ok(next)
                                if next
                                    .account
                                    .as_ref()
                                    .and_then(|row| row["label"].as_str())
                                    .is_some_and(|email| {
                                        reported_emails.contains(&email.to_lowercase())
                                    }) =>
                            {
                                // The CLI's report is this account: read here too.
                                let email = next.account.as_ref().map(|row| &row["label"]);
                                add_reader(&mut reading, client, Some(&LANGUAGE_SERVER), |row| {
                                    row["label"].as_str().map(str::to_lowercase)
                                        == email.and_then(Value::as_str).map(str::to_lowercase)
                                });
                            }
                            Ok(mut next) => {
                                read_by(&mut next, client);
                                ways::mark(&mut next, &LANGUAGE_SERVER);
                                drop_stale(&mut reading, &stale, &next);
                                next.quotas.retain(|quota| {
                                    !quota["accountId"]
                                        .as_str()
                                        .is_some_and(|id| reported.contains(id))
                                });
                                if let Some(id) = next
                                    .account
                                    .as_ref()
                                    .and_then(|row| row["id"].as_str())
                                    .filter(|id| reported.contains(*id))
                                    .map(str::to_owned)
                                {
                                    add_reader(
                                        &mut reading,
                                        client,
                                        Some(&LANGUAGE_SERVER),
                                        |row| row["id"] == id,
                                    );
                                    next.account = None;
                                }
                                merge(&mut reading, next);
                            }
                            Err(error) => {
                                partial = true;
                                ways::unread(&mut reading, &LANGUAGE_SERVER, &error.into());
                            }
                        }
                    }
                    None
                } else {
                    Some(bad_account())
                }
            }
            Err(error) => Some(error.into()),
        };
        if let Some(error) = error {
            ways::unread(&mut reading, &LANGUAGE_SERVER, &error);
            if reading.account.is_none() {
                reading.failure = Some(error);
                return reading;
            }
            partial = true;
        }
    }
    if reading.quotas.is_empty() && reading.account.is_none() {
        if let Some(executable) = executable.filter(|_| open(Use::QuotaCommand)) {
            if let Some(cli) = usage(host, Path::new(&executable)) {
                return cli_result(reading, cli);
            }
        }
        // No verified service yet: one still starting passes by itself.
        reading.failure = Some(no_service());
        return reading;
    }
    // The CLI, though it is not running: the account its saved sign-in names.
    if let Some(email) = open(Use::SavedSignIn).then(|| cli_email(host)).flatten() {
        add_reader(&mut reading, ANTIGRAVITY_CLI, None, |row| {
            row["label"]
                .as_str()
                .is_some_and(|label| label.trim().eq_ignore_ascii_case(&email))
        });
    }
    reading.notice = if partial {
        Some(tr!("Some Antigravity accounts could not be read."))
    } else if reading.quotas.is_empty() {
        Some(tr!(
            "Antigravity is connected but reports no quota percentage."
        ))
    } else {
        None
    };
    reading
}

fn bad_account() -> Unread {
    Unread::Failed(tr!(
        "Antigravity local service returned an unsupported account format."
    ))
}

pub(super) fn no_service() -> Unread {
    Unread::transient(tr!(
        "No authenticated already-running Antigravity service is available"
    ))
}

/// The CLI replaces the displayed rows, but not the outcomes of earlier attempts.
fn cli_result(previous: Reading, result: Result<Reading, Unread>) -> Reading {
    let mut cli = result.unwrap_or_else(|error| {
        let mut empty = Reading::empty(AGENT.id);
        empty.failure = Some(error);
        empty
    });
    cli.tried = previous.tried;
    if let Some(error) = cli.failure.clone() {
        ways::unread(&mut cli, &USAGE, &error);
    }
    cli
}

/// What every running language server says of its account.
pub(super) fn ask_servers(host: &dyn Host) -> Result<Value, String> {
    host.native(
        AGENT.id,
        "ReadAccounts",
        &json!({"metadata":{"ideName":"antigravity","extensionName":"antigravity","locale":"en","ideVersion":"unknown"}}),
    )
}

/// The CLI's `/usage`, as `usage::read` runs or keeps it.
pub(super) fn usage(host: &dyn Host, executable: &Path) -> Option<Result<Reading, Unread>> {
    let mut read = super::usage::read(host, executable)?;
    if let Ok(reading) = &mut read {
        read_by(reading, ANTIGRAVITY_CLI);
        ways::mark(reading, &USAGE);
    }
    Some(read)
}

/// What to do for a quota while there is neither a report nor a `/usage`
/// reading: `command` says whether `/usage` may be run, on `executable`.
fn nothing_read(
    host: &dyn Host,
    access: Access,
    command: bool,
    executable: Option<PathBuf>,
) -> String {
    // The status-line callback launches where the CLI's hooks do.
    let connects = HOOKS.launch.on(host.os()).value().is_some();
    if !command {
        let off = access.route(AGENT.id).is_none();
        return match (connects, off) {
            (true, true) => tr!("To see its quota, connect the Antigravity CLI in Settings → Quota → Antigravity, or turn on Antigravity's language server in Settings → Messages → Antigravity."),
            (false, true) => tr!("To see its quota, turn on Antigravity's language server in Settings → Messages → Antigravity."),
            (_, false) => tr!("Connect the Antigravity CLI in Settings → Quota → Antigravity to see its quota."),
        };
    }
    // The language server is read only with its switch on (Google's terms,
    // 12-01, kept by the owner 12-06); else a refresh runs `/usage` once.
    if executable.is_none() {
        tr!("Antigravity's quota comes from its CLI, which wasn't found on this computer.")
    } else {
        tr!("To read Antigravity's quota on its own, turn on its language server in Settings → Messages → Antigravity. To read it once now, press refresh: it runs agy /usage.")
    }
}

/// The sign-in the Antigravity CLI keeps.
const CLI_SIGN_IN: Location = Location::home(
    &["GEMINI_CLI_HOME"],
    &[".gemini"],
    "antigravity-cli/antigravity-oauth-token",
);

/// The account the Antigravity CLI is signed in to, by its email: only the
/// sign-in's `id_token_email`, never its tokens.
fn cli_email(host: &dyn Host) -> Option<String> {
    let path = resolve(host, &CLI_SIGN_IN).into_iter().next()?;
    read_json_bounded(host, &path, 64 * 1024).found()?["id_token_email"]
        .as_str()
        .map(str::trim)
        .filter(|email| !email.is_empty())
        .map(str::to_owned)
}

#[cfg(test)]
#[path = "account_tests.rs"]
mod tests;
