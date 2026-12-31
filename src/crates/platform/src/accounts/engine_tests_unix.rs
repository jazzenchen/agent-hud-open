//! What dropping an engine does to the process behind it.
use super::*;
use std::{
    collections::{HashMap, HashSet},
    sync::atomic::AtomicBool,
};

fn context(directory: &Path) -> AccountContext {
    AccountContext {
        page_reader: Default::default(),
        hook_reviews: Default::default(),
        home: directory.join("home"),
        data_dir: directory.join("data"),
        env: std::env::vars().collect(),
        account_homes: HashMap::new(),
        http: reqwest::blocking::Client::new(),
        children: Arc::new(Mutex::new(Vec::new())),
        cancelled: Arc::new(AtomicBool::new(false)),
        copilot_consent: Arc::new(AtomicBool::new(false)),
        grok_bot_consent: Arc::new(AtomicBool::new(false)),
        relay_consent: Arc::new(Mutex::new(HashSet::new())),
        quota_levels: Arc::new(Mutex::new(HashMap::new())),
        quota_sources: Arc::new(Mutex::new(HashMap::new())),
        paces: Arc::new(Mutex::new(HashMap::new())),
        accounts_together: Arc::new(Mutex::new(HashSet::new())),
        routes: Arc::new(Mutex::new(Vec::new())),
        trial_web: None,
        occasion: Default::default(),
    }
}

fn engine(directory: &tempfile::TempDir, script: &str, env: &[(&str, String)]) -> Engine {
    Engine::start(
        &context(directory.path()),
        Path::new("/bin/sh"),
        &["-c", script],
        &directory.path().join("engines"),
        env,
    )
    .unwrap()
}

/// Claude Code saves its configuration by writing a temporary file and
/// renaming it over the old one; killed between the two, it left the
/// temporary file behind in the home folder.
#[test]
fn a_dropped_engine_finishes_saving_its_own_files() {
    let directory = tempfile::tempdir().unwrap();
    let saved = directory.path().join("saved");
    let engine = engine(
        &directory,
        r#"cat >/dev/null; printf done >"$SAVED""#,
        &[("SAVED", saved.to_string_lossy().into_owned())],
    );
    drop(engine);
    assert_eq!(fs::read(&saved).ok().as_deref(), Some(&b"done"[..]));
}

/// An engine that stays on anyway is still stopped, and within its goodbye.
#[test]
fn an_engine_that_ignores_the_end_of_its_input_is_killed() {
    let directory = tempfile::tempdir().unwrap();
    let engine = engine(&directory, "sleep 60", &[]);
    let child = Arc::clone(&engine.child);
    let started = Instant::now();
    drop(engine);
    assert!(started.elapsed() < GOODBYE * 2, "{:?}", started.elapsed());
    assert!(matches!(
        child
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .try_wait(),
        Ok(Some(_))
    ));
}
