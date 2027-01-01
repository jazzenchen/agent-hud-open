use super::*;
use serde_json::json;

#[test]
fn a_balance_reads_as_the_money_format_contract_writes_it() {
    let contract: Value = serde_json::from_str(include_str!(
        "../../../../fixtures/parity/contracts/money-format.json"
    ))
    .unwrap();
    let mut checked = 0;
    for case in contract["cases"].as_array().unwrap() {
        let args = &case["args"];
        if case["fn"] != "MoneyFormat.amount" || args["estimated"] != false {
            continue;
        }
        for language in ["en", "zh"] {
            assert_eq!(
                money_amount(&args["amount"], args["currency"].as_str().unwrap()),
                case["expected"][language],
                "{}",
                case["name"]
            );
        }
        checked += 1;
    }
    assert!(checked >= 7);
    assert_eq!(money_amount(&json!(8.85), "CNY"), "¥8.85");
    assert_eq!(money_amount(&json!(0.125), "USD"), "$0.12");
    assert_eq!(money_amount(&json!(0.135), "USD"), "$0.14");
    assert_eq!(money_amount(&json!(1e-7), "USD"), "$0.00");
    assert_eq!(money_amount(&json!(2099.53), "credits"), "2,099.53");
    assert_eq!(money_amount(&json!(1600), "credits"), "1,600");
    assert_eq!(money_amount(&json!(12.5), "credits"), "12.5");
}

#[test]
fn an_agent_with_no_window_or_balance_shows_its_last_24_hours() {
    let snapshot = json!({
        "quotas": [{"vendor": "kimi", "usedPercent": 30.0, "status": "normal"}],
        "billing": [], "sessions": [], "approvals": [],
        "providers": [
            {"id": "hermes", "detected": true, "enabled": true,
             "recent": {"tokens": 1_260_000, "costs": {}, "unpricedTokens": 1_260_000}},
            {"id": "claude", "detected": true, "enabled": true,
             "recent": {"tokens": 5_000, "costs": {"USD": 1.2}, "unpricedTokens": 0}},
            {"id": "codex", "detected": true, "enabled": true,
             "recent": {"tokens": 9_000, "costs": {"USD": 412.5}, "unpricedTokens": 300}},
            {"id": "kimi", "detected": true, "enabled": true,
             "recent": {"tokens": 9_000, "costs": {"CNY": 2.0}, "unpricedTokens": 0}},
            {"id": "pi", "detected": true, "enabled": true, "recent": null},
            {"id": "opencode", "detected": true, "enabled": true,
             "recent": {"tokens": 700, "costs": {"USD": 0.0}, "unpricedTokens": 0}}
        ]
    });
    let rows = vendors(&snapshot, "simple", 0);
    let label = |key: &str| {
        let row = rows.iter().find(|row| row.key == key).unwrap();
        meter_label(row, false)
    };
    assert_eq!(label("hermes"), "1.3M", "no price: its tokens");
    assert_eq!(label("claude"), "≈$1.20", "priced: its cost");
    assert_eq!(
        label("openai"),
        "≈$412+",
        "partly priced: the priced part, then +"
    );
    assert_eq!(label("kimi"), "30%", "a window comes first");
    assert_eq!(label("pi"), "--", "nothing used: nothing to show");
    assert_eq!(label("opencode"), "Free", "a local model costs nothing");
}

#[test]
fn short_tokens_and_money_read_as_format_ts_writes_them() {
    for (tokens, text) in [
        (950.0, "950"),
        (1_260.0, "1.3k"),
        (9_999.0, "10k"),
        (48_000.0, "48k"),
        (999_950.0, "1.0M"),
        (2_400_000.0, "2.4M"),
        (3_900_000_000.0, "3.9B"),
    ] {
        assert_eq!(tokens_short(tokens), text, "{tokens}");
    }
    for (amount, code, text) in [
        (3.1, "USD", "$3.10"),
        (412.5, "USD", "$412"),
        (1_234.4, "USD", "$1,234"),
        (0.004, "USD", "<$0.01"),
        (8.85, "CNY", "¥8.85"),
    ] {
        assert_eq!(money_short(amount, code), text, "{amount}");
    }
}

