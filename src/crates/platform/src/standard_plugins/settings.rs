//! Desktop-only edits. A write changes just one grant and replaces just
//! that plugin's queue. Pending messages keep their original correlations.
use super::*;
use catalog::grants;
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex, PoisonError,
    },
};

pub(super) struct Worker {
    pub tx: mpsc::SyncSender<Arc<StandardEvent>>,
    pub revoked: Arc<AtomicBool>,
    pub revision: String,
    pub grant: Grant,
}

#[derive(Default)]
pub struct Subscriptions {
    workers: Arc<Mutex<BTreeMap<String, Worker>>>,
    attached: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    name: String,
    enabled: bool,
    #[serde(default)]
    revision: String,
    #[serde(default)]
    content: bool,
    #[serde(default)]
    events: Vec<String>,
}

impl Subscriptions {
    pub(super) fn start(core: &mut AgentHudCore, base: &Path) -> Self {
        let mut this = Self::default();
        if let (Ok(root), Ok(file)) = (base.join("plugins").canonicalize(), grants(base)) {
            let mut workers = this.workers.lock().unwrap_or_else(PoisonError::into_inner);
            for (name, grant) in file {
                if let Some(worker) = Plugin::load(&root, &name).and_then(|p| subscribe(p, grant)) {
                    workers.insert(name, worker);
                }
            }
        }
        this.update_dispatcher(core);
        this
    }
    fn update_dispatcher(&mut self, core: &mut AgentHudCore) {
        let needed = !self
            .workers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_empty();
        if self.attached == needed {
            return;
        }
        if !needed {
            core.clear_standard_event_sink();
            self.attached = false;
            return;
        }
        let workers = self.workers.clone();
        let observer = crate::delivery::events::Observer::install(move |event| {
            let event = Arc::new(event);
            for worker in workers
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .values()
            {
                if worker.tx.try_send(event.clone()).is_err() {
                    eprintln!("Agent HUD plugin queue unavailable");
                }
            }
        });
        core.on_standard_event(move |event| observer.publish(event));
        self.attached = true;
    }

    pub fn settings(
        &mut self,
        core: &mut AgentHudCore,
        home: &Path,
        params: &Value,
    ) -> Result<Value, String> {
        let base = home.join(".agent-hud");
        let path = base.join("plugins");
        let root = match path.canonicalize() {
            Ok(root) => root,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => path,
            Err(e) => return Err(e.to_string()),
        };
        let mut file = grants(&base)?;
        if let Some(change) = params.get("change") {
            let change: Change =
                serde_json::from_value(change.clone()).map_err(|e| e.to_string())?;
            let name = change.name;
            let worker = if change.enabled {
                let plugin = Plugin::load(&root, &name).ok_or("Invalid plugin manifest")?;
                if plugin.revision != change.revision || plugin.targets().is_none() {
                    return Err("Plugin changed. Refresh and review it again.".into());
                }
                if plugin.content() != change.content {
                    return Err("Review the content permission".into());
                }
                let allowed = plugin.events();
                if change.events.is_empty()
                    || !change.events.iter().all(|e| allowed.contains(&e.as_str()))
                {
                    return Err("Choose events declared by this plugin".into());
                }
                let grant = Grant::Selected {
                    permissions: plugin.manifest.permissions.clone(),
                    events: change.events,
                };
                let worker = subscribe(plugin, grant.clone()).ok_or("Unable to start plugin")?;
                file.insert(name.clone(), grant);
                Some(worker)
            } else {
                file.remove(&name);
                None
            };
            crate::delivery::atomic_json(&base.join("enabled-plugins.json"), &file)
                .map_err(|e| e.to_string())?;
            {
                let mut workers = self.workers.lock().unwrap_or_else(PoisonError::into_inner);
                if let Some(old) = workers.remove(&name) {
                    old.revoked.store(true, Ordering::Release);
                }
                if let Some(worker) = worker {
                    workers.insert(name, worker);
                }
            }
            self.update_dispatcher(core);
        }
        let mut names: BTreeSet<String> = file.keys().cloned().collect();
        match fs::read_dir(&root) {
            Ok(entries) => {
                for entry in entries {
                    let entry = entry.map_err(|e| e.to_string())?;
                    if entry.path().join("plugin.json").is_file() {
                        if let Ok(name) = entry.file_name().into_string() {
                            names.insert(name);
                        }
                    }
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.to_string()),
        }
        let workers = self.workers.lock().unwrap_or_else(PoisonError::into_inner);
        names.extend(workers.keys().cloned());
        let active: BTreeMap<_, _> = workers
            .iter()
            .map(|(name, w)| (name.clone(), (w.revision.clone(), w.grant.clone())))
            .collect();
        drop(workers);
        let mut rows = Vec::new();
        for name in names {
            let running = active.get(&name);
            let mut row = json!({"name":name,"enabled":running.is_some(),"configured":file.contains_key(&name),"valid":false});
            if let Some(plugin) = Plugin::load(&root, &name) {
                let events = plugin.events();
                if let Some(targets) = plugin.targets().filter(|_| !events.is_empty()) {
                    let current = running.filter(|(revision, _)| *revision == plugin.revision);
                    row["valid"] = json!(true);
                    row["revision"] = json!(plugin.revision);
                    row["targets"] = json!(targets);
                    row["requiresContent"] = json!(plugin.content());
                    row["events"] = json!(events);
                    row["selected"] = json!(events
                        .into_iter()
                        .filter(|event| current.is_some_and(|(_, g)| g.includes(event)))
                        .collect::<Vec<_>>());
                }
            }
            rows.push(row);
        }
        Ok(json!(rows))
    }
}
