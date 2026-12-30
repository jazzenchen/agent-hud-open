//! A plan's value at list prices, from the calls on this Mac and the
//! account's reported plan.
use super::*;

#[test]
fn an_accounts_plan_is_valued_from_its_providers_calls_and_kept_with_its_readings() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join(".claude/projects/p");
    fs::create_dir_all(&root).unwrap();
    let now = Utc::now().timestamp_millis();
    let iso = |at: i64| {
        DateTime::<Utc>::from_timestamp_millis(at)
            .unwrap()
            .to_rfc3339()
    };
    let id = "31111111-2222-3333-4444-555555555555";
    let call = |message: &str, model: &str, input: u64| {
        json!({"type":"assistant","sessionId":id,"timestamp":iso(now - 600_000),
            "message":{"id":message,"model":model,"role":"assistant","content":[{"type":"text","text":"Done."}],
            "usage":{"input_tokens":input,"output_tokens":100_000,"cache_creation_input_tokens":0,"cache_read_input_tokens":0}}})
    };
    fs::write(
        root.join(format!("{id}.jsonl")),
        format!(
            "{}\n{}\n",
            call("m1", "claude-opus-4-5", 1_000_000),
            call("m2", "claude-sonnet-4-5", 200_000)
        ),
    )
    .unwrap();
    let mut core = fixture(temp.path());
    core.set_account_projection(AccountProjection {
        accounts: vec![
            json!({"id":"claude:a","provider":"claude","label":"a@example.com","plan":"max_20x"}),
            json!({"id":"deepseek:a","provider":"deepseek","label":"d"}),
        ],
        quotas: vec![
            json!({"id":"claude:a:weekly","vendor":"claude","accountId":"claude:a","name":"Weekly",
                   "usedPercent":12.0,"observedAt":iso(now - 60_000),"resetAt":iso(now + 86_400_000),
                   "windowDurationSeconds":604_800}),
        ],
        ..Default::default()
    });
    let plan: Option<String> = core
        .database
        .as_ref()
        .unwrap()
        .query_row(
            "SELECT plan FROM quota_sample WHERE window_id='claude:a:weekly'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(
        plan.as_deref(),
        Some("claude.max20x"),
        "the reading keeps its plan"
    );
    core.request("snapshot", json!({})).unwrap();
    let value = core.request("plan_value", json!({})).unwrap();
    assert_eq!(value["kind"], "plan_value");
    assert_eq!(value["checked"], agent_hud_agents::plans::CHECKED);
    let accounts = value["accounts"].as_array().unwrap();
    assert_eq!(
        accounts.len(),
        1,
        "a provider without a plan catalog is left out"
    );
    let account = &accounts[0];
    assert_eq!(account["plan"]["name"], "Ultra");
    assert_eq!(account["plan"]["monthlyUSD"], 200.0);
    assert_eq!(account["free"], false);
    let usd = account["value"]["amounts"]["USD"].as_f64().unwrap();
    assert!(usd > 0.0, "{account}");
    assert!((account["ratio"].as_f64().unwrap() - usd / 200.0).abs() < 1e-9);
    assert_eq!(
        account["partial"], true,
        "the ledger begins inside the 30 days"
    );
    assert!(account["advice"].is_null(), "no completed cycles yet");
    assert!(account["unavailable"].is_null());
    assert_eq!(account["providerName"], "Claude");
    let models = account["models"].as_array().unwrap();
    assert_eq!(
        models.iter().map(|model| &model["id"]).collect::<Vec<_>>(),
        [
            "claude-model:claude-opus-4-5",
            "claude-model:claude-sonnet-4-5"
        ],
        "the provider's models, most used first"
    );
    assert_eq!(models[0]["tokens"], 1_100_000);
    assert!(models[0]["name"].as_str().unwrap().contains("Opus"));

    // A model the page hides is left out of the value; with every one
    // hidden there is none.
    let mut without = |hidden: Value| {
        core.request("plan_value", json!({ "hiddenModels": hidden }))
            .unwrap()["accounts"][0]
            .clone()
    };
    let sonnet = without(json!(["claude-model:claude-opus-4-5"]));
    let sonnet_usd = sonnet["value"]["amounts"]["USD"].as_f64().unwrap();
    assert!(sonnet_usd > 0.0 && sonnet_usd < usd, "{sonnet}");
    assert_eq!(sonnet["value"]["tokens"], 300_000);
    assert_eq!(
        sonnet["models"].as_array().unwrap().len(),
        2,
        "hidden models stay listed"
    );
    let none = without(json!([
        "claude-model:claude-opus-4-5",
        "claude-model:claude-sonnet-4-5"
    ]));
    assert!(none["value"].is_null() && none["ratio"].is_null(), "{none}");
    assert!(none["unavailable"].as_str().unwrap().contains("hidden"));
    assert!(core
        .request("plan_value", json!({"hiddenModels": "claude"}))
        .is_err());
}