#[test]
fn deepseek_balances_follow_row_visibility_and_order() {
    let snapshot = json!({
        "language": "en", "quotas": [], "sessions": [], "approvals": [], "providers": [],
        "billing": [
            {"id":"ds:USD", "accountId":"ds", "vendor":"deepseek", "amount":0.0, "currency":"USD", "level":"critical"},
            {"id":"ds:CNY", "accountId":"ds", "vendor":"deepseek", "amount":9.92, "currency":"CNY", "level":"warning"}
        ]
    });
    let view = |layout: Value| {
        let list = configured(&snapshot, "simple", &layout, 0, false);
        let vendor = list
            .into_iter()
            .find(|vendor| vendor.key == "deepseek")
            .unwrap();
        (meter_label(&vendor, false), vendor.level.to_owned())
    };
    assert_eq!(view(json!({})), ("$0.00 · ¥9.92".into(), "critical".into()));
    assert_eq!(
        view(json!({"blocks":{"api:deepseek":{"rows":["ds:CNY", "ds:USD"]}}})).0,
        "¥9.92 · $0.00"
    );
    assert_eq!(
        view(json!({"blocks":{"api:deepseek":{"hiddenRows":["ds:USD"]}}})),
        ("¥9.92".into(), "warning".into())
    );
    assert_eq!(
        view(json!({"blocks":{"api:deepseek":{"hiddenRows":["ds:USD", "ds:CNY"]}}})),
        ("--".into(), "stale".into())
    );
}

/// Open #91: a window the person hid in the panel kept the HUD number on it.
#[test]
fn the_number_leaves_out_the_windows_the_panel_hides() {
    let row = |window: &str, used: f64, status: &str| {
        json!({"id": format!("acct:{window}"), "vendor": "antigravity", "name": window,
            "usedPercent": used, "resetAt": "2099-01-01T00:00:00Z", "status": status,
            "account": "a@example.com", "accountId": "acct"})
    };
    let snapshot = json!({
        "language": "en", "billing": [], "sessions": [], "approvals": [], "providers": [],
        "quotas": [row("claude-5h", 100.0, "critical"), row("gemini-5h", 20.0, "normal")]
    });
    let view = |layout: Value| {
        let list = configured(&snapshot, "simple", &layout, 0, false);
        let vendor = list.into_iter().next().unwrap();
        (meter_label(&vendor, false), vendor.level.to_owned())
    };
    assert_eq!(view(json!({})), ("100%".into(), "critical".into()));
    assert_eq!(
        view(json!({"blocks":{"antigravity":{"hiddenRows":["acct:claude-5h"]}}})),
        ("20%".into(), "normal".into())
    );
    assert_eq!(
        view(json!({"blocks":{"antigravity":{"hiddenAccounts":["acct"]}}})),
        ("--".into(), "stale".into())
    );
}

/// Open #113: an account-free windowKey hides the window for every account of
/// the vendor, while an earlier hashed id keeps matching its account.
#[test]
fn a_window_key_hides_across_accounts_while_a_hashed_id_still_matches() {
    let snapshot_for = |hash: &str, account: &str| {
        json!({
            "language": "en", "billing": [], "sessions": [], "approvals": [], "providers": [],
            "quotas": [
                {"id": format!("antigravity:{hash}:3p-weekly"), "windowKey": "antigravity:3p-weekly",
                 "vendor": "antigravity", "name": "3rd-party 7d", "usedPercent": 100.0,
                 "resetAt": "2099-01-01T00:00:00Z", "status": "critical",
                 "account": account, "accountId": format!("account:{hash}")},
                {"id": format!("antigravity:{hash}:gemini-5h"), "windowKey": "antigravity:gemini-5h",
                 "vendor": "antigravity", "name": "Gemini 5h", "usedPercent": 20.0,
                 "resetAt": "2099-01-01T00:00:00Z", "status": "normal",
                 "account": account, "accountId": format!("account:{hash}")}
            ]
        })
    };
    let read = |snapshot: &Value, layout: Value| {
        let list = configured(snapshot, "simple", &layout, 0, false);
        let vendor = list.into_iter().next().unwrap();
        (meter_label(&vendor, false), vendor.level.to_owned())
    };
    let first = snapshot_for("aaaa", "a@example.com");
    let second = snapshot_for("bbbb", "b@example.com");
    let by_key = json!({"blocks": {"antigravity": {"hiddenRows": ["antigravity:3p-weekly"]}}});
    assert_eq!(
        read(&first, by_key.clone()),
        ("20%".into(), "normal".into())
    );
    assert_eq!(read(&second, by_key), ("20%".into(), "normal".into()));
    let by_hash =
        json!({"blocks": {"antigravity": {"hiddenRows": ["antigravity:aaaa:3p-weekly"]}}});
    assert_eq!(read(&first, by_hash), ("20%".into(), "normal".into()));
}

