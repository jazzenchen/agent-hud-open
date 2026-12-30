//! Launch a Microsoft Store (MSIX) app via its Application User Model ID
//! or its app execution alias. Started directly from its folder under
//! `WindowsApps` it would run outside it, with other data folders (the
//! Store Claude keeps its own under `Packages\Claude_*`). The ID is read from
//! the package folder's name and its manifest, with no PowerShell.
use std::path::Path;

/// `<package family name>!<application id>` for a program inside an
/// installed package, or None for any other program.
pub(super) fn app_user_model_id(program: &Path) -> Option<String> {
    let (family, entry, manifest) = package_entry(program)?;
    let application = application_id(&manifest, &entry)?;
    Some(format!("{family}!{application}"))
}

fn package_entry(program: &Path) -> Option<(String, String, String)> {
    let package = program.ancestors().skip(1).find(|dir| {
        dir.parent()
            .and_then(Path::file_name)
            .is_some_and(|name| name.eq_ignore_ascii_case("WindowsApps"))
    })?;
    let family = family_name(package.file_name()?.to_str()?)?;
    let entry = program.strip_prefix(package).ok()?.to_str()?.to_owned();
    let manifest = std::fs::read_to_string(package.join("AppxManifest.xml")).ok()?;
    Some((family, entry, manifest))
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
    let applications = applications(manifest)?;
    match applications.iter().find(|app| app.runs(entry)) {
        Some(app) => Some(app.id.clone()),
        None if applications.len() == 1 => Some(applications[0].id.clone()),
        _ => None,
    }
}

/// Only aliases the package declares for this exact executable. An alias on
/// a helper, or on an extension overriding the desktop executable, is not it.
pub(in super::super) fn execution_aliases(program: &Path) -> Option<(String, Vec<String>)> {
    let (family, entry, manifest) = package_entry(program)?;
    let aliases = applications(&manifest)?
        .into_iter()
        .filter(|app| app.runs(&entry))
        .flat_map(|app| app.aliases)
        .collect();
    Some((family, aliases))
}

pub(super) struct Application {
    id: String,
    pub(super) executable: Option<String>,
    aliases: Vec<String>,
}

impl Application {
    fn runs(&self, entry: &str) -> bool {
        self.executable.as_ref().is_some_and(|exe| {
            exe.replace('/', "\\")
                .eq_ignore_ascii_case(&entry.replace('/', "\\"))
        })
    }
}

/// App activation and discovery must agree on which entries are live. Ignore
/// comments, extension elements and any lookalike nodes outside Applications.
pub(super) fn applications(manifest: &str) -> Option<Vec<Application>> {
    use quick_xml::{events::Event, Reader, XmlVersion};
    enum Node {
        Package,
        Applications,
        Application,
        Extensions,
        Extension,
        Aliases,
        Other,
    }
    let mut xml = Reader::from_str(manifest);
    xml.config_mut().expand_empty_elements = true;
    let mut parents = Vec::new();
    let mut entries = Vec::new();
    loop {
        match xml.read_event().ok()? {
            Event::Start(tag) => {
                let fields = tag
                    .attributes()
                    .map(|field| {
                        let field = field.ok()?;
                        let value = field.normalized_value(XmlVersion::Implicit1_0).ok()?;
                        Some((field.key, value))
                    })
                    .collect::<Option<Vec<_>>>()?;
                let attribute = |name: &str| {
                    fields
                        .iter()
                        .find(|(key, _)| key.as_ref() == name)
                        .map(|(_, value)| value.to_string())
                };
                let node = match (parents.last(), tag.name().as_ref()) {
                    (None, "Package") => Node::Package,
                    (None | Some(Node::Package), "Applications") => Node::Applications,
                    (Some(Node::Applications), "Application") => {
                        if let Some(id) = attribute("Id").filter(|value| !value.is_empty()) {
                            entries.push(Application {
                                id,
                                executable: attribute("Executable"),
                                aliases: Vec::new(),
                            });
                            Node::Application
                        } else {
                            Node::Other
                        }
                    }
                    (Some(Node::Application), "Extensions") => Node::Extensions,
                    (Some(Node::Extensions), _)
                        if tag.local_name().as_ref() == "Extension"
                            && attribute("Category").as_deref()
                                == Some("windows.appExecutionAlias")
                            && attribute("Executable").is_none_or(|exe| {
                                entries.last().is_some_and(|app| app.runs(&exe))
                            }) =>
                    {
                        Node::Extension
                    }
                    (Some(Node::Extension), _)
                        if tag.local_name().as_ref() == "AppExecutionAlias" =>
                    {
                        Node::Aliases
                    }
                    (Some(Node::Aliases), _) if tag.local_name().as_ref() == "ExecutionAlias" => {
                        if let Some(alias) = attribute("Alias") {
                            entries.last_mut()?.aliases.push(alias);
                        }
                        Node::Other
                    }
                    _ => Node::Other,
                };
                parents.push(node);
            }
            Event::End(_) => {
                parents.pop()?;
            }
            Event::DocType(_) => return None,
            Event::Eof => return parents.is_empty().then_some(entries),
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
    fn execution_aliases_belong_to_the_desktop_entry_and_executable() {
        let manifest = r#"<Package><Applications>
            <Application Id="Helper" Executable="app/resources/codex.exe">
                <Extensions><uap5:Extension Category="windows.appExecutionAlias">
                    <uap5:AppExecutionAlias><uap5:ExecutionAlias Alias="codex.exe"/></uap5:AppExecutionAlias>
                </uap5:Extension></Extensions>
            </Application>
            <Application Id="Desktop" Executable="app/ChatGPT.exe">
                <Extensions>
                    <uap3:Extension Category="windows.appExecutionAlias" Executable="APP\CHATGPT.exe">
                        <uap3:AppExecutionAlias>
                            <!-- <desktop:ExecutionAlias Alias="disabled.exe"/> -->
                            <desktop:ExecutionAlias Alias="chatgpt-desktop.exe"/>
                        </uap3:AppExecutionAlias>
                    </uap3:Extension>
                    <uap5:Extension Category="windows.appExecutionAlias" Executable="app/resources/other.exe">
                        <uap5:AppExecutionAlias><uap5:ExecutionAlias Alias="other.exe"/></uap5:AppExecutionAlias>
                    </uap5:Extension>
                    <uap5:Extension Category="windows.protocol">
                        <uap5:AppExecutionAlias><uap5:ExecutionAlias Alias="protocol.exe"/></uap5:AppExecutionAlias>
                    </uap5:Extension>
                </Extensions>
            </Application>
        </Applications></Package>"#;
        let apps = applications(manifest).unwrap();
        assert_eq!(apps[0].aliases, ["codex.exe"]);
        assert_eq!(apps[1].aliases, ["chatgpt-desktop.exe"]);
        assert!(apps[1].runs(r"app\ChatGPT.exe"));
        assert!(!apps[1].runs(r"app\resources\codex.exe"));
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
