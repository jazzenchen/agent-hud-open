use super::*;

#[test]
fn a_manual_balance_can_use_a_hud_mark_without_inventing_api_usage() {
    let temp = tempfile::tempdir().unwrap();
    let mut core = crate::AgentHudCore::new(vec![], temp.path().join("app"));
    let id = "relay:127.0.0.1:43210";
    let host = "127.0.0.1:43210";
    let second_id = "relay:127.0.0.1:43211";
    let readings = |agents: Vec<&str>, quotas: Vec<Value>| AccountProjection {
        quotas,
        services: vec![json!({
            "product": "relay",
            "provider": host,
            "manual": true,
            "consented": true,
            "clients": agents,
            "routes": [host],
            "balance": {"label": "Qwen", "amount": 14.44, "currency": "CNY"}
        })],
        billing: vec![json!({
            "id": id,
            "vendor": "relay",
            "relay": host,
            "clients": agents,
            "consumerRoutes": [host],
            "label": "Qwen",
            "amount": 14.44,
            "currency": "CNY",
            "available": true
        })],
        ..Default::default()
    };
    core.set_account_projection(readings(vec![], vec![]));
    assert_eq!(
        core.request("snapshot", json!({})).unwrap()["billing"],
        json!([])
    );

    let view = core
        .request("set_api_profile", json!({"id": id, "hudAgent": "qwen"}))
        .unwrap();
    assert_eq!(view["billing"][0]["vendor"], "qwen");
    assert_eq!(view["billing"][0]["amount"], 14.44);
    assert_eq!(view["billing"][0]["standalone"], true);
    assert!(view["billing"][0]["metrics"].is_null());
    assert_eq!(view["relays"][0]["agents"], json!([]));
    assert_eq!(view["apis"][0]["usedBy"], json!([]));

    // Unknown agents and duplicate marks are rejected in Core.
    assert!(core
        .request(
            "set_api_profile",
            json!({"id": id, "hudAgent": "unknown-app"})
        )
        .is_err());
    assert!(core
        .request(
            "set_api_profile",
            json!({"id": second_id, "hudAgent": "qwen"})
        )
        .is_err());

    let renamed = core
        .request("set_api_profile", json!({"id": id, "name": "Mine"}))
        .unwrap();
    assert_eq!(renamed["billing"][0]["label"], "Mine");

    // A real quota on the chosen mark takes precedence without duplicating it.
    core.set_account_projection(readings(
        vec![],
        vec![json!({
            "vendor": "qwen",
            "id": "5h",
            "name": "5h",
            "status": "normal",
            "usedPercent": 12
        })],
    ));
    assert_eq!(
        core.request("snapshot", json!({})).unwrap()["billing"],
        json!([])
    );

    // Once a real client uses the relay, the standalone row steps aside.
    core.set_account_projection(readings(vec!["pi"], vec![]));
    let linked = core.request("snapshot", json!({})).unwrap();
    assert_eq!(linked["billing"].as_array().unwrap().len(), 1);
    assert_eq!(linked["billing"][0]["vendor"], "pi");
    assert!(linked["billing"][0]["standalone"].is_null());

    // Clearing the mark removes the standalone row.
    core.set_account_projection(readings(vec![], vec![]));
    let removed = core
        .request("set_api_profile", json!({"id": id, "hudAgent": null}))
        .unwrap();
    assert_eq!(removed["billing"], json!([]));
}

#[test]
fn a_relays_balance_shows_under_each_agent_that_uses_it() {
    let relay = json!({"id": "relay:pool.example.net", "vendor": "relay", "relay": "pool.example.net",
        "clients": ["claude"], "consumerRoutes": ["pool.example.net"], "amount": 8.0, "currency": "USD"});
    let users = HashMap::from([(
        "pool.example.net".to_string(),
        vec!["claude".to_string(), "pi".to_string()],
    )]);
    let rows = under_agents(&relay, &users);
    assert_eq!(
        rows.iter()
            .map(|row| (
                row["vendor"].clone(),
                row["id"].clone(),
                row["amount"].clone()
            ))
            .collect::<Vec<_>>(),
        [
            (
                json!("claude"),
                json!("relay:claude:pool.example.net"),
                json!(8.0)
            ),
            (json!("pi"), json!("relay:pi:pool.example.net"), json!(8.0)),
        ]
    );
    assert!(rows[0]["clients"].is_null());
    assert!(
        under_agents(&relay, &HashMap::new()).is_empty(),
        "no agent uses it"
    );
    let own = json!({"id": "deepseek:a:CNY", "vendor": "deepseek", "amount": 1.0});
    assert_eq!(under_agents(&own, &users), std::slice::from_ref(&own));
}
