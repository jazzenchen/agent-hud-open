//! The meter view for each distinguishable CLI account. Ledger contributions
//! carry the logical path under the discovered root, including for linked
//! roots, so only home and root paths need filesystem resolution.
use super::{Meters, View};
use crate::pricing::PriceRegions;
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

type Accounts = BTreeMap<String, BTreeMap<String, String>>;

#[derive(Default)]
pub(super) struct HomeViews {
    accounts: Accounts,
    views: BTreeMap<String, BTreeMap<String, View>>,
}

fn accounts(rows: &[Value], settings: &Value) -> Accounts {
    let mut homes = BTreeMap::new();
    for vendor in ["claude", "codex"] {
        let accounts = rows.iter().filter(|row| row["provider"] == vendor);
        let known = accounts
            .map(|row| {
                Some((
                    row["id"].as_str()?.to_owned(),
                    row["home"]
                        .as_str()
                        .filter(|raw| Path::new(raw).is_absolute())?
                        .to_owned(),
                ))
            })
            .collect::<Option<BTreeMap<_, _>>>();
        if let Some(known) = known {
            if !known.is_empty()
                && (known.len() > 1
                    || settings[format!("{vendor}Homes")]
                        .as_array()
                        .is_some_and(|v| !v.is_empty()))
            {
                homes.insert(vendor.to_owned(), known);
            }
        }
    }
    homes
}

fn resolved(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_owned())
}

fn owner<'a>(prefixes: &BTreeMap<PathBuf, &'a str>, path: &Path) -> Option<&'a str> {
    path.ancestors().find_map(|p| prefixes.get(p).copied())
}

/// A nested home owns its subtree; a symlinked root is also reachable by the
/// spelling under which the ledger stores it. Conflicting claims fall back to
/// the provider, as for an account whose home is unknown.
fn prefixes<'a>(
    vendor: &str,
    homes: &'a BTreeMap<String, String>,
    roots: &[(PathBuf, &'static str)],
) -> Option<BTreeMap<PathBuf, &'a str>> {
    let mut paths = BTreeMap::new();
    for (id, path) in homes {
        let home = Path::new(path);
        let mut candidates = vec![home.to_owned()];
        if vendor == "claude" && home.file_name().is_some_and(|name| name == ".claude") {
            if let Some(parent) = home.parent() {
                candidates.push(parent.join(".config/claude"));
            }
        }
        for path in candidates {
            for prefix in [resolved(&path), path] {
                if paths
                    .insert(prefix, id.as_str())
                    .is_some_and(|other| other != id)
                {
                    return None;
                }
            }
        }
    }
    for (root, provider) in roots {
        if *provider == vendor {
            if let Some(id) = owner(&paths, &resolved(root)) {
                if paths
                    .insert(root.clone(), id)
                    .is_some_and(|other| other != id)
                {
                    return None;
                }
            }
        }
    }
    Some(paths)
}

impl Meters {
    pub(crate) fn account_view(&self, vendor: &Value, id: &Value) -> Option<&View> {
        self.homes.views.get(vendor.as_str()?)?.get(id.as_str()?)
    }

    pub(crate) fn prepare_homes(
        &mut self,
        rows: &[Value],
        settings: &Value,
        roots: &[(PathBuf, &'static str)],
        regions: &PriceRegions,
        now: i64,
        changed: bool,
    ) {
        let Some(view) = &self.view else {
            self.homes = HomeViews::default();
            return;
        };
        let accounts = accounts(rows, settings);
        if changed || self.homes.accounts != accounts {
            let mut views = BTreeMap::new();
            for (vendor, homes) in &accounts {
                let Some(prefixes) = prefixes(vendor, homes, roots) else {
                    continue;
                };
                let mut scoped: BTreeMap<_, _> = homes
                    .keys()
                    .map(|id| {
                        (
                            id.clone(),
                            View {
                                keys: view.keys.clone(),
                                ..View::default()
                            },
                        )
                    })
                    .collect();
                for (path, part) in &view.parts {
                    // A contribution may have more than one session in the file.
                    let raw = path
                        .split_once("#hud-session-")
                        .map_or(path.as_str(), |(file, _)| file);
                    if let Some(target) =
                        owner(&prefixes, Path::new(raw)).and_then(|id| scoped.get_mut(id))
                    {
                        target.parts.insert(path.clone(), part.clone());
                    }
                }
                for target in scoped.values_mut() {
                    target.aggregate(regions);
                    target.refresh_clock(now);
                }
                views.insert(vendor.clone(), scoped);
            }
            self.homes = HomeViews { accounts, views };
        } else {
            for scoped in self.homes.views.values_mut().flat_map(|v| v.values_mut()) {
                if scoped.valid_until.is_some_and(|until| now >= until) || now < scoped.loaded_at {
                    scoped.refresh_clock(now);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn nested_folders_use_the_closest_home_and_ambiguous_folders_use_the_provider() {
        let dir = tempfile::tempdir().unwrap();
        let parent = dir.path().join(".claude");
        let child = parent.join("work");
        let rows = [
            json!({"id":"a","provider":"claude","home":parent}),
            json!({"id":"b","provider":"claude","home":child}),
        ];
        let settings = json!({});
        let homes = accounts(&rows, &settings);
        let paths = prefixes("claude", &homes["claude"], &[]).unwrap();
        assert_eq!(owner(&paths, &parent.join("projects/a")), Some("a"));
        assert_eq!(
            owner(&paths, &dir.path().join(".config/claude/projects/b")),
            Some("a")
        );
        assert_eq!(owner(&paths, &child.join("projects/c")), Some("b"));
        let shared = [
            rows[0].clone(),
            json!({"id":"b","provider":"claude","home":parent}),
        ];
        let homes = accounts(&shared, &settings);
        assert!(prefixes("claude", &homes["claude"], &[]).is_none());
    }

    #[test]
    fn unchanged_meter_data_and_home_assignments_reuse_the_account_view() {
        let dir = tempfile::tempdir().unwrap();
        let mut rows = [
            json!({"id":"a","provider":"codex","home":dir.path().join("a")}),
            json!({"id":"b","provider":"codex","home":dir.path().join("b")}),
        ];
        let settings = json!({});
        let regions = PriceRegions::default();
        let mut meters = Meters {
            view: Some(View::default()),
            ..Default::default()
        };
        meters.prepare_homes(&rows, &settings, &[], &regions, 100, true);
        rows[0]["checkedAt"] = json!("2026-11-27T11:00:00Z");
        meters.prepare_homes(&rows, &settings, &[], &regions, 101, false);
        // A rebuilt view would take the new load time.
        let scoped = meters
            .account_view(&rows[0]["provider"], &rows[0]["id"])
            .unwrap();
        assert_eq!(scoped.loaded_at, 100);
        meters.prepare_homes(&rows, &settings, &[], &regions, 102, true);
        assert_eq!(
            meters
                .account_view(&rows[0]["provider"], &rows[0]["id"])
                .unwrap()
                .loaded_at,
            102
        );
    }
}