/// A screen that asks for the shortest window first reads its shortest live
/// window, not its most used one; without a reported window length it reads
/// the tightest, as before.
#[test]
fn the_number_can_follow_the_shortest_window_first() {
    let row = |window: &str, used: f64, status: &str, duration: Option<f64>| {
        json!({"id": format!("acct:{window}"), "vendor": "antigravity", "name": window,
            "usedPercent": used, "resetAt": "2099-01-01T00:00:00Z", "status": status,
            "account": "a@example.com", "accountId": "acct",
            "windowDurationSeconds": duration})
    };
    let snapshot = json!({
        "language": "en", "billing": [], "sessions": [], "approvals": [], "providers": [],
        "quotas": [
            row("claude-5h", 80.0, "normal", Some(18_000.0)),
            row("claude-7d", 90.0, "normal", Some(604_800.0)),
        ]
    });
    let view = |layout: Value, shortest_first: bool| {
        let list = configured(&snapshot, "simple", &layout, 0, shortest_first);
        let vendor = list.into_iter().next().unwrap();
        (meter_label(&vendor, false), vendor.level.to_owned())
    };
    assert_eq!(view(json!({}), false), ("90%".into(), "normal".into()));
    assert_eq!(view(json!({}), true), ("80%".into(), "normal".into()));
    assert_eq!(
        view(
            json!({"blocks":{"antigravity":{"hiddenRows":["acct:claude-5h"]}}}),
            true
        ),
        ("90%".into(), "normal".into())
    );
    // The number moves; the level, and every colour with it, stays the
    // tightest window's, so a spent weekly window still warns.
    let spent = json!({
        "language": "en", "billing": [], "sessions": [], "approvals": [], "providers": [],
        "quotas": [
            row("claude-5h", 30.0, "normal", Some(18_000.0)),
            row("claude-7d", 100.0, "critical", Some(604_800.0)),
        ]
    });
    let list = configured(&spent, "simple", &json!({}), 0, true);
    assert_eq!(meter_label(&list[0], false), "30%");
    assert_eq!(list[0].level, "critical");
    // Ties on duration go to the highest used percent.
    let tied = json!({
        "language": "en", "billing": [], "sessions": [], "approvals": [], "providers": [],
        "quotas": [
            row("claude-5h-a", 60.0, "normal", Some(18_000.0)),
            row("claude-5h-b", 80.0, "normal", Some(18_000.0)),
            row("claude-7d", 90.0, "normal", Some(604_800.0)),
        ]
    });
    let list = configured(&tied, "simple", &json!({}), 0, true);
    assert_eq!(meter_label(&list[0], false), "80%");
    // No window reports a length: the tightest window stands.
    let untimed = json!({
        "language": "en", "billing": [], "sessions": [], "approvals": [], "providers": [],
        "quotas": [
            row("claude-5h", 80.0, "normal", None),
            row("claude-7d", 90.0, "normal", None),
        ]
    });
    let list = configured(&untimed, "simple", &json!({}), 0, true);
    assert_eq!(meter_label(&list[0], false), "90%");
    // A stale window never sets the number, however short it is.
    let stale = json!({
        "language": "en", "billing": [], "sessions": [], "approvals": [], "providers": [],
        "quotas": [
            row("claude-5h", 100.0, "stale", Some(18_000.0)),
            row("claude-7d", 20.0, "normal", Some(604_800.0)),
        ]
    });
    let list = configured(&stale, "simple", &json!({}), 0, true);
    assert_eq!(meter_label(&list[0], false), "20%");
}

