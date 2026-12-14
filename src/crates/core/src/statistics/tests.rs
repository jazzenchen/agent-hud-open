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