#[test]
fn external_quota_keeps_the_reading_without_claiming_local_usage() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join(".claude/projects/p");
    fs::create_dir_all(&root).unwrap();
    let now = Utc::now().timestamp_millis();
    let id = "41111111-2222-3333-4444-555555555555";
    let call = json!({"type":"assistant","sessionId":id,"timestamp":iso(now-1_800_000),
        "message":{"id":"m1","model":"claude-opus-4-5","role":"assistant","content":[{"type":"text","text":"Done."}],
        "usage":{"input_tokens":1000,"output_tokens":100}}});
    fs::write(root.join(format!("{id}.jsonl")), format!("{call}\n")).unwrap();
    let mut core = fixture(temp.path());
    for (account, way) in [("a", "cli"), ("b", "external-file")] {
        // Simulate a restart copy that still has a consumerSource.
        let origin = json!({"id":way});
        core.set_account_projection(AccountProjection{
            accounts:vec![json!({"id":account,"provider":"claude","plan":"pro","readFrom":origin})],
            quotas:vec![json!({"id":format!("claude:{account}:claude-session"),"vendor":"claude",
                "accountId":account,"name":"Current session","usedPercent":60.0,"status":"normal",
                "observedAt":iso(now-60_000),"resetAt":iso(now+3_600_000),"windowDurationSeconds":18_000,
                "readFrom":origin,"consumerSource":"claude","modelFamilies":["claude"]})],
            ..Default::default()});
        let snapshot = core.request("snapshot", json!({})).unwrap();
        let row = &snapshot["quotas"][0];
        assert_eq!(row["accountId"], account);
        assert_eq!(row["usedPercent"], 60.0);
        let session = snapshot["sessions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["id"] == id)
            .unwrap();
        let local = way == "cli";
        assert_eq!(session["pctOfWindow"].is_number(), local);
        assert_eq!(row["metrics"]["consumed"]["used"].is_number(), local);
        assert_eq!(row["metrics"]["cost"].is_object(), local);
        let history = core.request("quota_history", json!({})).unwrap();
        let window = &history["windows"][0];
        assert_eq!(window["accountId"], account);
        assert_eq!(
            window["models"].as_array().unwrap().len(),
            usize::from(local)
        );
        let prices = core.request("price_list", json!({})).unwrap();
        assert_eq!(
            prices["plans"]
                .as_array()
                .unwrap()
                .iter()
                .any(|row| row["id"] == account),
            local
        );
        let plans = core.request("plan_value", json!({})).unwrap();
        assert_eq!(
            plans["accounts"].as_array().unwrap().len(),
            usize::from(local)
        );
    }
}

