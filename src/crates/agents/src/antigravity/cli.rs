//! agy's quota command. Both versions return the same groups but no
//! signed-in identity. `usage` says when a reading is due.
use super::buckets;
use crate::account::{
    account_id, legacy_unresolved, status, Answer, EngineStart, Host, Occasion, Reading,
};
use crate::brand::install::older;
use crate::l10n::tr;
use chrono::Utc;
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

fn failure() -> String {
    tr!("The Antigravity CLI's quota could not be read")
}

/// `agy usage --json` reports a missing sign-in on stderr with no JSON.
/// Never copy the diagnostic itself into the quota cache or the UI.
fn no_output(stderr: Option<&str>) -> String {
    if stderr.is_some_and(|text| text.contains("Please sign in to view account usage.")) {
        tr!("Sign in to agy in a terminal, then refresh your quota.")
    } else {
        failure()
    }
}

/// The installed CLI, never the desktop IDE's launcher of the same name,
/// which would open the IDE rather than answer
/// ([`super::process::is_command_line`]): the first copy that is the CLI,
/// so a launcher found first does not hide it.
pub(super) fn find(host: &dyn Host) -> Option<PathBuf> {
    super::process::first_command_line(host.executables(super::process::PROGRAM), |path, limit| {
        match host.read_file(path, limit) {
            Answer::Found(contents) => Some(contents),
            _ => None,
        }
    })
}

/// Print mode can start interactive Google OAuth on Windows. Never use it
/// on a timer, on an unknown version or as a retry after a failed read.
/// https://github.com/google-antigravity/antigravity-cli/releases/tag/1.5.22
pub(super) fn read(host: &dyn Host, executable: &Path) -> Option<Result<Reading, String>> {
    let legacy = host
        .executable_version(executable)
        .is_some_and(|version| older(&version, "1.5.22"));
    let args: &[&str] = match (legacy, host.occasion()) {
        (true, Occasion::Schedule) => return None,
        (true, Occasion::Asked) => &["-p", "/usage", "--output-format", "json"],
        (false, _) => &["usage", "--json"],
    };
    Some(run(host, executable, args))
}

fn run(host: &dyn Host, executable: &Path, args: &[&str]) -> Result<Reading, String> {
    let mut process = host.start_engine(&EngineStart {
        executable,
        args,
        folder: "antigravity",
        env: &[("AGY_CLI_DISABLE_AUTO_UPDATE", "true".into())],
    })?;
    let body = process.joined(Instant::now() + Duration::from_secs(60));
    if !process.ended() {
        return Err(failure());
    }
    let body = body.ok_or_else(|| no_output(process.stderr_preview(400).as_deref()))?;
    parse(
        &host
            .home()
            .join(".gemini/antigravity-cli")
            .to_string_lossy(),
        &body,
    )
}