/// A spent window over only some models stops its pool, and the number moves
/// to what the agent can still spend: another pool's windows, not the spent
/// pool's other window. The level stays the tightest window's.
#[test]
fn the_number_skips_a_spent_pool_for_one_the_agent_can_still_spend() {
    let row = |account: &str, window: &str, pool: Option<&str>, all: bool, used: f64| {
        json!({"id": format!("{account}:{window}"), "vendor": "antigravity", "name": window,
            "usedPercent": used, "resetAt": "2099-01-01T00:00:00Z",
            "status": if used >= 100.0 { "critical" } else { "normal" },
            "account": account, "accountId": account, "allModels": all, "pool": pool,
            "windowDurationSeconds": if window.ends_with("5h") { 18_000.0 } else { 604_800.0 }})
    };
    let read = |quotas: Vec<Value>, shortest_first: bool| {
        let snapshot = json!({
            "language": "en", "billing": [], "sessions": [], "approvals": [], "providers": [],
            "quotas": quotas
        });
        let list = configured(&snapshot, "simple", &json!({}), 0, shortest_first);
        (meter_label(&list[0], false), list[0].level.to_owned())
    };
    let third = |used_weekly, used_5h| {
        vec![
            row("a", "3p-weekly", Some("3rd-party"), false, used_weekly),
            row("a", "3p-5h", Some("3rd-party"), false, used_5h),
        ]
    };
    let gemini = |used_5h, used_weekly| {
        vec![
            row("a", "gemini-5h", Some("Gemini"), false, used_5h),
            row("a", "gemini-weekly", Some("Gemini"), false, used_weekly),
        ]
    };
    // Both pools open: the most used window, as before.
    let open = [third(90.0, 60.0), gemini(25.0, 20.0)].concat();
    assert_eq!(read(open, false), ("90%".into(), "normal".into()));
    // The third-party weekly window is spent: its 5-hour window goes with it,
    // and Gemini's tightest window reads, both with and without the switch.
    let spent = [third(100.0, 60.0), gemini(25.0, 20.0)].concat();
    assert_eq!(
        read(spent.clone(), false),
        ("25%".into(), "critical".into())
    );
    assert_eq!(read(spent, true), ("25%".into(), "critical".into()));
    // Every pool spent: the agent has nothing left.
    let both = [third(100.0, 60.0), gemini(100.0, 20.0)].concat();
    assert_eq!(read(both, false), ("100%".into(), "critical".into()));
    // A spent window over every model stops the agent, whatever pools remain.
    let all = vec![
        row("a", "claude-5h", None, true, 100.0),
        row("a", "sonnet-weekly", None, false, 30.0),
    ];
    assert_eq!(read(all.clone(), false), ("100%".into(), "critical".into()));
    let mut alternatives = all;
    alternatives[0]["accountExhausted"] = json!(false);
    assert_eq!(read(alternatives, false), ("30%".into(), "critical".into()));
    // A window no pool is named for stops alone.
    let alone = vec![
        row("a", "opus-weekly", None, false, 100.0),
        row("a", "sonnet-weekly", None, false, 70.0),
        row("a", "claude-5h", None, true, 40.0),
    ];
    assert_eq!(read(alone, false), ("70%".into(), "critical".into()));
    // Another account's pool of the same name is its own.
    let accounts = vec![
        row("a", "3p-weekly", Some("3rd-party"), false, 100.0),
        row("b", "3p-weekly", Some("3rd-party"), false, 30.0),
        row("a", "gemini-5h", Some("Gemini"), false, 10.0),
    ];
    assert_eq!(read(accounts, false), ("30%".into(), "critical".into()));
}

