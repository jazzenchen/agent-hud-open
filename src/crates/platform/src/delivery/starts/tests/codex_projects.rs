use super::*;

pub(super) const CODEX_WITHOUT_DESKTOP: Option<&str> = None;

fn mock_codex_projects(
    fixture: &StartFixture,
    starts: &mut SessionStarts,
    catalog: Result<Vec<codex::Project>>,
) {
    let executable = fixture.config().codex_executable.unwrap();
    crate::os::private_directory(executable.parent().unwrap()).unwrap();
    fs::write(executable, b"Codex fixture, never run").unwrap();
    starts.codex_projects.set_fixture(catalog);
}

pub(super) fn mock_empty_codex_projects(fixture: &StartFixture, starts: &mut SessionStarts) {
    mock_codex_projects(fixture, starts, Ok(Vec::new()));
}

#[test]
fn remote_picker_puts_saved_codex_roots_before_recent_non_projects() {
    let fixture = StartFixture::new();
    let mut starts = fixture.starts();
    fixture.install("ChatGPT.app", false, true);
    let saved = fixture.home().join("saved");
    let recent = fixture.home().join("recent");
    for path in [&saved, &recent] {
        crate::os::private_directory(path).unwrap();
    }
    let project = codex::Project::new("saved".into(), vec![saved]);
    mock_codex_projects(&fixture, &mut starts, Ok(vec![project]));
    let offers = starts.remote_offers(&[json!({"source":"codex","cwd":recent})], None);
    let codex = offers
        .iter()
        .find(|o| o.provider == Provider::Codex)
        .unwrap();
    assert_eq!(codex.folders, ["~/saved", "~/recent"]);
}

#[test]
fn desktop_project_offers_and_lookup_choose_a_unique_deepest_root() {
    let fixture = StartFixture::new();
    let mut starts = fixture.starts();
    fixture.install("ChatGPT.app", false, true);
    let parent = fixture.home().join("project");
    let child = parent.join("child");
    let nested = child.join("nested");
    crate::os::private_directory(&nested).unwrap();
    let shallow_a = codex::Project::new("parent-a".into(), vec![parent.clone()]);
    let shallow_b = codex::Project::new("parent-b".into(), vec![parent.clone()]);
    let deep = codex::Project::new("child".into(), vec![child.clone()]);
    for projects in [
        vec![shallow_a.clone(), shallow_b.clone(), deep.clone()],
        vec![deep.clone(), shallow_a, shallow_b],
    ] {
        mock_codex_projects(&fixture, &mut starts, Ok(projects));
        let offers = starts.offers_for(&[json!({
            "source": "codex",
            "cwd": nested,
            "parentId": null
        })]);
        let offer = offers
            .iter()
            .find(|offer| offer.provider == Provider::Codex)
            .unwrap();
        assert_eq!(offer.folders, ["~/project/child/nested", "~/project/child"]);
        assert!(offer.without_folder);
        let request = StartRequest {
            provider: Provider::Codex,
            folder: starts.written(&nested),
            ..fixture.request()
        };
        assert_eq!(
            starts
                .codex_start_project(&nested, &request, &mut None)
                .unwrap()
                .as_ref()
                .map(codex::Project::id),
            Some("child")
        );
        let parent_request = StartRequest {
            folder: starts.written(&parent),
            ..request
        };
        assert!(matches!(
            starts.codex_start_project(&parent, &parent_request, &mut None),
            Err(Failure::Unavailable(reason)) if reason.contains("More than one Codex Desktop project")
        ));
    }
}

#[test]
fn stale_project_offers_and_explicit_models_are_refused_before_recording_a_start() {
    let fixture = StartFixture::new();
    let mut starts = fixture.starts();
    fixture.install("ChatGPT.app", false, true);
    let folder = fixture.home().join("project");
    let known = codex::Project::new("project".into(), vec![folder.clone()]);
    mock_codex_projects(&fixture, &mut starts, Ok(vec![known]));
    let offers = starts.offers_for(&[]);
    let request = StartRequest {
        provider: Provider::Codex,
        app: Some(StartApp::Desktop),
        model: Some("gpt-6".into()),
        ..fixture.request()
    };
    assert!(matches!(
        starts.start_with(request.clone(), &offers),
        Err(Failure::Unsupported(_))
    ));
    // The project is gone since the offer: the start reads the catalog again
    // and goes ahead with no project rather than the old one.
    starts.codex_projects.set_fixture(Ok(Vec::new()));
    let unprojected = StartRequest {
        model: None,
        folder: starts.written(&folder),
        ..request.clone()
    };
    assert_eq!(
        starts.codex_start_project(&folder, &unprojected, &mut None),
        Ok(None)
    );
    starts
        .codex_projects
        .set_fixture(Err(Failure::Unavailable("catalog unavailable".into())));
    assert!(matches!(
        starts.start_with(
            StartRequest { model: None, ..request.clone() },
            &offers
        ),
        Err(Failure::Unavailable(reason)) if reason.contains("catalog unavailable")
    ));
    let independent = StartRequest {
        model: None,
        folder: String::new(),
        ..request
    };
    assert_eq!(
        starts.codex_start_project(&folder, &independent, &mut None),
        Ok(None)
    );
    let offers = starts.offers_for(&[]);
    let codex = offers
        .iter()
        .find(|offer| offer.provider == Provider::Codex)
        .unwrap();
    assert!(codex.folders.is_empty());
    assert!(codex.without_folder);
    assert_eq!(fs::read_dir(fixture.receipts()).unwrap().count(), 0);
}