fn parse(scope: &str, body: &Value) -> Result<Reading, String> {
    // The CLI can refuse to report usage at all, for example when the
    // account's region is not eligible for Antigravity. Its own words say
    // why, so keep them in the failure instead of the generic text.
    if body["status"] == "ERROR" {
        let reason = body["error"].as_str().map(str::trim).unwrap_or("");
        return Err(if reason.is_empty() {
            failure()
        } else {
            tr!(
                "Antigravity quota could not be read: {{reason}}",
                reason = reason
            )
        });
    }
    if body["status"] != "SUCCESS" || body["command"]["name"] != "usage" {
        return Err(failure());
    }
    let groups = body["command"]["data"]["groups"]
        .as_array()
        .ok_or_else(failure)?;
    let account = legacy_unresolved("Antigravity", scope);
    let id = account_id("antigravity", &[scope]);
    let mut reading = Reading::empty("antigravity");
    reading.account = Some(
        json!({"id":account,"provider":"antigravity","label":"Antigravity CLI",
        "identity":"local-home","checkedAt":Utc::now().to_rfc3339()}),
    );
    let mut ids = BTreeSet::new();
    let mut active_groups = BTreeSet::new();
    for (index, group) in groups.iter().enumerate() {
        let buckets = group["buckets"].as_array().ok_or_else(failure)?;
        let group_name = group["name"].as_str().unwrap_or("");
        for bucket in buckets {
            let key = bucket["id"]
                .as_str()
                .filter(|id| !id.is_empty())
                .ok_or_else(failure)?;
            if !ids.insert(key) {
                return Err(failure());
            }
            let spec = buckets::classify(key, Some(group_name), bucket["window"].as_str());
            active_groups.insert((index, spec.pool));
            let Some(fraction) = bucket["remaining_fraction"]
                .as_f64()
                .filter(|value| value.is_finite() && (0.0..=1.0).contains(value))
            else {
                continue;
            };
            let used = (1.0 - fraction) * 100.0;
            let bucket_name = bucket["name"].as_str().unwrap_or(key);
            let name = if group_name.is_empty() {
                bucket_name.to_owned()
            } else {
                format!("{group_name} · {bucket_name}")
            };
            let reset = bucket["reset_time"]
                .as_str()
                .filter(|value| super::quotas::is_reset(value));
            let mut quota = json!({"id":format!("{id}:{key}"),"windowKey":format!("antigravity:{key}"),"vendor":"antigravity","accountId":account,
                "account":"Antigravity CLI","name":name,"usedPercent":used,
                "status":status(used),"resetAt":reset});
            spec.apply(&mut quota);
            reading.quotas.push(quota);
        }
    }
    buckets::finish(
        &mut reading.quotas,
        active_groups.into_iter().map(|(_, pool)| pool),
    );
    if reading.quotas.is_empty() {
        reading.notice = Some(tr!("agy reports no quota percentage."));
    }
    Ok(reading)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account::fake::FakeHost;

    fn usage() -> Value {
        json!({"status":"SUCCESS","num_turns":0,"command":{"name":"usage","data":{"groups":[
            {"name":"Gemini Models","buckets":[
                {"id":"gemini-weekly","name":"Weekly Limit Remaining","window":"weekly","remaining_fraction":0.75,"reset_time":"2026-10-23T00:00:00Z"},
                {"id":"gemini-5h","name":"Five Hour Limit Remaining","window":"5h","remaining_fraction":1.0}]},
            {"name":"Claude and GPT models","buckets":[
                {"id":"3p-weekly","name":"Weekly Limit Remaining","window":"weekly","remaining_fraction":0.5},
                {"id":"3p-5h","name":"Five Hour Limit Remaining","window":"5h","remaining_fraction":0.0}]}]}}})
    }

    #[test]
    fn printed_usage_preserves_groups_windows_and_unknown_identity() {
        let reading = parse("/u/.gemini/antigravity-cli", &usage()).unwrap();
        assert_eq!(reading.quotas.len(), 4);
        assert_eq!(reading.quotas[0]["usedPercent"], 25.0);
        assert_eq!(reading.quotas[0]["shortLabel"], "Gemini 7d");
        assert_eq!(reading.quotas[0]["resetAt"], "2026-10-23T00:00:00Z");
        assert_eq!(reading.quotas[1]["windowDurationSeconds"], 18000);
        assert_eq!(reading.quotas[2]["shortLabel"], "3rd-party 7d");
        assert_eq!(reading.quotas[0]["windowKey"], "antigravity:gemini-weekly");
        assert_eq!(reading.quotas[3]["windowKey"], "antigravity:3p-5h");
        assert_eq!(reading.quotas[3]["usedPercent"], 100.0);
        assert_eq!(reading.account.unwrap()["identity"], "local-home");
    }

    #[test]
    fn a_window_not_in_use_has_no_reset() {
        // As `agy 1.5.18` printed one on 2026-12-01.
        let mut body = usage();
        body["command"]["data"]["groups"][1]["buckets"][1] = json!({
            "id":"3p-5h","name":"Five Hour Limit Remaining","window":"5h",
            "remaining_fraction":1,"reset_time":"1970-01-01T00:00:00Z",
        });
        let reading = parse("/u", &body).unwrap();
        assert_eq!(reading.quotas[3]["usedPercent"], 0.0);
        assert!(reading.quotas[3]["resetAt"].is_null());
    }

    #[test]
    fn one_group_uses_period_names_and_duplicate_buckets_are_rejected() {
        let mut body = usage();
        body["command"]["data"]["groups"]
            .as_array_mut()
            .unwrap()
            .truncate(1);
        let reading = parse("/u", &body).unwrap();
        assert_eq!(reading.quotas[0]["shortLabel"], "Weekly");
        assert_eq!(reading.quotas[0]["allModels"], true);
        body["command"]["data"]["groups"][0]["buckets"][1]["id"] = json!("gemini-weekly");
        assert!(parse("/u", &body).is_err());
    }

    fn installed_cli() -> PathBuf {
        std::env::temp_dir().join("installed/agy")
    }

    #[test]
    fn reads_only_usage_from_the_running_executable() {
        let mut host = FakeHost::new("/u");
        host.engine_output.insert("usage".into(), vec![usage()]);
        let result = read(&host, &installed_cli()).unwrap().unwrap();
        assert_eq!(result.quotas.len(), 4);
        let started = host.started.borrow();
        assert_eq!(started[0].0, installed_cli());
        assert_eq!(started[0].1, ["usage", "--json"]);
        assert_eq!(
            started[0].3,
            [("AGY_CLI_DISABLE_AUTO_UPDATE".into(), "true".into())]
        );
        assert!(host.engine_sent.borrow().is_empty());
    }

    #[test]
    fn failed_run_or_other_command_is_not_quota() {
        let mut body = usage();
        body["status"] = json!("ERROR");
        assert!(parse("/u", &body).is_err());
        body["status"] = json!("SUCCESS");
        body["command"]["name"] = json!("credits");
        assert!(parse("/u", &body).is_err());
    }

    #[test]
    fn a_refusal_keeps_the_clis_own_reason() {
        let refused = json!({"status": "ERROR", "error": " Not eligible in this region. "});
        let why = parse("/u", &refused).err().unwrap();
        assert!(why.ends_with("Not eligible in this region."), "{why}");
        assert_eq!(
            parse("/u", &json!({"status": "ERROR"})).err(),
            Some(failure())
        );
    }

    #[test]
    fn a_missing_sign_in_reports_the_next_step_without_forwarding_stderr() {
        let stderr = "Error: Please sign in to view account usage. Launch the CLI without arguments to sign in.\r\nhttps://example.invalid/private";
        assert_eq!(
            no_output(Some(stderr)),
            "Sign in to agy in a terminal, then refresh your quota."
        );
        assert_eq!(
            no_output(Some("Request failed. https://example.invalid/private")),
            failure()
        );
        assert_eq!(no_output(None), failure());
    }

    #[test]
    fn incomplete_cli_output_is_not_a_successful_reading() {
        let mut host = FakeHost::new("/u");
        host.engine_output.insert("usage".into(), vec![usage()]);
        host.engine_ends = false;
        assert!(read(&host, &installed_cli()).unwrap().is_err());
        assert_eq!(host.started.borrow().len(), 1);
    }
}
