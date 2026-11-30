//! Statistics drawn from the ledger, asked the way the Usage page asks.
use super::*;

#[test]
fn every_query_at_a_revision_answers_as_it_would_alone() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join(".claude/projects/p");
    fs::create_dir_all(&root).unwrap();
    let now = Utc::now().timestamp_millis();
    let (hour, day) = (3_600_000i64, 86_400_000i64);
    let iso = |at: i64| {
        DateTime::<Utc>::from_timestamp_millis(at)
            .unwrap()
            .to_rfc3339()
    };
    // Sessions of different ages, the oldest beyond a year.
    let ages = [hour, 2 * day, 20 * day, 45 * day, 200 * day, 380 * day];
    for (index, age) in ages.iter().enumerate() {
        let id = format!("3111111{index}-2222-3333-4444-555555555555");
        let model = ["claude-opus-4-5", "claude-sonnet-4-5"][index % 2];
        let prompt = json!({"type":"user","sessionId":id,"uuid":"p","timestamp":iso(now - age - 1_000),
            "message":{"role":"user","content":"Go on."}});
        // The second call sends the whole prompt again: the cache lapsed.
        let call = |message: &str, at: i64| {
            json!({"type":"assistant","sessionId":id,"timestamp":iso(at),
                "message":{"id":message,"model":model,"role":"assistant","content":[{"type":"text","text":"Done."}],
                "usage":{"input_tokens":1_000,"output_tokens":500,"cache_creation_input_tokens":20_000,"cache_read_input_tokens":0}}})
        };
        fs::write(
            root.join(format!("{id}.jsonl")),
            format!(
                "{prompt}\n{}\n{}\n",
                call("m1", now - age),
                call("m2", now - age + 60_000)
            ),
        )
        .unwrap();
    }
    let mut core = fixture(temp.path());
    core.request("snapshot", json!({})).unwrap();
    let range = |from: i64, to: i64, bucket: i64, extra: Value| {
        let mut query = json!({"from":iso(from),"to":iso(to),"bucketMinutes":bucket,
            "tokenKinds":["input","output","cacheWrite"],"costKinds":"all","timeZone":"UTC"});
        query
            .as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        query
    };
    let queries = [
        range(now - 30 * day, now, 1440, json!({})),
        range(now - 370 * day, now, 1440, json!({})),
        range(now - 30 * day, now, 1440, json!({"providers":["claude"]})),
        range(
            now - 30 * day,
            now,
            1440,
            json!({"models":["claude-model:claude-opus-4-5"]}),
        ),
        range(now - 90 * day, now, 1440, json!({})),
        range(now - 7 * day, now, 60, json!({})),
        range(
            now - 200 * day - 12 * hour,
            now - 199 * day - 12 * hour,
            60,
            json!({}),
        ),
        range(now - 365 * day, now, 1440, json!({})),
    ];
    let ask = |core: &mut AgentHudCore, query: &Value| {
        let mut value = core.request("statistics", query.clone()).unwrap();
        value.as_object_mut().unwrap().remove("generatedAt");
        value
    };
    let first = queries
        .iter()
        .map(|query| ask(&mut core, query))
        .collect::<Vec<_>>();
    // Asked again, the answers come from the cache.
    let again = queries
        .iter()
        .map(|query| ask(&mut core, query))
        .collect::<Vec<_>>();
    let revision = &first[0]["dataRevision"];
    for (index, query) in queries.iter().enumerate() {
        assert_eq!(&first[index]["dataRevision"], revision, "one revision");
        core.statistics.cache = Default::default();
        let alone = ask(&mut core, query);
        assert_eq!(first[index], alone, "{query}");
        assert_eq!(again[index], alone, "{query}");
    }
    assert!(
        first[0]["totals"]["selectedTokens"].as_u64().unwrap() > 0
            && first[1]["providers"][0]["recachedCost"].is_number(),
        "{}",
        first[1]
    );
    assert!(first[0]["previous"].is_object(), "the month before");
    assert!(first[4]["previous"].is_object(), "the quarter before");
    assert!(first[1]["previous"].is_null(), "no year before");
    assert!(
        first[6]["totals"]["selectedTokens"].as_u64().unwrap() > 0,
        "the day picked"
    );
}