#[test]
fn a_free_tier_reads_as_free_with_no_multiple() {
    let temp = tempfile::tempdir().unwrap();
    let mut core = fixture(temp.path());
    core.set_account_projection(AccountProjection {
        accounts: vec![
            json!({"id":"copilot:a","provider":"copilot","label":"a","plan":"free"}),
            json!({"id":"cursor:b","provider":"cursor","label":"b","plan":"some_new_plan"}),
        ],
        ..Default::default()
    });
    core.request("snapshot", json!({})).unwrap();
    let value = core.request("plan_value", json!({})).unwrap();
    let account = |provider: &str| {
        value["accounts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|account| account["provider"] == provider)
            .cloned()
            .unwrap()
    };
    let copilot = account("copilot");
    assert_eq!(copilot["free"], true, "{copilot}");
    assert!(copilot["plan"].is_null() && copilot["ratio"].is_null() && copilot["advice"].is_null());
    let cursor = account("cursor");
    assert_eq!(cursor["free"], false, "an unknown plan stays unpriced");
    assert!(cursor["plan"].is_null());
}

/// Claude Code on DeepSeek's or Kimi's own API spends no Claude plan: the
/// value and the models under it leave those calls out, while Cursor, whose
/// plans sell several vendors' models, counts them.
#[test]
fn a_plan_that_sells_one_vendors_models_is_not_valued_from_the_others() {
    let temp = tempfile::tempdir().unwrap();
    let mut core = fixture(temp.path());
    let account = |provider: &str, plan: &str| json!({"id":format!("{provider}:a"),"provider":provider,"label":"a","plan":plan});
    core.set_account_projection(AccountProjection {
        accounts: vec![
            account("claude", "pro"),
            account("codex", "plus"),
            account("grok-bot", "SuperGrok"),
            account("cursor", "plus"),
            account("copilot", "pro"),
            account("antigravity", "Pro"),
        ],
        ..Default::default()
    });
    let now = Utc::now().timestamp_millis();
    // One client's calls an hour ago, by model, in millions of tokens, and
    // what its plan's account then reads.
    let mut value = |provider: &str, source: &str, calls: &[(&str, u64, u64)]| {
        let db = rusqlite::Connection::open_in_memory().unwrap();
        crate::database::schema(&db).unwrap();
        let events = calls
            .iter()
            .map(|(model, input, output)| metering::Event {
                key: (*model).into(),
                model: (*model).into(),
                at: now - 3_600_000,
                usage: Usage {
                    input: input * 1_000_000,
                    output: output * 1_000_000,
                    ..Usage::default()
                },
                ..Default::default()
            })
            .collect::<Vec<_>>();
        metering::write(&db, "logs/a.jsonl", source, &events).unwrap();
        let paths = ["logs/a.jsonl".to_string()];
        let regions = pricing::PriceRegions::default();
        core.meters.view = Some(metering::View::load(&db, &paths, now, &regions).unwrap());
        let answer = core.plan_value(json!({})).unwrap();
        let accounts = answer["accounts"].as_array().unwrap();
        let account = accounts.iter().find(|row| row["provider"] == provider);
        account.cloned().unwrap()
    };
    let models = |account: &Value| {
        let models = account["models"].as_array().unwrap().iter();
        models.map(|model| model["id"].clone()).collect::<Vec<_>>()
    };
    // 10M × $4 + 1M × $20 = $60, and 5M × $3 + 1M × $15 = $30.
    let opus = ("claude-opus-5-5", 10, 1);
    let kimi = ("kimi-k3", 5, 1);
    let deepseek = ("deepseek-flash", 100, 10);

    let claude = value("claude", "claude", &[opus, deepseek, kimi]);
    assert_eq!(claude["value"]["amounts"], json!({"USD": 60.0}));
    assert_eq!(claude["value"]["tokens"], 11_000_000);
    assert_eq!(claude["ratio"], 3.0, "$60 on the $20 plan");
    assert_eq!(models(&claude), ["claude-model:claude-opus-5-5"]);

    // With no call of its own the plan reads as unused, not as filtered.
    let unused = value("claude", "claude", &[deepseek]);
    assert!(unused["value"].is_null() && unused["ratio"].is_null());
    assert!(models(&unused).is_empty());
    let why = unused["unavailable"].as_str().unwrap();
    assert!(why.starts_with("No usage was recorded"), "{why}");

    // A model the catalog does not know may be the plan's: it still counts.
    let unknown = value("claude", "claude", &[opus, ("no-such-model", 1, 0)]);
    assert_eq!(unknown["value"]["tokens"], 12_000_000);
    assert_eq!(unknown["value"]["unpricedTokens"], 1_000_000);
    assert_eq!(models(&unknown).len(), 2);

    // Codex: 10M × $2 + 1M × $10 = $30. SuperGrok: 10M × $2 + 1M × $6 = $26.
    let codex = value("codex", "codex", &[("gpt-6-sol", 10, 1), kimi]);
    assert_eq!(codex["value"]["amounts"], json!({"USD": 30.0}));
    let grok = value("grok-bot", "grok-cli", &[("grok-4.5", 10, 1), kimi]);
    assert_eq!(grok["value"]["amounts"], json!({"USD": 26.0}));

    for provider in ["cursor", "copilot", "antigravity"] {
        let both = value(provider, provider, &[opus, kimi]);
        assert_eq!(both["value"]["amounts"], json!({"USD": 90.0}), "{provider}");
        assert_eq!(models(&both).len(), 2, "{provider}");
    }
}

#[test]
fn custom_subscription_monthly_prices_override_catalog_and_price_non_catalog_plans() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join(".claude/projects/p");
    fs::create_dir_all(&root).unwrap();
    let now = Utc::now().timestamp_millis();
    let iso = |at: i64| {
        DateTime::<Utc>::from_timestamp_millis(at)
            .unwrap()
            .to_rfc3339()
    };
    let id = "41111111-2222-3333-4444-555555555555";
    let call = json!({"type":"assistant","sessionId":id,"timestamp":iso(now - 600_000),
        "message":{"id":"m1","model":"claude-opus-4-5","role":"assistant","content":[{"type":"text","text":"Done."}],
        "usage":{"input_tokens":1_000_000,"output_tokens":100_000,"cache_creation_input_tokens":0,"cache_read_input_tokens":0}}});
    fs::write(root.join(format!("{id}.jsonl")), format!("{call}\n")).unwrap();
    let mut core = fixture(temp.path());
    core.set_account_projection(AccountProjection {
        accounts: vec![
            json!({"id":"claude:a","provider":"claude","label":"a@example.com","plan":"max_20x"}),
            json!({"id":"glm:a","provider":"glm","label":"coding@example.com","plan":"Pro"}),
        ],
        ..Default::default()
    });
    core.request("snapshot", json!({})).unwrap();

    // Custom USD price overrides the catalog $200/mo, and custom CNY price adds GLM to plan_value.
    core.request(
        "set_setting",
        json!({"key":"customPlanPrices","value":{
            "claude:a":{"currency":"USD","monthly":100.0},
            "glm:a":{"currency":"CNY","monthly":49.0}
        }}),
    )
    .unwrap();

    let value = core.request("plan_value", json!({})).unwrap();
    let accounts = value["accounts"].as_array().unwrap();
    assert_eq!(accounts.len(), 2);
    let claude = accounts.iter().find(|row| row["id"] == "claude:a").unwrap();
    assert_eq!(claude["monthlyPrice"]["currency"], "USD");
    assert_eq!(claude["monthlyPrice"]["amount"], 100.0);
    assert_eq!(claude["monthlyPrice"]["origin"], "custom");
    let usd = claude["value"]["amounts"]["USD"].as_f64().unwrap();
    assert!((claude["ratio"].as_f64().unwrap() - usd / 100.0).abs() < 1e-9);

    let glm = accounts.iter().find(|row| row["id"] == "glm:a").unwrap();
    assert_eq!(glm["monthlyPrice"]["currency"], "CNY");
    assert_eq!(glm["monthlyPrice"]["amount"], 49.0);
    assert_eq!(glm["monthlyPrice"]["origin"], "custom");
    assert_eq!(glm["free"], false);

    // Price list exposes both subscription accounts with their effective prices.
    let prices = core.request("price_list", json!({})).unwrap();
    let plans = prices["plans"].as_array().unwrap();
    assert_eq!(plans.len(), 2);
    assert!(plans
        .iter()
        .any(|row| row["id"] == "glm:a" && row["monthlyPrice"]["currency"] == "CNY"));

    // Reject invalid currency or negative monthly amounts.
    assert!(core
        .request(
            "set_setting",
            json!({"key":"customPlanPrices","value":{"glm:a":{"currency":"EUR","monthly":10.0}}})
        )
        .is_err());
    assert!(core
        .request(
            "set_setting",
            json!({"key":"customPlanPrices","value":{"glm:a":{"currency":"USD","monthly":-5.0}}})
        )
        .is_err());
}