#[test]
fn vendors_follow_the_resting_order_and_a_layout_list() {
    let now = chrono::DateTime::parse_from_rfc3339("2026-10-21T12:00:00Z")
        .unwrap()
        .timestamp_millis();
    let snapshot = json!({
        "language": "en",
        "quotas": [
            {"vendor": "claude", "name": "5h", "usedPercent": 40.0, "status": "normal", "resetAt": null},
            {"vendor": "claude", "name": "Week", "usedPercent": 72.4, "status": "warning", "resetAt": null},
            {"vendor": "codex", "name": "5h", "usedPercent": 90.0, "status": "stale", "resetAt": null}
        ],
        "billing": [{"vendor": "deepseek", "amount": 8.85, "currency": "CNY", "level": "normal"}],
        "providers": [],
        "approvals": [],
        "sessions": [
            {"id": "a", "source": "claude", "state": "running", "updatedAt": "2026-10-21T11:00:00Z"},
            {"id": "b", "source": "codex", "state": "idle", "updatedAt": "2026-10-21T10:00:00Z"}
        ]
    });
    let simple = vendors(&snapshot, "simple", now);
    let keys: Vec<&str> = simple.iter().map(|v| v.key.as_str()).collect();
    assert_eq!(keys, ["claude", "openai", "deepseek"]);
    assert_eq!(simple[0].used, Some(72.4));
    assert_eq!(simple[0].level, "warning");
    assert_eq!(simple[0].working, 1);
    assert_eq!(simple[1].name, "OpenAI");
    // A stale reading gives no level; its mark keeps the share in grey.
    assert_eq!(simple[1].used, None);
    assert_eq!(simple[1].level, "stale");
    assert_eq!(simple[1].held, Some(90.0));
    assert_eq!(meter_label(&simple[1], false), "90%");
    assert_eq!(simple[0].held, None);
    assert_eq!(simple[2].balance.as_deref(), Some("¥8.85"));
    assert_eq!(meter_label(&simple[0], false), "72%");
    assert_eq!(meter_label(&simple[0], true), "28%");
    assert_eq!(simple[0].used, Some(72.4));
    assert_eq!(meter_label(&simple[2], false), "¥8.85");
    let named = configured(
        &snapshot,
        "simple",
        &json!({"hud": {"agents": ["DeepSeek", "Claude Code"]}}),
        now,
        false,
    );
    let keys: Vec<&str> = named.iter().map(|v| v.key.as_str()).collect();
    // The list picks the marks; without an agent order they keep the resting order.
    assert_eq!(keys, ["claude", "deepseek"]);
    let unknown = configured(
        &snapshot,
        "simple",
        &json!({"hud": {"agents": ["kimi"]}}),
        now,
        false,
    );
    assert_eq!(unknown.len(), 3);
    // The HUD follows Settings' agent order, the panel's blocks (Open #31); a balance block stands for its
    // agent, and an agent with no block keeps its place after them.
    let keys = |layout: Value| -> Vec<String> {
        configured(&snapshot, "simple", &layout, now, false)
            .iter()
            .map(|v| v.key.clone())
            .collect()
    };
    assert_eq!(
        keys(json!({"order": ["api:deepseek", "codex"]})),
        ["deepseek", "openai", "claude"]
    );
    assert_eq!(
        keys(
            json!({"order": ["api:deepseek", "codex"], "hud": {"agents": ["Claude Code", "Codex"]}})
        ),
        ["openai", "claude"],
        "the HUD's own list picks the marks, Settings' order sorts them"
    );
    assert_eq!(
        keys(json!({"order": ["codex"], "hud": {"agents": ["kimi"]}})),
        ["openai", "claude", "deepseek"]
    );
}
#[test]
fn a_failed_read_holds_its_last_share_until_the_window_resets() {
    let now = chrono::DateTime::parse_from_rfc3339("2026-11-01T12:00:00Z")
        .unwrap()
        .timestamp_millis();
    let window = |used: f64, status: &str, reset: &str| json!({"vendor": "claude", "usedPercent": used, "status": status, "resetAt": reset});
    let held_of = |quotas: Vec<Value>| {
        let snapshot = json!({"quotas": quotas, "billing": [], "providers": [], "sessions": []});
        vendors(&snapshot, "simple", now)[0].held
    };
    // Every window waits on a failed read: the tightest one still running holds.
    assert_eq!(
        held_of(vec![
            window(12.0, "stale", "2026-11-01T13:00:00Z"),
            window(97.0, "stale", "2026-11-03T12:00:00Z"),
            window(100.0, "stale", "2026-11-01T11:00:00Z"),
        ]),
        Some(97.0)
    );
    // A live window stands for the mark; nothing is held beside it.
    assert_eq!(
        held_of(vec![
            window(12.0, "normal", "2026-11-01T13:00:00Z"),
            window(97.0, "stale", "2026-11-03T12:00:00Z"),
        ]),
        None
    );
    // Every window has reset since: nothing is left to hold.
    assert_eq!(
        held_of(vec![window(97.0, "stale", "2026-11-01T11:00:00Z")]),
        None
    );
}

/// Open #90: a live window whose reset has passed has started over, so it no
/// longer sets the number or its level; the next read brings it back.
#[test]
fn a_window_past_its_reset_sets_neither_the_number_nor_the_level() {
    let now = chrono::DateTime::parse_from_rfc3339("2026-11-01T12:00:00Z")
        .unwrap()
        .timestamp_millis();
    let window = |used: f64, status: &str, reset: &str| json!({"vendor": "claude", "usedPercent": used, "status": status, "resetAt": reset});
    let mark = |quotas: Vec<Value>| {
        let snapshot = json!({"quotas": quotas, "billing": [], "providers": [], "sessions": []});
        let vendor = &vendors(&snapshot, "simple", now)[0];
        (vendor.used, vendor.held, vendor.level.to_owned())
    };
    assert_eq!(
        mark(vec![
            window(100.0, "critical", "2026-11-01T11:00:00Z"),
            window(40.0, "normal", "2026-11-01T15:00:00Z"),
        ]),
        (Some(40.0), None, "normal".into())
    );
    // Only a stale window is current: it is held, in the stale grey.
    assert_eq!(
        mark(vec![
            window(100.0, "critical", "2026-11-01T11:00:00Z"),
            window(70.0, "stale", "2026-11-03T12:00:00Z"),
        ]),
        (None, Some(70.0), "stale".into())
    );
}

