//! Balance estimates from the same routed requests as the session ledger.
use super::*;

const HOST: &str = "pool.example.net";

fn relay(currency: &str, routes: &[&str]) -> AccountProjection {
    AccountProjection {
        services: vec![json!({
            "product":"relay", "provider":HOST, "consented":true, "clients":["codex"],
            "routes":[HOST,"pool"],
            "prices":{"currency":"USD","models":{"gpt-6-sol":[1.0,2.0,0.0,0.0]}}
        })],
        billing: vec![json!({
            "id":format!("relay:{HOST}"), "vendor":"relay", "relay":HOST, "clients":["codex"],
            "consumerRoutes":routes, "amount":5.60, "currency":currency, "available":true
        })],
        ..Default::default()
    }
}

fn history(home: &Path, provider: &str, ago: i64) {
    let root = home.join(".codex/sessions");
    fs::create_dir_all(&root).unwrap();
    let start = Utc::now().timestamp_millis() - ago;
    let mut log = String::new();
    let mut push = |offset, kind, payload| {
        let line = json!({"timestamp":iso(start+offset),"type":kind,"payload":payload});
        log.push_str(&format!("{line}\n"));
    };
    push(
        0,
        "session_meta",
        json!({"id":provider,"model_provider":provider,"cwd":"/project"}),
    );
    push(1, "turn_context", json!({"model":"gpt-6-sol"}));
    for n in 1..=4 {
        push(
            n * 2_000,
            "event_msg",
            json!({"type":"token_count","info":{
                "total_token_usage":{"input_tokens":n*1_000,"output_tokens":n*200}
            }}),
        );
    }
    fs::write(root.join(format!("rollout-{provider}.jsonl")), log).unwrap();
}

fn periods(core: &mut AgentHudCore) -> Value {
    let view = core.request("snapshot", json!({})).unwrap();
    let card = &view["billing"][0];
    assert_eq!(card["vendor"], "codex");
    assert!(card.get("consumerRoutes").is_none());
    card["metrics"]["periods"].clone()
}

#[test]
fn a_balances_spend_and_speed_follow_the_recorded_route_only() {
    let home = tempfile::tempdir().unwrap();
    for route in ["openai", "other", "pool"] {
        history(home.path(), route, 60_000);
    }
    let mut core = fixture(home.path());
    core.set_account_projection(relay("USD", &[HOST, "pool"]));
    let metrics = periods(&mut core);
    let day = &metrics["day"];
    assert_eq!(day["consumed"]["used"], 4_800);
    assert_eq!(day["cost"], json!({"currency":"USD","amount":0.0056}));
    assert_eq!(day["burnRate"]["perDay"], 0.0056);
    assert!(day["runsOutAt"].is_string());
    assert_eq!(day["replyRate"]["calls"], 3);
    assert_eq!(day["replyRate"]["tokensPerSecond"], 100.0);
    assert_eq!(metrics["week"]["cost"], day["cost"]);
    assert_eq!(metrics["month"]["cost"], day["cost"]);

    // Changing the link must take effect without any new log lines.
    core.set_account_projection(relay("USD", &[]));
    let unlinked = periods(&mut core);
    assert!(unlinked["day"]["consumed"].is_null());
    assert!(unlinked["day"]["replyRate"].is_null());
    core.set_account_projection(relay("CNY", &[HOST, "pool"]));
    let yuan = periods(&mut core);
    assert_eq!(yuan["day"]["consumed"]["used"], 4_800);
    assert!(yuan["day"]["cost"].is_null());
    assert!(yuan["day"]["runsOutAt"].is_null());
}

