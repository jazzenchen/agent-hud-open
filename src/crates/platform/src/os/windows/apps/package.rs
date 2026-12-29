//! A Microsoft Store (MSIX) app runs inside its package only when started
//! through its Application User Model ID. Started from its folder under
//! `WindowsApps` it would run outside it, with other data folders (the
//! Store Claude keeps its own under `Packages\Claude_*`). The ID is read from
//! the package folder's name and its manifest, with no PowerShell.
use std::path::Path;

/// `<package family name>!<application id>` for a program inside an
/// installed package, or None for any other program.
pub(super) fn app_user_model_id(program: &Path) -> Option<String> {
    let package = program.ancestors().skip(1).find(|dir| {
        dir.parent()
            .and_then(Path::file_name)
            .is_some_and(|name| name.eq_ignore_ascii_case("WindowsApps"))
    })?;
    let family = family_name(package.file_name()?.to_str()?)?;
    let entry = program.strip_prefix(package).ok()?.to_str()?.to_owned();
    let manifest = std::fs::read_to_string(package.join("AppxManifest.xml")).ok()?;
    let application = application_id(&manifest, &entry)?;
    Some(format!("{family}!{application}"))
}

/// A package's full name is `Name_Version_Architecture_ResourceId_PublisherId`
/// (no part holds `_`); its family name keeps the first and the last.
fn family_name(full_name: &str) -> Option<String> {
    let parts = full_name.split('_').collect::<Vec<_>>();
    let [name, _, _, _, publisher] = parts[..] else {
        return None;
    };
    (!name.is_empty() && !publisher.is_empty()).then(|| format!("{name}_{publisher}"))
}

/// The `Id` of the manifest's `<Application>` whose `Executable` is `entry`,
/// a path inside the package; the only one when there is a single entry.
fn application_id(manifest: &str, entry: &str) -> Option<String> {
    let normal = |path: &str| path.replace('/', "\\").to_ascii_lowercase();
    let entry = normal(entry);
    let applications = applications(manifest)?;
    let matching = applications
        .iter()
        .find(|(_, executable)| executable.as_deref().map(normal).as_ref() == Some(&entry));
    match (matching, &applications[..]) {
        (Some((id, _)), _) | (None, [(id, _)]) => Some(id.clone()),
        _ => None,
    }
}

/// App activation and discovery must agree on which entries are live. Ignore
/// comments, extension elements and any lookalike nodes outside Applications.
pub(super) fn applications(manifest: &str) -> Option<Vec<(String, Option<String>)>> {
    use quick_xml::{events::Event, Reader, XmlVersion};
    let mut xml = Reader::from_str(manifest);
    xml.config_mut().expand_empty_elements = true;
    let mut depth = 0usize;
    let mut entries_at = None;
    let mut package = false;
    let mut entries = Vec::new();
    loop {
        match xml.read_event().ok()? {
            Event::Start(tag) => {
                if depth == 0 {
                    package = tag.name().as_ref() == "Package";
                }
                if (depth == 0 || (depth == 1 && package)) && tag.name().as_ref() == "Applications"
                {
                    entries_at = Some(depth + 1);
                } else if entries_at == Some(depth) && tag.name().as_ref() == "Application" {
                    let mut id = None;
                    let mut executable = None;
                    for attr in tag.attributes() {
                        let attr = attr.ok()?;
                        let field = match attr.key.as_ref() {
                            "Id" => &mut id,
                            "Executable" => &mut executable,
                            _ => continue,
                        };
                        *field = Some(
                            attr.normalized_value(XmlVersion::Implicit1_0)
                                .ok()?
                                .into_owned(),
                        );
                    }
                    if let Some(id) = id.filter(|value| !value.is_empty()) {
                        entries.push((id, executable));
                    }
                }
                depth += 1;
            }
            Event::End(_) => {
                if entries_at == Some(depth) {
                    entries_at = None;
                }
                depth = depth.checked_sub(1)?;
            }
            Event::DocType(_) => return None,
            Event::Eof => return (depth == 0).then_some(entries),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<Package xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10">
  <Identity Name="OpenAI.Codex" Version="26.1106.6628.0" />
  <Applications>
    <Application Id="Helper" Executable="app\resources\helper.exe" EntryPoint="Windows.FullTrustApplication" />
    <Application
        Id='App' Executable="app/Codex.exe" EntryPoint="Windows.FullTrustApplication">
      <uap:VisualElements DisplayName="Codex" />
    </Application>
  </Applications>
</Package>"#;

    #[test]
    fn comments_and_nested_elements_do_not_select_an_inactive_application() {
        let manifest = r#"<Package><Applications>
            <!-- <Application Id="Old" Executable="app/Codex.exe"/> -->
            <Application Id="App" Executable="app/Codex.exe">
                <Extensions><Application Id="Other" Executable="other.exe"/></Extensions>
            </Application>
        </Applications></Package>"#;
        assert_eq!(applications(manifest).unwrap().len(), 1);
        assert_eq!(
            application_id(manifest, "app/Codex.exe").as_deref(),
            Some("App")
        );
        assert!(applications("<Package><Applications></Package>").is_none());
    }

    #[test]
    fn a_family_name_keeps_the_package_name_and_publisher() {
        assert_eq!(
            family_name("OpenAI.Codex_26.1106.6628.0_x64__2p2nqsd0c76g0").as_deref(),
            Some("OpenAI.Codex_2p2nqsd0c76g0")
        );
        assert_eq!(family_name("Codex"), None);
        assert_eq!(family_name("a_b_c_d_e_f"), None);
    }

    #[test]
    fn the_application_is_the_one_that_runs_the_program() {
        assert_eq!(
            application_id(MANIFEST, "app\\Codex.exe").as_deref(),
            Some("App")
        );
        assert_eq!(
            application_id(MANIFEST, "APP\\RESOURCES\\helper.exe").as_deref(),
            Some("Helper")
        );
        assert_eq!(application_id(MANIFEST, "app\\other.exe"), None);
        let single =
            r#"<Applications><Application Id="Claude" Executable="Claude.exe"/></Applications>"#;
        assert_eq!(
            application_id(single, "app\\claude.exe").as_deref(),
            Some("Claude")
        );
    }

    #[test]
    fn a_program_inside_a_package_gets_its_model_id() {
        let temp = tempfile::tempdir().unwrap();
        let package = temp
            .path()
            .join("WindowsApps/OpenAI.Codex_26.1106.6628.0_x64__2p2nqsd0c76g0");
        let program = package.join("app/Codex.exe");
        std::fs::create_dir_all(program.parent().unwrap()).unwrap(); // plain directory
        std::fs::write(&program, b"").unwrap();
        std::fs::write(package.join("AppxManifest.xml"), MANIFEST).unwrap();
        assert_eq!(
            app_user_model_id(&program).as_deref(),
            Some("OpenAI.Codex_2p2nqsd0c76g0!App")
        );
        let outside = temp.path().join("Programs/Codex/Codex.exe");
        assert_eq!(app_user_model_id(&outside), None);
    }
}