#[test]
fn a_provider_price_keeps_its_own_editable_row_while_accounts_inherit_it() {
    let home = tempfile::tempdir().unwrap();
    let mut core = fixture(home.path());
    core.set_account_projection(AccountProjection {
        accounts: vec![
            json!({"id":"codex:one","provider":"codex","label":"one","plan":"Plus"}),
            json!({"id":"codex:two","provider":"codex","label":"two","plan":"Plus"}),
        ],
        ..Default::default()
    });
    core.request(
        "set_setting",
        json!({"key":"customPlanPrices","value":{
            "codex":{"currency":"USD","monthly":35},
            "codex:two":{"currency":"USD","monthly":75}
        }}),
    )
    .unwrap();
    let prices = core.request("price_list", json!({})).unwrap();
    let rows = prices["plans"].as_array().unwrap();
    let amount = |id: &str| {
        rows.iter()
            .find(|row| row["id"] == id)
            .and_then(|row| row["monthlyPrice"]["amount"].as_f64())
    };
    assert_eq!(amount("codex:one"), Some(35.0));
    assert_eq!(amount("codex:two"), Some(75.0));
    assert_eq!(amount("codex"), Some(35.0));
    assert_eq!(rows.len(), 3);
}

#[test]
fn an_unpriced_sibling_of_a_custom_plan_keeps_the_provider_shared() {
    let home = tempfile::tempdir().unwrap();
    let mut core = fixture(home.path());
    core.set_account_projection(AccountProjection {
        accounts: vec![
            json!({"id":"glm:one","provider":"glm","label":"one","plan":"Pro"}),
            json!({"id":"glm:two","provider":"glm","label":"two","plan":"Pro"}),
        ],
        ..Default::default()
    });
    core.request(
        "set_setting",
        json!({"key":"customPlanPrices","value":{
            "glm:one":{"currency":"USD","monthly":20}
        }}),
    )
    .unwrap();
    let value = core.request("plan_value", json!({})).unwrap();
    let accounts = value["accounts"].as_array().unwrap();
    assert_eq!(
        accounts.len(),
        2,
        "a price on one account must not hide its sibling"
    );
    assert!(accounts
        .iter()
        .all(|row| row["ratio"].is_null() && row["unavailable"].is_string()));
    assert_eq!(
        accounts
            .iter()
            .filter(|row| row["monthlyPrice"].is_null())
            .count(),
        1
    );
}

