//! A rule's small files, which are read on POSIX systems alone.
use super::*;

/// A rule reads only a small plain file of the client's own folder,
/// which the callback's environment may name.
#[test]
fn a_rule_reads_only_a_small_file_of_the_clients_folder() {
    const LOCKS: Location = Location::home(&["KIMI_CODE_HOME"], &[".kimi-code"], "locks");
    let root = tempfile::tempdir().unwrap();
    let (home, moved) = (root.path().join("home"), root.path().join("moved"));
    let (own, named) = (home.join(".kimi-code/locks"), moved.join("locks"));
    for folder in [&own, &named] {
        std::fs::create_dir_all(folder.join("folder.lock")).unwrap(); // plain directory
    }
    std::fs::write(own.join("a.lock"), "own").unwrap();
    std::fs::write(named.join("a.lock"), "named").unwrap();
    std::fs::write(home.join(".kimi-code/secret"), "no").unwrap();
    std::fs::write(own.join("full.lock"), vec![b'x'; FILE_LIMIT as usize]).unwrap();
    std::fs::write(own.join("large.lock"), vec![b'x'; FILE_LIMIT as usize + 1]).unwrap();
    std::os::unix::fs::symlink(own.join("a.lock"), own.join("link.lock")).unwrap();
    let read = |env: &[(&str, &Path)], name: &str| {
        let env = (env.iter())
            .map(|(key, value)| (key.to_string(), value.to_string_lossy().into_owned()))
            .collect();
        let computer = Computer {
            home: Some(&home),
            env: &env,
        };
        let text = computer.file(&LOCKS, name);
        text.map(|text| String::from_utf8(text).unwrap())
    };
    assert_eq!(read(&[], "a.lock").as_deref(), Some("own"));
    let there = [("KIMI_CODE_HOME", moved.as_path())];
    assert_eq!(read(&there, "a.lock").as_deref(), Some("named"));
    assert!(read(&[], "full.lock").is_some());
    for name in [
        "large.lock",
        "link.lock",
        "folder.lock",
        "none.lock",
        "../secret",
        "..",
        "",
    ] {
        assert_eq!(read(&[], name), None, "{name}");
    }
    let homeless = Computer {
        home: None,
        env: &HashMap::new(),
    };
    assert_eq!(homeless.file(&LOCKS, "a.lock"), None);
}
