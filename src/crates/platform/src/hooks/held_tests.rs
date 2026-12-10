use super::*;
use std::cell::Cell;

/// Runs `ask` over a script of exchanges; returns its answer and how many
/// exchanges it made.
fn run(
    script: Vec<Result<Exchange, String>>,
    settle_after: Option<usize>,
) -> (Option<Value>, usize) {
    let mut script = script.into_iter();
    let calls = Cell::new(0);
    let looks = Cell::new(0);
    let answer = ask(
        true,
        || {
            looks.set(looks.get() + 1);
            settle_after.is_some_and(|after| looks.get() > after)
        },
        |_| {
            calls.set(calls.get() + 1);
            script.next().unwrap_or(Err("no app".into()))
        },
        Duration::ZERO,
    );
    (answer, calls.get())
}

#[test]
fn a_request_reaches_the_next_app_when_its_app_goes_away() {
    let (answer, calls) = run(
        vec![
            Ok(Exchange::Gone),
            Err("no app yet".into()),
            Err("no app yet".into()),
            Ok(Exchange::Answer(json!({"answer":"allow"}))),
        ],
        None,
    );
    assert_eq!(answer, Some(json!({"answer":"allow"})));
    assert_eq!(calls, 4);
}

#[test]
fn an_app_that_leaves_the_request_to_the_client_is_asked_once() {
    assert_eq!(run(vec![Ok(Exchange::Nothing)], None), (None, 1));
    // No app at all: nothing to wait for.
    assert_eq!(run(vec![Err("no app".into())], None), (None, 1));
}

#[test]
fn an_answer_in_the_clients_window_ends_the_wait_for_the_next_app() {
    let (answer, calls) = run(vec![Ok(Exchange::Gone)], Some(3));
    assert_eq!(answer, None);
    assert!(calls < 5, "stopped once settled, after {calls} attempts");
}

#[test]
fn an_older_app_that_closes_with_nothing_is_not_asked_forever() {
    let (answer, calls) = run((0..100).map(|_| Ok(Exchange::Gone)).collect(), None);
    assert_eq!(answer, None);
    assert_eq!(calls, RESENDS + 1);
}

#[test]
fn the_apps_no_answer_is_nothing_to_print() {
    assert!(matches!(reply(no_answer()), Exchange::Nothing));
    assert!(matches!(
        reply(json!({"decision":"allow"})),
        Exchange::Answer(_)
    ));
}
