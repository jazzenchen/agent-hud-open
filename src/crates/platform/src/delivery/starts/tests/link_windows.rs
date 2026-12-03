//! A directory junction, which is how a cloud drive's mirror folder is often
//! reached, names the folder it points at.
use super::*;

#[test]
fn a_folder_reached_through_a_junction_is_the_folder_it_names() {
    let fixture = StartFixture::new();
    let starts = fixture.starts();
    let project = fixture.home().join("project");
    let link = fixture.home().join("link-to-project");
    crate::os::link_folder(&link, &project).unwrap();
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
