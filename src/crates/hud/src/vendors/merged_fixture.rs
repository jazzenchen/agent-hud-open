//! The same Claude rows drive both HUDs. The account engine's tests
//! verify that merging the individual windows produces these exact rows.
use serde_json::Value;

pub const CODE: &str = "account:code";
pub const DESK: &str = "account:desk";

fn rows(kind: &str) -> Vec<Value> {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../packages/protocol/test/merged-quotas.json"
    ))
    .unwrap();
    fixture[kind].as_array().unwrap().clone()
}

pub fn apart() -> Vec<Value> {
    rows("apart")
}

pub fn merged() -> Vec<Value> {
    rows("merged")
}
