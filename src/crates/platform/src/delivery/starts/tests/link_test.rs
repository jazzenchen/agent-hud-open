//! The same offered-folder rules apply to Windows junctions and Unix symlinks.
use super::*;
#[cfg(windows)]
use crate::os::link_folder;
#[cfg(unix)]
#[path = "link_unix.rs"]
mod unix;
#[cfg(unix)]
use unix::link_folder;

#[test]
fn a_folder_reached_through_a_link_is_the_folder_it_names() {
    let fixture = StartFixture::new();
    let starts = fixture.starts();
    let project = fixture.home().join("project");
    let link = fixture.home().join("link-to-project");
    link_folder(&link, &project).unwrap();
    let offered = starts.written(&project);
    let through = starts.written(&link);
    assert_ne!(through, offered);
    assert_eq!(
        starts
            .offered_named(&through, std::slice::from_ref(&offered))
            .as_deref(),
        Some(offered.as_str())
    );
}

/// A link, or a `..`, that leads out of every offered folder names none of
/// them, so it cannot start a session somewhere that was not offered.
#[test]
fn a_link_leading_elsewhere_is_not_an_offered_folder() {
    let fixture = StartFixture::new();
    let starts = fixture.starts();
    let outside = fixture.home().join("outside");
    std::fs::create_dir_all(&outside).unwrap(); // plain directory
    let away = fixture.home().join("project-but-not");
    link_folder(&away, &outside).unwrap();
    let offered = starts.written(&fixture.home().join("project"));
    let climbed = fixture.home().join("project").join("..").join("outside");
    for spelling in [
        starts.written(&away),
        climbed.to_string_lossy().into_owned(),
    ] {
        assert_eq!(
            starts.offered_named(&spelling, std::slice::from_ref(&offered)),
            None,
            "{spelling} is not the offered folder"
        );
    }
}