#[test]
fn a_kept_folder_is_offered_to_codex_with_or_without_a_desktop_project() {
    let fixture = StartFixture::new();
    let mut starts = fixture.starts();
    fixture.install("ChatGPT.app", false, true);
    let home = fixture.home();
    let covered = home.join("project/inner");
    let loose = home.join("loose");
    crate::os::private_directory(&covered).unwrap();
    crate::os::private_directory(&loose).unwrap();
    let project = codex::Project::new("project".into(), vec![home.join("project")]);
    mock_codex_projects(&fixture, &mut starts, Ok(vec![project]));
    let kept = ["~/project/inner".to_owned(), "~/loose".to_owned()];
    let offers = starts.offers_kept(&[], By::Agent, &kept);
    let offer = offers
        .iter()
        .find(|offer| offer.provider == Provider::Codex)
        .unwrap();
    // The project's own root, then the kept folders: the one inside it and
    // the one no project covers, where Codex starts with no project (#237).
    assert_eq!(offer.folders, ["~/project", "~/project/inner", "~/loose"]);
    assert_eq!(starts.kept_refusal(Provider::Codex, &kept, "~/loose"), None);
}

#[test]
fn a_folder_codex_ran_in_starts_with_no_project_where_none_covers_it() {
    // #237: Codex Desktop lists only ChatGPT project mirrors, none of which
    // covers the checkout its sessions ran in.
    let fixture = StartFixture::new();
    let mut starts = fixture.starts();
    fixture.install("ChatGPT.app", false, true);
    let home = fixture.home();
    let checkout = fixture.root.join("repo");
    let mirror = home.join(".codex/.chatgpt-projects/g-p-1");
    crate::os::private_directory(&checkout).unwrap();
    crate::os::private_directory(&mirror).unwrap();
    let chatgpt = codex::Project::new("g-p-1".into(), vec![mirror.clone()]);
    mock_codex_projects(&fixture, &mut starts, Ok(vec![chatgpt]));
    let offers = starts.offers_for(&[json!({
        "source": "codex",
        "cwd": checkout,
        "parentId": null
    })]);
    let offer = offers
        .iter()
        .find(|offer| offer.provider == Provider::Codex)
        .unwrap();
    let written = starts.written(&checkout);
    assert_eq!(
        offer.folders,
        [
            written.clone(),
            "~/.codex/.chatgpt-projects/g-p-1".to_owned()
        ]
    );
    let request = StartRequest {
        provider: Provider::Codex,
        folder: written,
        ..fixture.request()
    };
    // No project: `thread/start` gets only the folder as `cwd`.
    assert_eq!(
        starts.codex_start_project(&checkout, &request, &mut None),
        Ok(None)
    );
    // The mirror itself still starts in its project.
    let in_mirror = StartRequest {
        folder: starts.written(&mirror),
        ..request
    };
    assert_eq!(
        starts
            .codex_start_project(&mirror, &in_mirror, &mut None)
            .unwrap()
            .as_ref()
            .map(codex::Project::id),
        Some("g-p-1")
    );
}

#[test]
fn a_folder_two_projects_cover_alike_is_not_offered_to_codex() {
    let fixture = StartFixture::new();
    let mut starts = fixture.starts();
    fixture.install("ChatGPT.app", false, true);
    let shared = fixture.home().join("shared");
    crate::os::private_directory(&shared).unwrap();
    let a = codex::Project::new("a".into(), vec![shared.clone()]);
    let b = codex::Project::new("b".into(), vec![shared.clone()]);
    mock_codex_projects(&fixture, &mut starts, Ok(vec![a, b]));
    let offers = starts.offers_for(&[json!({
        "source": "codex",
        "cwd": shared,
        "parentId": null
    })]);
    let offer = offers
        .iter()
        .find(|offer| offer.provider == Provider::Codex)
        .unwrap();
    assert!(offer.folders.is_empty());
}

/// Listing sessions never waits for Codex Desktop's catalog (#242): offers
/// answer from the last one read, at first none, and read it again behind
/// them; the failed read is kept for the next offers, not retried at once.
#[test]
fn offers_answer_from_the_last_catalog_and_read_codex_behind_them() {
    let fixture = StartFixture::new();
    let config = fixture.config();
    // Nothing at the Codex path, so the read behind the offers fails fast.
    let catalog = super::super::codex_host::ProjectCatalog::default();
    let (first, _) = catalog.offered(&config);
    assert!(first.unwrap().is_empty());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while catalog.offered(&config).1 {
        assert!(std::time::Instant::now() < deadline, "read never ended");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let (kept, again) = catalog.offered(&config);
    assert!(kept.is_err());
    assert!(!again, "a fresh failure is not read again at once");
}
