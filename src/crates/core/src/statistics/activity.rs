//! What the Statistics page reads beside the totals: the stretch before the
//! range, for comparing; the sessions that worked, in all, in each column and
//! for each client; what each column cost by model in US dollars; and when
//! each client and session last worked.
use super::load::Bucket;
use super::query::Total;
use crate::metering::CURRENCIES;
use crate::{iso, pricing};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};

type SessionKey<'a> = (&'a str, &'a str);

pub(super) struct Activity<'a> {
    /// Where the stretch before the range begins, when the loaded buckets
    /// reach back that far.
    pub(super) previous_from: Option<i64>,
    previous: Total,
    previous_sessions: BTreeSet<SessionKey<'a>>,
    sessions: BTreeSet<SessionKey<'a>>,
    column_sessions: Vec<BTreeSet<SessionKey<'a>>>,
    /// By model, in each of `CURRENCIES`, in pico units.
    column_costs: Vec<BTreeMap<&'a str, [i128; 2]>>,
    client_last: BTreeMap<&'a str, i64>,
    session_last: BTreeMap<SessionKey<'a>, i64>,
    /// Each log's session, where it is a sub-agent's or worker's log: its
    /// tokens count toward the session it works for, not a session of its own.
    roots: &'a HashMap<String, String>,
}

impl<'a> Activity<'a> {
    pub(super) fn new(
        columns: usize,
        previous_from: Option<i64>,
        roots: &'a HashMap<String, String>,
    ) -> Self {
        Self {
            previous_from,
            previous: Total::default(),
            previous_sessions: BTreeSet::new(),
            sessions: BTreeSet::new(),
            column_sessions: vec![BTreeSet::new(); columns],
            column_costs: vec![BTreeMap::new(); columns],
            client_last: BTreeMap::new(),
            session_last: BTreeMap::new(),
            roots,
        }
    }

    /// A bucket in the stretch before the range.
    pub(super) fn before(&mut self, b: &'a Bucket, count: u64, cost: Option<&pricing::ModelCost>) {
        self.previous.add(b, count, cost);
        if count > 0 {
            let session = self.session(b);
            self.previous_sessions.insert(session);
        }
    }

    /// A bucket in the range, in `column`, of the model `id`, from a log of
    /// the session whose row stands under `listed`.
    pub(super) fn within(
        &mut self,
        column: usize,
        b: &'a Bucket,
        listed: &'a str,
        id: &'a str,
        count: u64,
        cost: Option<&pricing::ModelCost>,
    ) {
        if count == 0 {
            return;
        }
        let key = (b.source.as_str(), listed);
        let session = self.session(b);
        self.sessions.insert(session);
        self.column_sessions[column].insert(session);
        let costs = self.column_costs[column].entry(id).or_default();
        if let Some(cost) = cost {
            for (sum, currency) in costs.iter_mut().zip(CURRENCIES) {
                if cost.currency == currency {
                    *sum = sum.saturating_add(cost.amount_pico);
                }
            }
        }
        let last = self.client_last.entry(&b.source).or_default();
        *last = (*last).max(b.at);
        let last = self.session_last.entry(key).or_default();
        *last = (*last).max(b.at);
    }

    /// The session a bucket counts toward: its log's, or the one its log
    /// works for.
    fn session(&self, b: &'a Bucket) -> SessionKey<'a> {
        let roots: &'a HashMap<String, String> = self.roots;
        (
            &b.source,
            roots
                .get(&b.contribution)
                .map_or(&b.contribution, |root| root),
        )
    }

    pub(super) fn session_count(&self) -> usize {
        self.sessions.len()
    }

    /// The stretch before the range as the totals are written, with its
    /// sessions; null where the loaded buckets do not reach it.
    pub(super) fn previous_json(&self) -> Value {
        match self.previous_from {
            None => Value::Null,
            Some(from) => {
                let mut value = self.previous.json();
                value["from"] = json!(iso(from));
                value["sessionCount"] = json!(self.previous_sessions.len());
                value
            }
        }
    }

    /// Writes a column's sessions and its cost into its `bucket`: in US
    /// dollars, in all and by model, and the same in yuan where any of it is
    /// priced in yuan.
    pub(super) fn write_column(&self, column: usize, bucket: &mut Value) {
        let costs = &self.column_costs[column];
        let rounded = |pico: i128| {
            let micro = if pico >= 0 {
                pico.saturating_add(500_000) / 1_000_000
            } else {
                pico.saturating_sub(500_000) / 1_000_000
            };
            micro as f64 / 1e6
        };
        bucket["sessions"] = json!(self.column_sessions[column].len());
        for (index, currency) in CURRENCIES.into_iter().enumerate() {
            let models = costs
                .iter()
                .filter(|(_, value)| value[index] > 0)
                .map(|(id, value)| (*id, rounded(value[index])))
                .collect::<BTreeMap<_, _>>();
            if index > 0 && models.is_empty() {
                continue;
            }
            let sum = costs
                .values()
                .fold(0_i128, |acc, value| acc.saturating_add(value[index]));
            bucket[format!("cost{currency}")] = json!(rounded(sum));
            bucket[format!("modelCosts{currency}")] = json!(models);
        }
    }

    /// A client's sessions in the range and when it last worked.
    pub(super) fn client(&self, source: &str) -> (usize, Value) {
        (
            self.sessions.iter().filter(|(s, _)| *s == source).count(),
            self.client_last
                .get(source)
                .map_or(Value::Null, |at| json!(iso(*at))),
        )
    }

    /// When a session last worked in the range.
    pub(super) fn session_last(&self, source: &str, path: &str) -> Value {
        self.session_last
            .get(&(source, path))
            .map_or(Value::Null, |at| json!(iso(*at)))
    }
}
