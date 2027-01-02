use super::*;
use crate::iso;
use crate::Usage;
use query::QUARTER;

#[test]
fn a_clients_cache_reads_share_its_price_and_re_caching_costs_at_list() {
    let to = 1_790_000_000_000i64 / QUARTER * QUARTER;
    let query =
        Query::parse(&json!({"from": iso(to - DAY), "to": iso(to), "timeZone": "UTC"})).unwrap();
    let bucket = |model: &str, at: i64, tokens: Usage| load::Bucket {
        contribution: "/logs/s.jsonl".into(),
        source: "claude".into(),
        model: model.into(),
        at,
        tokens,
    };
    let used = Usage {
        input: 1_000_000,
        read: 4_000_000,
        output: 100_000,
        ..Usage::default()
    };
    let data = Data {
        revision: 0,
        from: to - 30 * DAY,
        rows: vec![
            bucket("claude-opus-4-5", to - 2 * QUARTER, used),
            bucket("no-such-model", to - 2 * QUARTER, used),
            bucket("claude-opus-4-5", to - 3 * DAY, used),
        ],
        models: BTreeMap::new(),
        bounds: HashMap::new(),
        unknown: Vec::new(),
        recached: vec![
            (
                to - QUARTER,
                "claude".into(),
                "claude-opus-4-5".into(),
                200_000,
                200_000,
            ),
            (
                to - 3 * DAY,
                "claude".into(),
                "claude-opus-4-5".into(),
                1_000_000,
                0,
            ),
        ],
        recached_from: to - 30 * DAY,
        kept: Default::default(),
    };
    let spent = spending(&query, &data, &Default::default())["claude"];
    let (share, recached) = (spent.read_share, spent.recached.map(|(_, pico)| pico));
    let price = |tokens: pricing::PriceTokens| {
        pricing::cost_at(
            "claude",
            "claude-opus-4-5",
            &tokens,
            false,
            pricing::Region::International,
            None,
        )
        .unwrap()
        .amount_pico
    };
    let all = price(crate::metering::price_tokens(used));
    let read = price(pricing::PriceTokens {
        cache_read: used.read,
        ..Default::default()
    });
    assert!(
        (share.unwrap() - read as f64 / all as f64).abs() < 1e-12,
        "the unpriced model and older days leave it alone"
    );
    assert_eq!(
        recached,
        Some(price(pricing::PriceTokens {
            tokens_in: 200_000,
            cache_write: 200_000,
            ..Default::default()
        }))
    );
    assert!(!spending(
        &query,
        &Data {
            rows: Vec::new(),
            recached: Vec::new(),
            ..data
        },
        &Default::default()
    )
    .contains_key("claude"));
}

