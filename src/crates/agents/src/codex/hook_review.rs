//! Agent HUD's hooks that Codex skips until the user allows them. Codex runs
//! a hook only once the user trusted its exact command; when the command
//! changes (a new path, timeout or matcher), it marks the hook `modified` and
//! skips it without a word, so its approvals never reach Agent HUD. Codex's
//! own app-server says which hooks wait (`hooks/list`).
use crate::hooks::configuration::agent_hud_command;
use serde_json::{json, Value};
use std::path::Path;

/// The app-server request listing the hooks Codex would run in `folder`:
/// the user's own and the folder's.
pub(super) fn request(id: u64, folder: &Path) -> Value {
    json!({"id":id,"method":"hooks/list","params":{"cwds":[folder]}})
}

/// The events whose Agent HUD hook Codex skips until the user allows it, as
/// Codex names them (`permissionRequest`), each once. A hook the user turned
/// off in Codex is left out: that is their choice, not a review that waits.
pub(super) fn unreviewed(result: &Value) -> Vec<String> {
    let hooks = result["data"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|folder| folder["hooks"].as_array().into_iter().flatten());
    let mut events: Vec<String> = Vec::new();
    for hook in hooks {
        let waits = matches!(hook["trustStatus"].as_str(), Some("untrusted" | "modified"));
        let ours = hook["command"]
            .as_str()
            .is_some_and(|command| agent_hud_command("codex", command));
        if !waits || !ours || hook["enabled"] == false {
            continue;
        }
        if let Some(event) = hook["eventName"].as_str() {
            if !events.iter().any(|known| known == event) {
                events.push(event.to_owned());
            }
        }
    }
    events
}

#[cfg(test)]
mod tests {
    use super::unreviewed;
    use serde_json::json;

    fn hook(event: &str, command: &str, trust: &str, enabled: bool) -> serde_json::Value {
        json!({"eventName":event,"command":command,"trustStatus":trust,"enabled":enabled})
    }

    #[test]
    fn approval_is_independent_of_quota_and_an_explicit_recheck_only_reads_hooks() {
        use super::super::account::{check_hooks, read};
        use crate::account::fake::FakeHost;
        let mut host = FakeHost::new("/u");
        host.executables.insert("codex".into(), "/bin/codex".into());
        host.engine_replies.insert(1, json!({"id":1,"result":{}}));
        host.engine_replies
            .insert(2, json!({"id":2,"error":{"message":"sign in required"}}));
        host.engine_replies.insert(
            3,
            json!({"id":3,"result":{"account":null,"requiresOpenaiAuth":true}}),
        );
        host.engine_replies.insert(4, json!({"id":4,"result":{"data":[{"hooks":[
        {"eventName":"stop","command":"'/custom/Agent HUD' --completion-hook codex","trustStatus":"modified","enabled":true}
    ]}]}}));
        assert!(read(&host).is_err());
        assert_eq!(host.hook_reports.borrow()[0], ["stop"]);
        host.engine_sent.borrow_mut().clear();
        host.engine_replies
            .insert(4, json!({"id":4,"result":{"data":[{"hooks":[]}]}}));
        check_hooks(&host, &Default::default()).unwrap();
        assert!(host.hook_reports.borrow()[1].is_empty());
        assert_eq!(
            host.engine_sent
                .borrow()
                .iter()
                .map(|m| m["method"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["initialize", "initialized", "hooks/list"]
        );
        host.engine_replies
            .insert(4, json!({"id":4,"error":{"message":"unsupported"}}));
        assert!(check_hooks(&host, &Default::default()).is_none());
        assert_eq!(host.hook_reports.borrow().len(), 2);
    }

    #[test]
    fn recheck_covers_each_codex_home_once_and_skips_fresh_replies() {
        use super::super::account::check_hooks;
        use crate::account::fake::FakeHost;
        use std::collections::HashSet;
        let mut host = FakeHost::new("/u");
        host.executables.insert("codex".into(), "/bin/codex".into());
        let work = std::env::temp_dir().join("codex-work");
        host.account_homes
            .insert("codex".into(), vec![work.clone(), work.clone()]);
        host.engine_replies.insert(1, json!({"id":1,"result":{}}));
        host.engine_replies
            .insert(4, json!({"id":4,"result":{"data":[{"hooks":[]}]}}));
        let mut replies = host.engine_replies.clone();
        replies.insert(
            4,
            json!({"id":4,"result":{"data":[{"hooks":[
                hook("stop", "'/custom/Agent HUD' --completion-hook codex", "modified", true)
            ]}]}}),
        );
        host.engine_replies_by_home.insert(work.clone(), replies);
        check_hooks(&host, &HashSet::new()).unwrap();
        assert_eq!(host.hook_reports.borrow().len(), 2);
        assert!(host.hook_reports.borrow()[0].is_empty());
        assert_eq!(host.hook_reports.borrow()[1], ["stop"]);
        check_hooks(&host, &HashSet::from([work])).unwrap();
        assert_eq!(host.hook_reports.borrow().len(), 3);
        assert!(host.hook_reports.borrow()[2].is_empty());
    }

    #[test]
    fn only_agent_huds_own_waiting_hooks_count() {
        let hud = "'/Applications/Agent HUD.app/Contents/MacOS/Agent HUD'";
        let result = json!({"data":[{"cwd":"/Users/a","hooks":[
            hook("permissionRequest", &format!("{hud} --permission-hook codex"), "modified", true),
            hook("userPromptSubmit", &format!("{hud} --remote-hook codex"), "untrusted", true),
            hook("userPromptSubmit", &format!("{hud} --session-origin-hook codex"), "modified", true),
            hook("stop", &format!("{hud} --remote-hook codex"), "trusted", true),
            hook("sessionStart", &format!("{hud} --session-origin-hook codex"), "modified", false),
            hook("preToolUse", "~/bin/my-own-check", "modified", true),
            hook("postToolUse", &format!("{hud} --permission-hook claude"), "modified", true),
        ],"warnings":[],"errors":[]}]});
        assert_eq!(
            unreviewed(&result),
            vec!["permissionRequest", "userPromptSubmit"]
        );
    }

    #[test]
    fn windows_lists_the_selected_powershell_command_for_review() {
        let exe = r"D:\Agent HUD\Agent HUD.exe";
        let config = crate::patch_configuration_for_windows_with_data_dir(
            "codex",
            "--session-origin-hook",
            &json!({}),
            Some(exe),
            Some(r"D:\O'Brien\工作’s HUD"),
        )
        .unwrap();
        let start = config["hooks"]["SessionStart"][0]["hooks"][0]["commandWindows"]
            .as_str()
            .unwrap();
        let remote = crate::windows_hook_handler("codex", "--remote-hook", exe).unwrap();
        let remote = remote["commandWindows"].as_str().unwrap();
        // hooks/list returns the platform's effective command in the command field.
        let result = json!({"data":[{"hooks":[
            hook("sessionStart", start, "modified", true),
            hook("userPromptSubmit", remote, "untrusted", true),
            hook("stop", remote, "trusted", true),
            hook("preToolUse", start, "untrusted", false),
            hook("postToolUse", &format!("{start}!"), "untrusted", true),
            hook("permissionRequest", "powershell.exe -NoLogo -NoProfile -NonInteractive -EncodedCommand YQ==", "untrusted", true),
        ]}]});
        assert_eq!(unreviewed(&result), ["sessionStart", "userPromptSubmit"]);
    }
}
