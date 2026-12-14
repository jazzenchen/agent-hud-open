use super::*;
use crate::deepseek_plugin as plugin;
use crate::hud_tools::{Client, Places, SkillState};
use std::{collections::HashMap, fs};

const APP: &str = "/Applications/Agent HUD.app/Contents/MacOS/Agent HUD";

/// A computer with Harness's shared home and DSH Desktop's own, as that app
/// leaves it: the app's patch is in its profile, none in its home.
struct Computer {
    _root: tempfile::TempDir,
    places: Places,
    shared: PathBuf,
    desktop: PathBuf,
}

fn computer() -> Computer {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().to_path_buf();
    let environment = HashMap::new();
    let shared = home.join(".dsh");
    let desktop = crate::os::app_support(&home, &environment).join("dsh-desktop/harness");
    for folder in [
        shared.join("profiles/desktop"),
        desktop.join("profiles/desktop"),
    ] {
        fs::create_dir_all(folder).unwrap(); // plain directory: Harness's own
    }
    Computer {
        places: Places::new(&home, &environment),
        _root: root,
        shared,
        desktop,
    }
}

fn text(home: &Path) -> String {
    fs::read_to_string(patch_file(home)).unwrap_or_default()
}

fn row() -> (&'static Path, &'static Path) {
    (Path::new("new/agent-hud.mjs"), Path::new("new/channel"))
}

#[test]
fn a_desktop_apps_home_counts_once_the_app_has_run() {
    let computer = computer();
    assert_eq!(
        computer.places.deepseek_homes(),
        [computer.shared.clone(), computer.desktop.clone()]
    );
    fs::remove_dir_all(&computer.shared).unwrap();
    assert_eq!(
        computer.places.deepseek_homes(),
        vec![computer.desktop.clone()]
    );
    fs::remove_dir_all(computer.desktop.join("profiles")).unwrap();
    assert_eq!(
        computer.places.deepseek_homes(),
        vec![computer.shared.clone()],
        "with neither, the one Harness would make"
    );
}

#[test]
fn both_blocks_and_the_skill_go_into_every_home_and_come_out_again() {
    let Computer {
        places,
        shared,
        desktop,
        _root,
    } = computer();
    let (file, channel) = row();
    let client = Client::DeepSeek;
    assert!(client.set_server(&places, Some(Path::new(APP))).unwrap());
    assert!(plugin::set_row(&places, Some((file, channel))).unwrap());
    assert!(client.add_skill(&places).unwrap());
    assert_eq!(text(&shared), text(&desktop));
    assert!(text(&desktop).contains(APP) && text(&desktop).contains("new/channel"));
    assert!(client.listed(&places) && plugin::installed_as(&places, file, channel));
    assert_eq!(client.skill_state(&places), SkillState::Current);

    // One home without them, as when the app was put in after Agent HUD.
    fs::remove_file(patch_file(&desktop)).unwrap();
    fs::remove_dir_all(desktop.join("skills")).unwrap();
    assert!(!client.listed(&places) && client.listed_somewhere(&places));
    assert!(!plugin::installed(&places) && plugin::installed_somewhere(&places));
    assert_eq!(client.skill_state(&places), SkillState::Missing);

    client.set_server(&places, None).unwrap();
    plugin::set_row(&places, None).unwrap();
    client.remove_skill(&places).unwrap();
    assert!(!client.listed_somewhere(&places) && !plugin::installed_somewhere(&places));
    assert!(text(&shared).is_empty() && text(&desktop).is_empty());
}

/// Open #266: the person copied the blocks into the profile of DSH Desktop,
/// and the next version's module has another name.
#[test]
fn blocks_copied_into_a_profile_give_way_to_the_homes_own() {
    let Computer {
        places,
        shared,
        desktop,
        _root,
    } = computer();
    let old = Path::new("old/agent-hud-000000000000.mjs");
    let (file, channel) = row();
    let client = Client::DeepSeek;
    fs::remove_dir_all(desktop.join("profiles")).unwrap();
    plugin::set_row(&places, Some((old, Path::new("old/channel")))).unwrap();
    client.set_server(&places, Some(Path::new(APP))).unwrap();
    let profile = desktop.join("profiles/desktop").join(PATCH);
    fs::create_dir_all(profile.parent().unwrap()).unwrap(); // plain directory: Harness's own
    let own = "# mine\n- id: ui-chat\n  config:\n    transcriptView: detailed\n";
    fs::write(&profile, format!("{own}{}", text(&shared))).unwrap();

    assert!(plugin::set_row(&places, Some((file, channel))).unwrap());
    assert!(client.set_server(&places, Some(Path::new(APP))).unwrap());
    assert_eq!(fs::read_to_string(&profile).unwrap(), own);
    assert!(client.listed(&places) && text(&desktop).contains(APP));
    assert!(plugin::installed_as(&places, file, channel));
    assert!(!text(&desktop).contains("old/"));
    assert!(!plugin::set_row(&places, Some((file, channel))).unwrap());

    // A profile that held only the copy is left a list Harness starts with.
    fs::write(&profile, text(&shared)).unwrap();
    assert!(!plugin::installed_as(&places, file, channel), "loads twice");
    plugin::set_row(&places, Some((file, channel))).unwrap();
    client.set_server(&places, Some(Path::new(APP))).unwrap();
    assert_eq!(fs::read_to_string(&profile).unwrap(), "[]\n");
}

#[test]
fn a_row_without_markers_in_a_profile_is_not_loaded_a_second_time() {
    let Computer {
        places,
        shared,
        desktop,
        _root,
    } = computer();
    let profile = desktop.join("profiles/desktop").join(PATCH);
    let foreign =
        "- insert:\n    - id: agent-hud-plugin-mine\n      name: \"/somewhere/else.mjs\"\n";
    fs::write(&profile, foreign).unwrap();
    let error = plugin::set_row(&places, Some(row())).unwrap_err();
    assert!(
        error.contains("by hand") && error.contains("profiles"),
        "{error}"
    );
    assert!(text(&desktop).is_empty());
    assert_eq!(fs::read_to_string(&profile).unwrap(), foreign);
    assert!(
        text(&shared).contains("new/channel"),
        "the other home has it all the same"
    );
    assert!(plugin::set_row(&places, None).is_err());
    assert!(text(&shared).is_empty());
    assert_eq!(fs::read_to_string(&profile).unwrap(), foreign);
}
