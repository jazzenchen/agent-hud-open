//! Antigravity's desktop folder list lives in config/projects. A workspace
//! URI alone only creates a standalone conversation. Never grant permissions
//! or rewrite a project owned by Antigravity.
use super::*;
use std::{fs, io::Write, sync::Mutex};

pub(in crate::delivery) fn ensure(folder: &Path, projects: &Path) -> Result<String> {
    static CREATING: Mutex<()> = Mutex::new(());
    let _guard = CREATING.lock().unwrap_or_else(|p| p.into_inner());
    let folder = folder.canonicalize()?;
    if !folder.is_dir() {
        return Err(Failure::InvalidInput("Antigravity project folder".into()));
    }
    let name = folder
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| Failure::InvalidInput("Antigravity project name".into()))?;
    fs::create_dir_all(projects)?;
    fs::read_dir(projects)?;
    match projects_holding(&folder, projects).as_slice() {
        [id] => return Ok(id.clone()),
        [] => {}
        _ => {
            return Err(Failure::Rejected(
                "Multiple Antigravity projects contain this folder".into(),
            ))
        }
    }
    let uri = reqwest::Url::from_file_path(&folder)
        .map_err(|_| Failure::InvalidInput("Antigravity project path".into()))?;
    let id = uuid::Uuid::new_v4().to_string();
    let project = json!({
        "id": id, "name": name,
        "projectResources": {"resources":[{"folderUri": uri.as_str()}]},
        "permissionGrants": {"v2Migrated": true}, "settings": {}, "isWorkspaceOnly": false
    });
    // Publish a complete new file without changing the catalog's permissions.
    let temp = projects.join(format!(".{id}.tmp"));
    let mut file = host::new_file_options().open(&temp)?;
    let write = (|| {
        file.write_all(project.to_string().as_bytes())?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, projects.join(format!("{id}.json")))
    })();
    if let Err(e) = write {
        let _ = fs::remove_file(temp);
        return Err(e.into());
    }
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concurrent_starts_register_one_project_and_send_its_id() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("社交媒体运营 X");
        fs::create_dir(&folder).unwrap();
        let projects = root.path().join("config/projects");
        let id = std::thread::scope(|scope| {
            let a = scope.spawn(|| ensure(&folder, &projects).unwrap());
            let b = ensure(&folder, &projects).unwrap();
            assert_eq!(a.join().unwrap(), b);
            b
        });
        let path = projects.join(format!("{id}.json"));
        let project: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(project["name"], "社交媒体运营 X");
        assert_eq!(project["permissionGrants"], json!({"v2Migrated":true}));
        assert_eq!(fs::read_dir(&projects).unwrap().count(), 1);
        let body = start_body(&folder, Some(&projects)).unwrap();
        assert_eq!(body["projectEnvConfig"]["projectId"], id);
        assert!(body.get("workspaceUris").is_none());
        let second = projects.join("another.json");
        let mut copy = project.clone();
        copy["id"] = json!("another");
        fs::write(second, copy.to_string()).unwrap();
        assert!(ensure(&folder, &projects).is_err());
        assert_eq!(fs::read(path).unwrap(), project.to_string().as_bytes());
    }
}