#[test]
fn official_codex_subscription_route_counts_toward_plan_value_and_catalog_pricing() {
    let temp = tempfile::tempdir().unwrap();
    let sessions = temp.path().join(".codex/sessions/2026/12/26");
    fs::create_dir_all(&sessions).unwrap();
    let now = Utc::now().timestamp_millis();
    let iso = |at: i64| {
        DateTime::<Utc>::from_timestamp_millis(at)
            .unwrap()
            .to_rfc3339()
    };
    let write_rollout = |file: &str, sid: &str, provider: &str, model: &str, input: u64| {
        let lines = [
            json!({"timestamp":iso(now - 600_000),"type":"session_meta","payload":{"id":sid,"cwd":"/work","model_provider":provider}}),
            json!({"timestamp":iso(now - 599_000),"type":"turn_context","payload":{"model":model}}),
            json!({"timestamp":iso(now - 598_000),"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":input,"cached_input_tokens":0,"output_tokens":100_000,"reasoning_output_tokens":0}}}}),
        ];
        fs::write(
            sessions.join(file),
            lines
                .iter()
                .map(|line| format!("{line}\n"))
                .collect::<String>(),
        )
        .unwrap();
    };
    write_rollout(
        "rollout-official.jsonl",
        "codex-sub-1",
        "chatgpt_http",
        "gpt-6.3-astra",
        1_000_000,
    );
    write_rollout(
        "rollout-relay.jsonl",
        "codex-relay-1",
        "relay.example.com",
        "gpt-6.3-astra",
        5_000_000,
    );

    let mut core = fixture(temp.path());
    core.set_account_projection(AccountProjection {
        accounts: vec![
            json!({"id":"codex:a","provider":"codex","label":"u@example.com","plan":"pro"}),
        ],
        services: vec![json!({
            "client": "codex",
            "provider": "OpenAI",
            "product": "subscription-route",
            "route": "chatgpt_http",
        })],
        ..Default::default()
    });
    core.request("snapshot", json!({})).unwrap();
    let value = core.request("plan_value", json!({})).unwrap();
    let codex = value["accounts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == "codex:a")
        .unwrap();
    assert!(codex["unavailable"].is_null(), "{codex}");
    assert_eq!(
        codex["value"]["tokens"], 1_100_000,
        "counts chatgpt_http, skips relay"
    );
    let usd = codex["value"]["amounts"]["USD"].as_f64().unwrap();
    assert!(usd > 0.0, "auto-priced from catalog: {codex}");
    assert!(codex["ratio"].as_f64().unwrap() > 0.0, "{codex}");

    let routed = sessions.join("rollout-official.jsonl");
    let relay = sessions.join("rollout-relay.jsonl");
    assert!(core.logs[&routed].list_cost_priced());
    assert!(core.logs[&relay].list_cost_priced());
    let subscription = core.accounts.clone();
    let mut changed = subscription.clone();
    changed.services.clear();
    core.set_account_projection(changed);
    assert!(
        !core.logs[&routed].list_cost_priced(),
        "removing a route invalidates even a fully priced session"
    );
    assert!(
        core.logs[&relay].list_cost_priced(),
        "unrelated routes stay current"
    );
    core.request("refresh", json!({})).unwrap();
    assert!(core.logs[&routed].costs.unwrap().unpriced_tokens > 0);
    let value = core.request("plan_value", json!({})).unwrap();
    assert!(value["accounts"][0]["ratio"].is_null(), "{value}");
    core.set_account_projection(subscription);
    assert!(!core.logs[&routed].list_cost_priced());
    core.request("refresh", json!({})).unwrap();
    assert_eq!(core.logs[&routed].costs.unwrap().unpriced_tokens, 0);

    // The provider changed while the app was closed. No new call or
    // successful quota reading will tell the new process to reprice it.
    drop(core);
    crate::pricing::set_subscription_routes(Default::default());
    let mut reopened = fixture(temp.path());
    reopened.request("refresh", json!({})).unwrap();
    assert!(
        reopened.logs[&routed].costs.unwrap().unpriced_tokens > 0,
        "a previous run's subscription price is not authoritative"
    );
}