#[test]
fn a_range_counts_its_sessions_compares_with_the_stretch_before_and_prices_each_column() {
    let to = 1_790_000_000_000i64 / QUARTER * QUARTER;
    let query = Query::parse(
        &json!({"from": iso(to - DAY), "to": iso(to), "bucketMinutes": 60, "timeZone": "UTC"}),
    )
    .unwrap();
    let used = Usage {
        input: 100_000,
        output: 10_000,
        ..Usage::default()
    };
    let bucket = |path: &str, at: i64| load::Bucket {
        contribution: path.into(),
        source: "claude".into(),
        model: "claude-opus-4-5".into(),
        at,
        tokens: used,
    };
    let data = Data {
        revision: 0,
        from: to - 30 * DAY,
        rows: vec![
            bucket("/logs/a.jsonl", to - 3 * QUARTER),
            bucket("/logs/b.jsonl", to - 2 * QUARTER),
            bucket("/logs/a.jsonl", to - DAY - 4 * QUARTER),
            // A sub-agent's log, which counts toward a's session.
            bucket("/logs/a/agent-1.jsonl", to - QUARTER),
        ],
        models: BTreeMap::new(),
        bounds: HashMap::from([("claude".to_string(), (to - 30 * DAY, to))]),
        unknown: Vec::new(),
        recached: Vec::new(),
        recached_from: to - 30 * DAY,
        kept: Default::default(),
    };
    let ctx = Context {
        pending: Vec::new(),
        available: BTreeSet::from(["claude".to_string()]),
        observed: Some(to),
        storage: None,
        revision: 0,
        regions: pricing::PriceRegions::default(),
        custom_plan_providers: BTreeSet::new(),
    };
    let report = build(
        &query,
        &data,
        &ctx,
        |path| Some(json!({"id": path})),
        |path| {
            path.starts_with("/logs/a/")
                .then(|| "/logs/a.jsonl".to_string())
        },
        |_| None,
    )
    .unwrap();
    assert_eq!(report["sessionCount"], 2);
    assert_eq!(report["previous"]["sessionCount"], 1, "the day before");
    assert_eq!(
        report["previous"]["selectedTokens"],
        used.input + used.output
    );
    let last = report["buckets"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .clone();
    assert_eq!(last["sessions"], 2);
    assert!(last["costUSD"].as_f64().unwrap() > 0.0, "{last}");
    assert!(
        last["modelCostsUSD"]["claude-model:claude-opus-4-5"]
            .as_f64()
            .unwrap()
            > 0.0
    );
    let claude = &report["providers"][0];
    assert_eq!(claude["sessionCount"], 2);
    assert_eq!(claude["lastAt"], iso(to - QUARTER));
    assert!(claude["topSessions"][0]["lastAt"].is_string());
    assert_eq!(
        report["heatmap"]["from"],
        iso(to - 7 * DAY),
        "a week at least"
    );

    let late = Data {
        bounds: HashMap::from([("claude".to_string(), (to - 12 * 3_600_000, to))]),
        rows: Vec::new(),
        ..data
    };
    assert!(
        build(&query, &late, &ctx, |_| None, |_| None, |_| None).unwrap()["previous"].is_null(),
        "no comparison with a stretch the record had not reached"
    );
    let data = Data {
        bounds: HashMap::from([("claude".to_string(), (to - 30 * DAY, to))]),
        ..late
    };
    let month =
        Query::parse(&json!({"from": iso(to - 30 * DAY), "to": iso(to), "timeZone": "UTC"}))
            .unwrap();
    let report = build(&month, &data, &ctx, |_| None, |_| None, |_| None).unwrap();
    assert!(
        report["previous"].is_null(),
        "the month before is not loaded"
    );
    assert_eq!(report["heatmap"]["from"], iso(to - 30 * DAY));
}

/// A kept load brought up to date reads what a whole load would: calls added
/// now, a call of days ago rewritten, a log the selection gained and one it
/// lost, and the re-cached prompts after them.
#[test]
fn a_followed_load_reads_what_a_whole_load_would() {
    use crate::metering::{write, write_marks, Event, Mark};
    use agent_hud_agents::transcript::metering::MarkKind;
    let db = rusqlite::Connection::open_in_memory().unwrap();
    crate::database::schema(&db).unwrap();
    let now = Utc::now().timestamp_millis();
    let call = |key: &str, at: i64, input: u64, read: u64| Event {
        key: key.into(),
        model: "claude-sonnet-4-5".into(),
        at,
        usage: Usage {
            input,
            read,
            output: 5,
            ..Usage::default()
        },
        ..Event::default()
    };
    let calls = |path: &str, start: i64| {
        let events = (0..12)
            .map(|index| {
                let read = if index % 4 == 3 { 0 } else { 3_000 };
                call(&format!("k{index}"), start + index * 600_000, 2_000, read)
            })
            .collect::<Vec<_>>();
        write(&db, path, "claude", &events).unwrap();
        let prompt = Mark {
            at: start,
            kind: MarkKind::Prompt,
        };
        write_marks(&db, path, &[prompt]).unwrap();
    };
    calls("/logs/a.jsonl", now - 3 * DAY);
    calls("/logs/b.jsonl", now - 2 * DAY);
    let from = floor(now - 60 * DAY);
    let mut paths = vec!["/logs/a.jsonl".to_string(), "/logs/b.jsonl".to_string()];
    let mut kept = load::load(&db, &paths, 1, from).unwrap();
    kept.recache(&db, &paths, from).unwrap();

    let same = |kept: &mut Data, paths: &[String], revision: u64| {
        assert!(kept.follow(&db, paths, revision).unwrap(), "followed");
        kept.recache(&db, paths, from).unwrap();
        let mut whole = load::load(&db, paths, revision, from).unwrap();
        whole.recache(&db, paths, from).unwrap();
        let rows = |data: &Data| {
            let mut rows = data
                .rows
                .iter()
                .map(|r| (r.contribution.clone(), r.model.clone(), r.at, r.tokens))
                .collect::<Vec<_>>();
            rows.sort_by(|a, b| (&a.0, &a.1, a.2).cmp(&(&b.0, &b.1, b.2)));
            rows
        };
        assert_eq!(rows(kept), rows(&whole));
        assert_eq!(kept.unknown, whole.unknown);
        assert_eq!(kept.recached, whole.recached);
        assert_eq!(kept.bounds, whole.bounds);
        let firsts = |data: &Data| {
            data.models
                .values()
                .map(|m| (m.id.clone(), m.first))
                .collect::<Vec<_>>()
        };
        assert_eq!(firsts(kept), firsts(&whole));
        assert_eq!(kept.revision, revision);
    };
    // Calls added now, one with no model, and one of a's from days ago
    // rewritten: it lapses the cache of the call after it.
    let mut added = call("k20", now - 60_000, 900, 0);
    added.model = String::new();
    write(
        &db,
        "/logs/a.jsonl",
        "claude",
        &[call("k12", now - 120_000, 2_000, 3_000), added],
    )
    .unwrap();
    write(
        &db,
        "/logs/a.jsonl",
        "claude",
        &[call("k5", now - 3 * DAY + 3_000_000, 50, 0)],
    )
    .unwrap();
    same(&mut kept, &paths, 2);
    // Nothing written: the revision moves, the load stays.
    same(&mut kept, &paths, 3);
    // A log the selection gains, with calls from before the others'.
    calls("/logs/c.jsonl", now - 5 * DAY);
    paths.push("/logs/c.jsonl".into());
    same(&mut kept, &paths, 4);
    // And one it loses.
    paths.retain(|path| path != "/logs/b.jsonl");
    same(&mut kept, &paths, 5);
}

/// A month of calls: a plan is worth what the clients it covers spent through
/// their own sign-in, and a lower bound where part of that is not known.
#[test]
fn a_plans_use_follows_the_plan_values_rules() {
    let to = 1_790_000_000_000i64 / QUARTER * QUARTER;
    let from = to - 30 * DAY;
    pricing::set_route_prices(HashMap::from([(
        "relay.example.com".to_string(),
        pricing::RoutePrices {
            currency: "USD".into(),
            models: HashMap::from([("claude-opus-4-5".to_string(), [2_000_000, 0, 0, 0])]),
        },
    )]));
    let bucket = |source: &str, model: &str, input: u64, output: u64| load::Bucket {
        contribution: format!("/logs/{source}.jsonl"),
        source: source.into(),
        model: model.into(),
        at: to - 2 * QUARTER,
        tokens: Usage {
            input,
            output,
            ..Usage::default()
        },
    };
    const M: u64 = 1_000_000;
    let data = |rows: Vec<load::Bucket>, first: i64| Data {
        revision: 0,
        from,
        rows,
        models: BTreeMap::new(),
        bounds: HashMap::from([
            ("claude".to_string(), (first, to)),
            ("grok-cli".to_string(), (to - DAY, to)),
        ]),
        unknown: Vec::new(),
        recached: Vec::new(),
        recached_from: from,
        kept: Default::default(),
    };
    let rows = || {
        vec![
            // 10M × $5 + 1M × $25 = $75 on the Claude plan.
            bucket("claude", "claude-opus-4-5", 10 * M, M),
            // 10M × $2 = $20, paid to the relay.
            bucket("claude", "claude-opus-4-5#relay.example.com", 10 * M, 0),
            // 15M × $2 + 2.5M × $6 = $45 on SuperGrok, whose account is Grok Bot's.
            bucket("grok-cli", "grok-4.5", 15 * M, 2_500_000),
        ]
    };
    let context = |pending| Context {
        pending,
        available: BTreeSet::from(["claude".to_string(), "grok-cli".to_string()]),
        observed: Some(to),
        storage: None,
        revision: 0,
        regions: pricing::PriceRegions::default(),
        custom_plan_providers: BTreeSet::new(),
    };
    let ask = |extra: Value| {
        let mut params = json!({"from": iso(from), "to": iso(to), "timeZone": "UTC"});
        for (key, value) in extra.as_object().unwrap() {
            params[key.as_str()] = value.clone();
        }
        Query::parse(&params).unwrap()
    };
    let report = |query: &Query, data: &Data, ctx: &Context| {
        build(query, data, ctx, |_| None, |_| None, |_| None).unwrap()
    };
    let plan = |report: &Value, provider: &str| {
        report["planUse"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["provider"] == provider)
            .cloned()
            .unwrap_or(Value::Null)
    };
    let all = ask(json!({}));
    let ctx = context(Vec::new());
    let known = data(rows(), from - DAY);
    let answer = report(&all, &known, &ctx);

    let claude = plan(&answer, "claude");
    assert_eq!(claude["usd"], 75.0, "without the relay's $20");
    assert_eq!(claude["tokens"], 11 * M);
    let series = claude["series"].as_array().unwrap();
    assert_eq!(series.len(), answer["buckets"].as_array().unwrap().len());
    assert_eq!(series.last().unwrap(), 75.0);
    assert_eq!(
        answer["providers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["id"] == "claude")
            .unwrap()["cost"]["amounts"]["USD"],
        95.0,
        "the client's own cost still counts every call"
    );
    let grok = plan(&answer, "grok-bot");
    assert_eq!(grok["usd"], 45.0, "Grok Build spends SuperGrok");
    // Grok's own record is a day old, but the ledger covers the range.
    assert_eq!(
        (&claude["partial"], &grok["partial"]),
        (&json!(false), &json!(false))
    );
    assert_eq!(plan(&answer, "codex")["tokens"], 0);

    // The page's agent filter: a plan is asked for by any client it covers.
    let only = report(&ask(json!({"providers": ["grok-cli"]})), &known, &ctx);
    assert_eq!(plan(&only, "grok-bot")["usd"], 45.0);
    assert!(plan(&only, "claude").is_null());

    // Lower bounds: a ledger that begins inside the range, for every plan...
    let short = report(&all, &data(rows(), from + 10 * DAY), &ctx);
    assert_eq!(plan(&short, "claude")["partial"], true);
    // ...but not one that begins on its first day;
    let first_day = report(&all, &data(rows(), from + DAY), &ctx);
    assert_eq!(plan(&first_day, "claude")["partial"], false);
    // a client's logs still being read, for its plan only;
    let reading = context(vec![("claude".to_string(), Some(from + DAY))]);
    let mut answer = report(&all, &known, &reading);
    assert_eq!(plan(&answer, "claude")["partial"], true);
    assert_eq!(plan(&answer, "grok-bot")["partial"], false);
    // which a kept answer drops once they are read;
    refresh_times(&mut answer, &all, &known, &ctx);
    assert_eq!(plan(&answer, "claude")["partial"], false);
    let older = context(vec![("claude".to_string(), Some(from - DAY))]);
    assert_eq!(
        plan(&report(&all, &known, &older), "claude")["partial"],
        false
    );
    // and a call with no price, unless it went through a relay.
    let mut unpriced = rows();
    unpriced.push(bucket("grok-cli", "no-such-model", M, 0));
    unpriced.push(bucket("claude", "no-such-model#relay.example.com", M, 0));
    let answer = report(&all, &data(unpriced, from - DAY), &ctx);
    assert_eq!(plan(&answer, "grok-bot")["partial"], true);
    assert_eq!(plan(&answer, "claude")["partial"], false);
    // A price in yuan is not converted, so it leaves the dollars short too.
    pricing::set_user_prices(pricing::UserPrices {
        custom: HashMap::from([("yuan-model".to_string(), ("CNY".into(), [1_000_000; 4]))]),
        ..Default::default()
    });
    let mut yuan = rows();
    yuan.push(bucket("grok-cli", "yuan-model", M, 0));
    let grok = plan(&report(&all, &data(yuan, from - DAY), &ctx), "grok-bot");
    assert_eq!(
        (&grok["usd"], &grok["partial"]),
        (&json!(45.0), &json!(true))
    );
}

/// Claude Code on DeepSeek's own API spends no Claude plan: a plan that sells
/// one vendor's models leaves another's out, one that sells several counts all.
#[test]
fn a_plan_that_sells_one_vendors_models_leaves_out_the_others() {
    const M: u64 = 1_000_000;
    // 21:30 in Beijing, when DeepSeek's prices are off their peak.
    let to = 1_790_000_000_000i64 / QUARTER * QUARTER;
    let from = to - 30 * DAY;
    let bucket = |source: &str, model: &str, at: i64, input: u64, output: u64| load::Bucket {
        contribution: format!("/logs/{source}.jsonl"),
        source: source.into(),
        model: model.into(),
        at,
        tokens: Usage {
            input: input * M,
            output: output * M,
            ..Usage::default()
        },
    };
    let (today, before) = (to - 2 * QUARTER, to - DAY - 2 * QUARTER);
    // 10M × $4 + 1M × $20 = $60, and 100M × $0.15 + 10M × $0.60 = $21.
    let opus = |source: &str, at| bucket(source, "claude-opus-5-5", at, 10, 1);
    let deepseek = |source: &str, at| bucket(source, "deepseek-flash[1m]", at, 100, 10);
    let report = |rows: Vec<load::Bucket>| {
        let query = Query::parse(
            &json!({"from": iso(from), "to": iso(to), "bucketMinutes": 1440, "timeZone": "UTC"}),
        )
        .unwrap();
        let sources = rows.iter().map(|row| row.source.clone());
        let ctx = Context {
            pending: Vec::new(),
            available: sources.clone().collect(),
            observed: Some(to),
            storage: None,
            revision: 0,
            // Claude Code reaches GLM on its platform in China, in yuan.
            regions: pricing::PriceRegions::new(
                &[json!({"client":"Claude","provider":"GLM","product":"plan","region":"china"})],
                &[],
            ),
            custom_plan_providers: Default::default(),
        };
        let data = Data {
            revision: 0,
            from,
            bounds: sources.map(|source| (source, (from - DAY, to))).collect(),
            rows,
            models: BTreeMap::new(),
            unknown: Vec::new(),
            recached: Vec::new(),
            recached_from: from,
            kept: Default::default(),
        };
        build(&query, &data, &ctx, |_| None, |_| None, |_| None).unwrap()
    };
    let row = |report: &Value, list: &str, key: &str, id: &str| {
        let rows = report[list].as_array().unwrap();
        rows.iter().find(|row| row[key] == id).cloned().unwrap()
    };
    let plan = |report: &Value, provider: &str| {
        let plan = row(report, "planUse", "provider", provider);
        (
            plan["usd"].as_f64().unwrap(),
            plan["tokens"].as_u64().unwrap() / M,
            plan["partial"].as_bool().unwrap(),
        )
    };

    // A day of both, after a day on DeepSeek alone.
    let answer = report(vec![
        opus("claude", today),
        deepseek("claude", today),
        deepseek("claude", before),
    ]);
    assert_eq!(plan(&answer, "claude"), (60.0, 11, false));
    let series = row(&answer, "planUse", "provider", "claude")["series"].clone();
    let days = series.as_array().unwrap();
    assert_eq!(days[days.len() - 2..], [json!(0.0), json!(60.0)]);
    // Everything spent still shows in the totals and on the client.
    assert_eq!(answer["totals"]["cost"]["amounts"]["USD"], 102.0);
    let client = row(&answer, "providers", "id", "claude");
    assert_eq!(client["cost"]["amounts"]["USD"], 102.0);

    // Another vendor's price in yuan does not leave the plan's dollars short.
    let yuan = report(vec![
        opus("claude", today),
        bucket("claude", "glm-5.3", today, 1, 0),
    ]);
    assert_eq!(yuan["totals"]["cost"]["amounts"]["CNY"], 8.0);
    assert_eq!(plan(&yuan, "claude"), (60.0, 11, false));

    // A model the catalog does not know may be the plan's: it still counts.
    let unknown = report(vec![
        opus("claude", today),
        bucket("claude", "no-such-model", today, 1, 0),
    ]);
    assert_eq!(plan(&unknown, "claude"), (60.0, 12, true));

    // Codex: 10M × $2 + 1M × $10 = $30. SuperGrok: 10M × $2 + 1M × $6 = $26.
    let own = report(vec![
        bucket("codex", "gpt-6-sol", today, 10, 1),
        deepseek("codex", today),
        bucket("grok-cli", "grok-4.5", today, 10, 1),
        deepseek("grok-cli", today),
    ]);
    assert_eq!(plan(&own, "codex"), (30.0, 11, false));
    assert_eq!(plan(&own, "grok-bot"), (26.0, 11, false));

    // These sell several vendors' models, so both calls are the plan's.
    for provider in ["cursor", "copilot", "antigravity"] {
        let both = report(vec![opus(provider, today), deepseek(provider, today)]);
        assert_eq!(plan(&both, provider), (81.0, 121, false), "{provider}");
    }
}

#[test]
fn column_costs_accumulate_exact_picodollars_without_float_drift() {
    let to = 1_790_000_000_000i64 / QUARTER * QUARTER;
    let from = to - 2 * 3_600_000;
    let query = Query::parse(
        &json!({"from": iso(from), "to": iso(to), "bucketMinutes": 60, "timeZone": "UTC"}),
    )
    .unwrap();
    // claude-haiku-5-5 output rate is $0.50 / 1M tokens = 500_000 pico per token.
    // 7 buckets × 1 output token = 3_500_000 pico = $0.0000035 -> rounds to $0.000004.
    // Summing 7 × (500_000.0 / 1e12) in f64 drifts to 3.4999999999999995e-6 -> $0.000003.
    let mut rows: Vec<load::Bucket> = (0..7)
        .map(|index| load::Bucket {
            contribution: format!("/logs/s{index}.jsonl"),
            source: "claude".into(),
            model: "claude-haiku-5-5".into(),
            at: from + QUARTER,
            tokens: Usage {
                output: 1,
                ..Usage::default()
            },
        })
        .collect();
    // Second hour: 249 output tokens = 124_500_000 pico = $0.0001245 -> rounds to $0.000125.
    rows.push(load::Bucket {
        contribution: "/logs/s-mid.jsonl".into(),
        source: "claude".into(),
        model: "claude-haiku-5-5".into(),
        at: from + 3_600_000 + QUARTER,
        tokens: Usage {
            output: 249,
            ..Usage::default()
        },
    });
    let data = Data {
        revision: 0,
        from: to - 30 * DAY,
        rows,
        models: BTreeMap::new(),
        bounds: HashMap::from([("claude".to_string(), (to - 30 * DAY, to))]),
        unknown: Vec::new(),
        recached: Vec::new(),
        recached_from: to - 30 * DAY,
        kept: Default::default(),
    };
    let ctx = Context {
        pending: Vec::new(),
        available: BTreeSet::from(["claude".to_string()]),
        observed: Some(to),
        storage: None,
        revision: 0,
        regions: pricing::PriceRegions::default(),
        custom_plan_providers: BTreeSet::new(),
    };
    let report = build(&query, &data, &ctx, |_| None, |_| None, |_| None).unwrap();
    let buckets = report["buckets"].as_array().unwrap();
    assert_eq!(buckets[0]["costUSD"], 0.000004);
    assert_eq!(
        buckets[0]["modelCostsUSD"]["claude-model:claude-haiku-5-5"],
        0.000004
    );
    assert_eq!(buckets[1]["costUSD"], 0.000125);
    assert_eq!(
        buckets[1]["modelCostsUSD"]["claude-model:claude-haiku-5-5"],
        0.000125
    );
}