#[test]
fn detected_clients_without_readings_keep_their_marks_and_unknown_meter() {
    let now = chrono::DateTime::parse_from_rfc3339("2026-10-23T12:00:00Z")
        .unwrap()
        .timestamp_millis();
    let snapshot = json!({
        "quotas": [{"vendor":"claude", "usedPercent":0, "status":"normal"}],
        "billing": [{"vendor":"deepseek", "amount":8.85, "currency":"CNY"}],
        "sessions": [{"source":"opencode", "updatedAt":"2026-10-23T11:00:00Z"}],
        "providers": [
            {"id":"codex", "detected":true, "enabled":true},
            {"id":"chatgpt", "detected":true, "enabled":true},
            {"id":"glm", "detected":true, "enabled":true, "quotaOnly":true},
            {"id":"claude", "detected":true, "enabled":true},
            {"id":"kimi", "detected":true, "enabled":false},
            {"id":"cursor", "detected":false, "enabled":true}
        ]
    });
    for (mode, expected) in [
        ("notch", vec!["claude", "deepseek", "openai"]),
        ("simple", vec!["claude", "deepseek", "openai"]),
        (
            crate::presentation::QUEUE,
            vec!["claude", "opencode", "openai"],
        ),
    ] {
        let rows = vendors(&snapshot, mode, now);
        assert_eq!(
            rows.iter().map(|row| row.key.as_str()).collect::<Vec<_>>(),
            expected
        );
        let codex = rows.iter().find(|row| row.key == "openai").unwrap();
        assert_eq!(codex.used, None);
        assert!(codex.quotas.is_empty());
        assert_eq!(meter_label(codex, false), "--");
        let selected = configured(
            &snapshot,
            mode,
            &json!({"hud":{"agents":["codex"]}}),
            now,
            false,
        );
        assert_eq!(selected.len(), 1);
        assert_eq!(selected[0].key, "openai");
    }
}

#[test]
fn domestic_agent_variants_stay_separate_marks_and_vendors() {
    let snapshot = json!({
        "quotas": [
            {"vendor": "trae", "usedPercent": 10.0, "status": "normal"},
            {"vendor": "trae-cn", "usedPercent": 20.0, "status": "normal"},
            {"vendor": "qoder", "usedPercent": 30.0, "status": "normal"},
            {"vendor": "qoder-cn", "usedPercent": 40.0, "status": "normal"},
            {"vendor": "qoder-work", "usedPercent": 50.0, "status": "normal"},
            {"vendor": "codebuddy", "usedPercent": 60.0, "status": "normal"},
            {"vendor": "codebuddy-cn", "usedPercent": 70.0, "status": "normal"},
            {"vendor": "zcode", "usedPercent": 80.0, "status": "warning"}
        ],
        "billing": [
            {"vendor": "workbuddy", "amount": 500, "currency": "credits", "level": "normal"},
            {"vendor": "minimax-code", "amount": 1200, "currency": "credits", "level": "normal"}
        ],
        "providers": [{"id": "minimax", "detected": true, "enabled": true}],
        "sessions": [],
        "approvals": []
    });
    let rows = vendors(&snapshot, "simple", 0);
    let pairs: Vec<(&str, &str)> = rows
        .iter()
        .map(|row| (row.key.as_str(), row.name.as_str()))
        .collect();
    assert_eq!(
        pairs,
        [
            ("trae", "TRAE"),
            ("trae-cn", "TRAE CN"),
            ("qoder", "Qoder"),
            ("qoder-cn", "Qoder CN"),
            ("qoder-work", "QoderWork"),
            ("codebuddy", "CodeBuddy"),
            ("codebuddy-cn", "CodeBuddy CN"),
            ("zcode", "ZCode"),
            ("workbuddy", "WorkBuddy"),
            ("minimax-code", "MiniMax Code"),
            ("minimax", "MiniMax"),
        ]
    );
}

#[path = "merged_tests.rs"]
mod merged_tests;
