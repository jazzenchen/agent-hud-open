//! The folders the person keeps for starts (`offers_kept`).
use super::*;

pub(super) fn kept(folders: &[&str]) -> Vec<String> {
    folders.iter().map(|folder| (*folder).to_owned()).collect()
}

pub(super) fn folders(offers: &[StartOffer], provider: Provider) -> Vec<String> {
    offers
        .iter()
        .find(|offer| offer.provider == provider)
        .map(|offer| offer.folders.clone())
        .unwrap_or_default()
}

#[test]
fn a_kept_folder_is_offered_after_the_recent_ten_however_long_since_it_was_used() {
    let fixture = StartFixture::new();
    let mut starts = fixture.starts();
    if CODEX_WITHOUT_DESKTOP.is_none() {
        fixture.install("ChatGPT.app", false, true);
    }
    mock_empty_codex_projects(&fixture, &mut starts);
    let home = fixture.home();
    fs::create_dir_all(home.join("kept")).unwrap(); // plain directory
    let sessions = (0..11)
        .map(|n| {
            let folder = home.join(format!("p{n:02}"));
            fs::create_dir_all(&folder).unwrap(); // plain directory
            json!({"id":format!("s{n}"),"source":"claude","cwd":folder,"updatedAt":format!("2026-10-21T10:00:{n:02}Z"),"parentId":null})
        })
        .collect::<Vec<_>>();
    let absolute = home.join("kept").to_string_lossy().into_owned();
    let offers = starts.offers_kept(
        &sessions,
        By::Agent,
        &kept(&[
            "~/kept",
            "~/p10",
            "~/gone",
            "relative/folder",
            &absolute,
            "~/kept/",
        ]),
    );
    // The ten latest of Claude Code's own, then the kept one past the ten:
    // a recent one is not offered twice, nor a folder written two ways, and
    // a missing or relative one not at all.
    let claude = folders(&offers, Provider::Claude);
    assert_eq!(claude.len(), 11, "{claude:?}");
    assert_eq!(claude[0], "~/p10");
    assert_eq!(claude.last().map(String::as_str), Some("~/kept"));
    // With none kept, the offers are the clients' own. (What Codex offers of
    // a kept folder differs by OS: `tests/unix.rs`, `tests/codex_projects.rs`.)
    let own = starts.offers_by(&sessions, By::Agent);
    assert_eq!(folders(&own, Provider::Claude).len(), 10);
}

#[test]
fn a_kept_folder_claude_code_does_not_trust_is_not_offered_to_it() {
    let fixture = StartFixture::new();
    let mut starts = fixture.starts();
    if CODEX_WITHOUT_DESKTOP.is_none() {
        fixture.install("ChatGPT.app", false, true);
    }
    mock_empty_codex_projects(&fixture, &mut starts);
    // The fixture trusts the home folder only.
    let outside = fixture.root.join("outside");
    fs::create_dir_all(&outside).unwrap(); // plain directory
    let written = outside.to_string_lossy().into_owned();
    let offers = starts.offers_kept(&[], By::Agent, &kept(&[&written]));
    assert!(folders(&offers, Provider::Claude).is_empty());
    // Asked why, it says Claude Code has not trusted it; a folder nobody
    // kept, or one Claude Code trusts, has no such reason.
    let kept_here = kept(&[&written, "~/gone"]);
    assert_eq!(
        starts.kept_refusal(Provider::Claude, &kept_here, &written),
        Some(KeptRefusal::Untrusted)
    );
    assert_eq!(
        starts.kept_refusal(Provider::Claude, &kept_here, &format!("{written}/")),
        Some(KeptRefusal::Untrusted)
    );
    assert_eq!(
        starts.kept_refusal(Provider::Claude, &kept_here, "~/gone"),
        Some(KeptRefusal::Missing)
    );
    assert_eq!(starts.kept_refusal(Provider::Claude, &[], &written), None);
    fs::create_dir_all(fixture.home().join("trusted")).unwrap(); // plain directory
    assert_eq!(
        starts.kept_refusal(Provider::Claude, &kept(&["~/trusted"]), "~/trusted"),
        None
    );
    // Nor does a start take it there.
    let request = StartRequest {
        folder: written,
        ..fixture.request()
    };
    assert!(starts.start_with(request, &offers).is_err());
    assert!(fixture.fake.calls.lock().unwrap().is_empty());
}
