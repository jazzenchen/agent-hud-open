use super::*;

pub(super) const CODEX_WITHOUT_DESKTOP: Option<&str> = Some("cli");

// The Unix start route does not read a project catalog.
pub(super) fn mock_empty_codex_projects(_fixture: &StartFixture, _starts: &mut SessionStarts) {}

#[test]
fn a_kept_folder_is_offered_to_codex_wherever_it_is() {
    use super::kept::{folders, kept};
    let fixture = StartFixture::new();
    let starts = fixture.starts();
    // Outside the folders Claude Code trusts, and used by no session.
    let outside = fixture.root.join("outside");
    fs::create_dir_all(&outside).unwrap(); // plain directory
    let written = outside.to_string_lossy().into_owned();
    let offers = starts.offers_kept(&[], By::Agent, &kept(&[&written, "~/gone"]));
    assert_eq!(
        folders(&offers, Provider::Codex),
        std::slice::from_ref(&written)
    );
    assert!(folders(&offers, Provider::Claude).is_empty());
}
