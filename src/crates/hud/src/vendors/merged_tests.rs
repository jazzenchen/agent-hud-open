//! A block's layout over accounts shown as one (`quotaAccounts`), on rows in
//! the account engine's own shape (`merged_fixture`).
use super::super::panel_rows::row_shown;
use crate::vendors::merged_fixture::{apart, merged, CODE, DESK};
use serde_json::{json, Value};

/// The window keys of the rows a block shows, in the order they come.
fn shown(rows: &[Value], block: &Value) -> Vec<String> {
    rows.iter()
        .filter_map(|row| row_shown(row, block))
        .map(|row| {
            let key = row["windowKey"].as_str().map(str::to_owned);
            key.unwrap_or_else(|| {
                let legacy = row["legacyWindowId"].as_str().unwrap();
                legacy.rsplit('/').next().unwrap().to_owned()
            })
        })
        .collect()
}

/// A block that names accounts shows the merged row when it names any of the
/// accounts the row stands for, and none of it when it names another.
#[test]
fn a_merged_row_is_of_a_named_account_when_any_of_its_accounts_is() {
    let rows = merged();
    for named in [
        json!([CODE]),
        json!([DESK, "account:gone"]),
        json!(["claude:merged"]),
    ] {
        let block = json!({"accounts": named});
        assert_eq!(
            shown(&rows, &block),
            ["claude-session", "claude-weekly"],
            "{block}"
        );
    }
    assert!(shown(&rows, &json!({"accounts": ["account:gone"]})).is_empty());
    assert_eq!(shown(&rows, &json!({})).len(), 2);
}

/// An account hidden by itself is left out of the merged row: the row shows
/// the tightest of the accounts left, and nothing with none left.
#[test]
fn an_account_hidden_by_itself_is_left_out_of_the_merged_row() {
    let rows = merged();
    let weekly = &rows[1];
    assert_eq!(weekly["tightest"], CODE);
    assert_eq!(weekly["usedPercent"], 95.0);
    let block = json!({"hiddenAccounts": [CODE]});
    let left = row_shown(weekly, &block).unwrap();
    assert_eq!(left["tightest"], DESK);
    assert_eq!(left["usedPercent"], 40.0);
    assert_eq!(left["status"], "normal");
    assert_eq!(left["account"], "desk@example.com");
    assert_eq!(left["parts"].as_array().unwrap().len(), 1);
    assert_eq!(left["accountId"], "claude:merged", "still the merged row");
    // The looser account hidden: the same figures, one account under them.
    let left = row_shown(weekly, &json!({"hiddenAccounts": [DESK]})).unwrap();
    assert_eq!(left["usedPercent"], 95.0);
    assert_eq!(left["parts"].as_array().unwrap().len(), 1);
    assert!(row_shown(weekly, &json!({"hiddenAccounts": [CODE, DESK]})).is_none());
}

/// Hiding the merged row and hiding an account are apart: one layout holds
/// both, and each means the same whichever way the accounts show.
#[test]
fn hiding_the_merged_row_and_hiding_an_account_do_not_touch_each_other() {
    let block = json!({"hiddenAccounts": ["claude:merged", DESK]});
    assert!(
        shown(&merged(), &block).is_empty(),
        "the merged row is hidden"
    );
    // Apart again: the account hidden before is hidden still, the other shows.
    let rows = apart();
    let left: Vec<_> = rows
        .iter()
        .filter_map(|row| row_shown(row, &block))
        .map(|row| row["accountId"].clone())
        .collect();
    assert_eq!(left, [json!(CODE), json!(CODE)]);
}

/// One window hidden, and the windows' order, hold across the switch both
/// ways, by whichever key the layout wrote while it showed the other way.
#[test]
fn a_hidden_window_and_the_order_hold_across_the_switch() {
    // Written apart: by an account's own key, its id, or the window alone.
    for key in [
        format!("{CODE}/claude-weekly"),
        "claude:desk-hash:claude-weekly".to_owned(),
        "claude-weekly".to_owned(),
    ] {
        let block = json!({"hiddenRows": [key]});
        assert_eq!(shown(&merged(), &block), ["claude-session"], "{block}");
    }
    // Written as one: by the merged row's key, which names every account's.
    let block = json!({"hiddenRows": ["claude-session"]});
    assert_eq!(shown(&merged(), &block), ["claude-weekly"]);
    assert_eq!(shown(&apart(), &block), ["claude-weekly", "claude-weekly"]);
    // A session key of one account does not hide another window.
    let block = json!({"hiddenRows": [format!("{CODE}/claude-session")]});
    assert_eq!(shown(&merged(), &block), ["claude-weekly"]);
}

/// The agent's number in the HUD follows the same rule: with the tightest
/// account hidden it is the other account's.
#[test]
fn the_huds_number_leaves_out_an_account_hidden_by_itself() {
    let snapshot = json!({"quotas": merged(), "billing": [], "providers": [], "sessions": [], "approvals": []});
    let view = |layout: Value| {
        let list = super::configured(&snapshot, "simple", &layout, 0, false);
        let vendor = list.into_iter().next().unwrap();
        (super::meter_label(&vendor, false), vendor.level.to_owned())
    };
    assert_eq!(view(json!({})), ("95%".into(), "critical".into()));
    assert_eq!(
        view(json!({"blocks": {"claude": {"hiddenAccounts": [CODE]}}})),
        ("40%".into(), "normal".into())
    );
    assert_eq!(
        view(json!({"blocks": {"claude": {"accounts": [DESK]}}})),
        ("95%".into(), "critical".into()),
        "named by one of its accounts, the merged row shows whole"
    );
}
