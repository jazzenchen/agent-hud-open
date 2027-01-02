//! Codex Desktop's project identities and the folders they cover.
use super::*;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

impl Project {
    pub(crate) fn new(id: String, roots: Vec<PathBuf>) -> Self {
        let roots = roots
            .into_iter()
            .map(|root| {
                let canonical = normalized(&root);
                (root, canonical)
            })
            .collect();
        Self { id, roots }
    }
}

/// Windows checks project identity before claiming a start. Keep that process
/// only for this request. Background offers drop it immediately.
#[cfg(any(windows, test))]
pub(in crate::delivery) fn read_catalog(
    config: &StartConfig,
    warm: &mut Option<WarmServer>,
) -> Result<Vec<Project>> {
    let route = config
        .codex_queue()
        .ok_or_else(|| Failure::Unavailable("Codex executable".into()))?;
    let program = route.program()?;
    let mut server = process::StdioServer::open(
        &program,
        &config.codex_data,
        &route.environment,
        DELIVERY_TIMEOUT,
    )?;
    let projects = projects(&mut server)?;
    *warm = Some((program, server));
    Ok(projects)
}

pub(crate) fn projects(server: &mut process::StdioServer) -> Result<Vec<Project>> {
    read_projects(|cursor| server.request("project/list", json!({"cursor":cursor,"limit":100})))
}

/// Use the server that will start the thread. The launch receipt has already
/// been claimed. An older server without projects still takes an exact cwd.
pub(crate) fn remote_project(
    server: &mut process::StdioServer,
    folder: &Path,
) -> Result<Option<Project>> {
    let catalog = match projects(server) {
        Err(Failure::Rejected(why))
            if why.contains("unknown variant")
                || why.contains("method not found")
                || why.contains("not supported") =>
        {
            return Ok(None)
        }
        other => other?,
    };
    let canonical = folder.canonicalize()?;
    let exact = |project: &Project| project.roots.iter().any(|(_, path)| path == &canonical);
    if let Some(project) = project_for_folder(&catalog, folder)?.filter(|project| exact(project)) {
        return Ok(Some(project.clone()));
    }
    // A parent project must not change the selected root or expand the
    // writable workspace. Concurrent starts of this directory share a key.
    let name = folder
        .file_name()
        .unwrap_or(folder.as_os_str())
        .to_string_lossy();
    let key = super::super::journal::digest(canonical.as_os_str().as_encoded_bytes());
    let value = server.mutation(
        "project/create",
        json!({
            "name":name, "roots":[{"path":folder}], "idempotencyKey":format!("agent-hud:{key}")
        }),
    )?;
    let project = parse_project(&value["project"])?;
    if project.roots.len() != 1 || !exact(&project) {
        return Err(Failure::Protocol(
            "Codex created a different project root".into(),
        ));
    }
    Ok(Some(project))
}

fn parse_project(row: &Value) -> Result<Project> {
    let id = row["id"]
        .as_str()
        .filter(|id| !id.is_empty())
        .ok_or_else(|| Failure::Protocol("Codex project identity".into()))?;
    let roots = row["roots"]
        .as_array()
        .ok_or_else(|| Failure::Protocol("Codex project roots".into()))?
        .iter()
        .map(|root| {
            root["path"]
                .as_str()
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
                .ok_or_else(|| Failure::Protocol("Codex project root".into()))
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Project::new(id.to_owned(), roots))
}

fn read_projects(mut page: impl FnMut(Option<&str>) -> Result<Value>) -> Result<Vec<Project>> {
    let mut projects = Vec::new();
    let mut cursor = None::<String>;
    for _ in 0..5 {
        let response = page(cursor.as_deref())?;
        let rows = response["data"]
            .as_array()
            .ok_or_else(|| Failure::Protocol("Codex project list".into()))?;
        for row in rows {
            projects.push(parse_project(row)?);
        }
        match &response["nextCursor"] {
            Value::Null => return Ok(projects),
            Value::String(next) if !next.is_empty() && Some(next) != cursor.as_ref() => {
                cursor = Some(next.clone());
            }
            _ => return Err(Failure::Protocol("Codex project cursor".into())),
        }
    }
    // A partial list cannot establish that the winning project is unique.
    Err(Failure::Unavailable(
        "Codex project list exceeded the page limit".into(),
    ))
}

pub(crate) fn project_for_folder<'a>(
    projects: &'a [Project],
    folder: &Path,
) -> Result<Option<&'a Project>> {
    let canonical = normalized(folder);
    let mut best: Option<(usize, &Project)> = None;
    let mut ambiguous = false;
    for project in projects {
        for (_, root) in &project.roots {
            if !canonical.starts_with(root) {
                continue;
            }
            let depth = root.components().count();
            match best {
                None => best = Some((depth, project)),
                Some((current, _)) if depth > current => {
                    best = Some((depth, project));
                    ambiguous = false;
                }
                Some((current, found)) if depth == current && found.id != project.id => {
                    ambiguous = true;
                }
                _ => {}
            }
        }
    }
    if ambiguous {
        return Err(Failure::Unavailable(format!(
            "More than one Codex Desktop project covers {} at the same root depth, so a new thread there could belong to either; remove one of them in Codex Desktop, or choose another folder",
            folder.display()
        )));
    }
    Ok(best.map(|(_, project)| project))
}

fn normalized(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_lookup_does_not_accept_an_incomplete_catalog() {
        let mut offset = 0;
        let result = read_projects(|cursor| {
            assert_eq!(cursor, (offset != 0).then(|| offset.to_string()).as_deref());
            offset += 1;
            Ok(json!({"data":[],"nextCursor":offset.to_string()}))
        });
        assert_eq!(offset, 5);
        assert!(matches!(result, Err(Failure::Unavailable(_))));
    }
}
