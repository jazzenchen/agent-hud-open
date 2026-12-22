//! Whether Claude Code starts a background job in a folder, as tried on
//! 2026-12-17 (2.1.346) in a trusted repository, a folder of it, and a
//! repository of its own inside it.
use super::*;
use serde_json::json;

struct Home {
    _temp: tempfile::TempDir,
    config: StartConfig,
}

impl Home {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().join("home");
        let config = StartConfig {
            claude_config: home.join(".claude"),
            home,
            ..crate::delivery::fixtures::StartFixture::new().config()
        };
        Self {
            _temp: temp,
            config,
        }
    }
    fn folder(&self, path: &str) -> PathBuf {
        let folder = self.config.home.join(path);
        fs::create_dir_all(&folder).unwrap(); // plain directory
        folder
    }
    /// A repository at `path`.
    fn repository(&self, path: &str) -> PathBuf {
        self.folder(&format!("{path}/.git"));
        self.config.home.join(path)
    }
    /// Claude Code's global configuration at `file`, with `said` of each folder.
    fn says(&self, file: &Path, said: &[(&Path, bool)]) {
        let mut projects = serde_json::Map::new();
        for (folder, trusted) in said {
            let entry = json!({"hasTrustDialogAccepted": trusted});
            projects.insert(folder.to_string_lossy().into(), entry);
        }
        fs::create_dir_all(file.parent().unwrap()).unwrap(); // plain directory
        fs::write(file, json!({"projects": projects}).to_string()).unwrap();
    }
    fn global(&self) -> PathBuf {
        self.config.home.join(".claude.json")
    }
}

#[test]
fn a_trusted_repository_counts_in_its_own_folders_only() {
    let home = Home::new();
    let all = home.repository("all");
    let inside = home.folder("all/tmp");
    let own = home.repository("all/open");
    home.says(&home.global(), &[(&all, true), (&own, false)]);
    assert!(trusted(&home.config, &all));
    assert!(trusted(&home.config, &inside));
    // A repository of its own, which Claude Code has not been trusted in.
    assert!(!trusted(&home.config, &own));
    assert!(!trusted(&home.config, &home.folder("all/open/sub")));
    let other = home.repository("other");
    assert!(!trusted(&home.config, &other));
}

#[test]
fn the_home_folder_and_an_unread_configuration_are_never_trusted() {
    let home = Home::new();
    let project = home.repository("project");
    assert!(!trusted(&home.config, &project), "no configuration");
    let folder = home.config.home.clone();
    home.says(&home.global(), &[(&folder, true), (&project, true)]);
    assert!(!trusted(&home.config, &folder));
    assert!(trusted(&home.config, &project));
    fs::write(home.global(), "{").unwrap();
    assert!(!trusted(&home.config, &project));
}

#[test]
fn claude_codes_own_folder_elsewhere_keeps_its_configuration_inside() {
    let mut home = Home::new();
    let project = home.repository("project");
    home.config.claude_config = home.folder("elsewhere");
    home.says(&home.global(), &[(&project, true)]);
    assert!(!trusted(&home.config, &project));
    home.says(
        &home.config.claude_config.join(".claude.json"),
        &[(&project, true)],
    );
    assert!(trusted(&home.config, &project));
}

#[test]
fn a_hud_task_keeps_its_trusted_start_directory_on_resume() {
    let mut home = Home::new();
    home.config.task_root = home.folder("tasks");
    let root = home.folder("tasks/claude");
    let job = home.folder("tasks/claude/11111111-2222-4333-8444-555555555555");
    assert!(!trusted(&home.config, &job));
    home.says(&home.global(), &[(&root, true)]);
    assert!(trusted(&home.config, &job));
    assert!(!trusted(&home.config, &home.folder("tasks/claude/other")));
    fs::create_dir(job.join(".git")).unwrap();
    assert!(!trusted(&home.config, &job));
}