#[test]
fn mausbot_history_and_authorized_sessions_share_the_same_token_ledger() {
    let temp = tempfile::tempdir().unwrap();
    let mut core = fixture(temp.path());
    let now = Utc::now().timestamp_millis();
    let id = "mausbot:boss/thread";
    let row = json!({
        "id":id,"source":"mausbot","clientId":"mausbot","title":"Visible",
        "updatedAt":crate::iso(now - 3_600_000),"state":"idle"
    });
    let turn = |session: &str, input: u64, cost: Option<f64>| crate::mausbot::Turn {
        session: session.into(),
        id: "turn".into(),
        model: "group/implementation".into(),
        started: now - 3_601_000,
        ended: now - 3_600_000,
        tokens: crate::Usage {
            input,
            read: 5,
            output: 1,
            ..Default::default()
        },
        context: None,
        cost,
    };
    let mut data = crate::mausbot::Data {
        enabled: true,
        detected: true,
        sessions: vec![row],
        turns: Some(
            vec![
                turn(id, 10, None),
                turn("mausbot:boss/removed", 20, Some(0.0)),
            ]
            .into(),
        ),
    };
    let turns = data.turns.as_deref().unwrap();
    let recent = crate::mausbot::recent(turns, now).unwrap();
    assert_eq!(
        recent,
        json!({"tokens":42,"costs":{"USD":0.0},"unpricedTokens":16})
    );
    assert!(crate::mausbot::recent(turns, now - 3_600_001).is_none());
    assert!(crate::mausbot::recent(turns, now - 3_600_000 + 86_400_000).is_none());
    data.apply_usage();
    core.set_mausbot(data);
    let snapshot = core.request("snapshot", json!({})).unwrap();
    let sources = snapshot["providers"].as_array().unwrap();
    let mut provider = sources.iter().filter(|row| row["id"] == "mausbot");
    assert_eq!(provider.next().unwrap()["recent"]["tokens"], 42);
    assert!(provider.next().is_none());
    let sessions = snapshot["sessions"].as_array().unwrap();
    assert_eq!(
        sessions.iter().find(|row| row["id"] == id).unwrap()["tokens"],
        16
    );
    let query = json!({
        "from":crate::iso(now - 86_400_000),"to":crate::iso(now),
        "providers":["mausbot"],"timeZone":"UTC",
        "tokenKinds":["input","output","cacheRead","cacheWrite","reasoning"]
    });
    let stats = core.request("statistics", query.clone()).unwrap();
    assert_eq!(stats["totals"]["selectedTokens"], 42);
    assert_eq!(stats["totals"]["cost"]["amounts"]["USD"], 0.0);
    assert_eq!(stats["totals"]["cost"]["unpricedTokens"], 16);
    assert_eq!(
        stats["providers"][0]["topSessions"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let list = core
        .request("sessions", json!({"source":"mausbot","scope":"all"}))
        .unwrap();
    assert_eq!(list["total"], 1);
    assert_eq!(list["items"][0]["tokens"], 16);
    assert!(list["items"][0]["cost"].is_null());
    let detail = core.request("session_detail", json!({"id":id})).unwrap();
    assert_eq!(detail["turns"][0]["total"], 16);

    let model = "mausbot-model:group/implementation";
    let list = core.request("price_list", json!({})).unwrap();
    let row = &list["models"][0];
    assert_eq!(row["customKey"], model);
    assert_eq!(row["client"], "MausBot");
    assert_eq!(row["tokens"], 42);
    assert!(row["price"].is_null());
    core.request(
        "set_setting",
        json!({
            "key": "customPrices", "value": {
                (model): {"currency":"CNY","input":2.0,"output":3.0,"cacheRead":1.0}
            }
        }),
    )
    .unwrap();
    let list = core.request("price_list", json!({})).unwrap();
    assert_eq!(list["models"][0]["price"]["origin"], "custom");
    assert!(crate::pricing::price_quote("deepseek-model:group/implementation#magpie").is_none());
    let priced = core.request("statistics", query.clone()).unwrap();
    assert_eq!(priced["totals"]["cost"]["amounts"]["CNY"], 0.000028);
    assert_eq!(priced["totals"]["cost"]["amounts"]["USD"], 0.0);
    core.set_mausbot(Default::default());
    let after = core.request("statistics", query).unwrap();
    assert_eq!(after["totals"]["selectedTokens"], 0);
}