#[test]
fn a_shared_balance_follows_changed_and_removed_logs_without_mixing_other_routes() {
    let db = rusqlite::Connection::open_in_memory().unwrap();
    crate::database::schema(&db).unwrap();
    let now = Utc::now().timestamp_millis();
    let call = |model: &str, input| metering::Event {
        key: model.into(),
        model: model.into(),
        at: now - 10_000,
        usage: Usage {
            input,
            ..Default::default()
        },
        ..Default::default()
    };
    let claude = "logs/a.jsonl";
    let codex = "logs/b.jsonl";
    metering::write(
        &db,
        claude,
        "claude",
        &[
            call("gpt-6-sol#pool.example.net", 100),
            call("gpt-6-sol#pool", 2_000), // Codex's alias, unrelated here.
            call("gpt-6-sol#other.example.net", 3_000),
            call("gpt-6-sol", 4_000),
        ],
    )
    .unwrap();
    metering::write(&db, codex, "codex", &[call("gpt-6-sol#pool", 200)]).unwrap();
    let accounts = relay("USD", &[HOST, "pool"]);
    let paths = [claude.to_owned(), codex.to_owned()];
    let regions = pricing::PriceRegions::default();
    let mut view = metering::View::load(&db, &paths, now, &regions).unwrap();
    let mut cache = billing_metrics::Cache::default();
    let read = |cache: &billing_metrics::Cache| {
        let metrics = cache.metrics(&accounts.billing[0], now, &[], &HashMap::new());
        metrics["periods"]["day"]["consumed"]["used"].clone()
    };
    cache
        .prepare(&db, &view, &HashSet::new(), &accounts.billing, now)
        .unwrap();
    assert_eq!(read(&cache), 300);
    metering::write(&db, codex, "codex", &[call("gpt-6-sol#pool", 350)]).unwrap();
    let changed = HashSet::from([codex.to_owned()]);
    view.update(&db, &paths, &changed, now, &regions).unwrap();
    cache
        .prepare(&db, &view, &changed, &accounts.billing, now)
        .unwrap();
    assert_eq!(read(&cache), 450);
    let pending = HashMap::from([("codex", None)]);
    let partial = cache.metrics(&accounts.billing[0], now, &[], &pending);
    assert_eq!(partial["periods"]["day"]["coverage"]["complete"], false);
    assert!(partial["periods"]["day"]["consumed"].is_null());
    view.update(&db, &paths[..1], &changed, now, &regions)
        .unwrap();
    cache
        .prepare(&db, &view, &changed, &accounts.billing, now)
        .unwrap();
    assert_eq!(read(&cache), 100);
}

#[test]
fn a_harness_balance_still_requires_the_same_home_and_its_own_official_calls() {
    let db = rusqlite::Connection::open_in_memory().unwrap();
    crate::database::schema(&db).unwrap();
    let now = Utc::now().timestamp_millis();
    let call = |model: &str| metering::Event {
        key: model.into(),
        model: model.into(),
        at: now - 1_000,
        usage: Usage {
            input: 1_000_000,
            ..Default::default()
        },
        ..Default::default()
    };
    let home = tempfile::tempdir().unwrap();
    let roots = [(home.path().join("sessions"), "deepseek")];
    let paths = ["dsh".to_owned(), "codex".to_owned()];
    let official = "deepseek-v4-pro#deepseek-official";
    metering::write(
        &db,
        &paths[0],
        "deepseek",
        &[call(official), call("deepseek-v4-pro#pool.example.net")],
    )
    .unwrap();
    metering::write(&db, &paths[1], "codex", &[call(official)]).unwrap();
    let mut accounts = relay("USD", &[HOST, "pool"]);
    accounts.billing.push(json!({
        "vendor":"deepseek", "consumerHome":home.path(),
        "consumerRoutes":["deepseek-official"], "currency":"CNY"
    }));
    let view = metering::View::load(&db, &paths, now, &pricing::PriceRegions::default()).unwrap();
    let mut cache = billing_metrics::Cache::default();
    cache
        .prepare(&db, &view, &HashSet::new(), &accounts.billing, now)
        .unwrap();
    let day = |i: usize, roots: &[(PathBuf, &'static str)]| {
        cache.metrics(&accounts.billing[i], now, roots, &HashMap::new())["periods"]["day"].clone()
    };
    assert_eq!(day(0, &roots)["consumed"]["used"], 1_000_000);
    assert_eq!(day(1, &roots)["consumed"]["used"], 1_000_000);
    assert_eq!(day(1, &roots)["cost"]["currency"], "CNY");
    assert!(day(1, &[])["consumed"].is_null());
}

#[test]
fn a_quiet_day_keeps_the_week_and_changing_a_multiplier_reprices_existing_calls() {
    let home = tempfile::tempdir().unwrap();
    history(home.path(), "pool", 3 * 86_400_000);
    let mut core = fixture(home.path());
    let mut accounts = relay("USD", &[HOST, "pool"]);
    accounts.services[0]
        .as_object_mut()
        .unwrap()
        .remove("prices");
    core.set_account_projection(accounts);
    let unpriced = periods(&mut core);
    assert!(unpriced["day"]["cost"].is_null());
    assert!(unpriced["week"]["cost"].is_null());
    assert!(unpriced["week"]["runsOutAt"].is_null());
    assert_eq!(unpriced["week"]["consumed"]["used"], 4_800);
    let mut repriced = |factor: f64| {
        core.settings["relayMultipliers"] = json!({"pool":factor});
        core.apply_user_prices();
        let p = periods(&mut core);
        assert!(p["day"]["cost"].is_null());
        assert!(p["week"]["runsOutAt"].is_string());
        assert_eq!(p["week"]["cost"], p["month"]["cost"]);
        p["week"]["cost"]["amount"].as_f64().unwrap()
    };
    let full = repriced(1.0);
    assert!(full > 0.0);
    assert_eq!(repriced(0.5), full * 0.5);
}
