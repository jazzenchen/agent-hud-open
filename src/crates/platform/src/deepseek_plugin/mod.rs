//! Agent HUD's plugin for DeepSeek Harness (`agent-hud.mjs`), and the folder
//! it shares with the app. With it, Agent HUD knows which Harness session
//! called one of its MCP tools, can leave words for a running session as its
//! next message, can ask a running Harness host for a new session, and shows the questions and approvals a session waits on in
//! the HUD, next to Harness's own cards: whichever is answered first wins.
//!
//! Installing it writes the module and one marked row in the home patch
//! (`clients::deepseek::patch`) of every home Harness runs in here
//! (`clients::deepseek::homes`), which every Harness host of that home reads,
//! the Desktop app's included, and reloads when it changes. The row's id carries
//! the module's version and where the app's folder is, and the file's name
//! the version, because Harness does not reload a new file or folder under an
//! id it already runs.
//!
//! The folder holds what the plugin writes (`sessions/` and `hosts/`
//! check-ins, `calls/` notes, `asks/` waiting questions and approvals) and
//! what the app writes (`prompts/` words for a session, `starts/` new sessions
//! asked of a host, `archives/` sessions a host is to archive or restore,
//! `asks/<id>.answer`, `app.json` while the app watches
//! asks). Check-ins and prompts are the Claude Code plugin's
//! protocol, read and written with `ClaudeChannel`'s code. A host's check-in
//! also says how Agent HUD's MCP tools stand in it, and a session's whether
//! it has them (`HudTools`): Harness can turn them off unseen.
use crate::clients::deepseek::{
    homes,
    patch::{self, Block},
};
use crate::hud_tools::Places;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

mod archives;
pub mod asks;
mod channel;
mod queue;
mod starts;
mod tools;

pub(crate) use archives::{Archived, ARCHIVE_LIFETIME};
pub use channel::DeepSeekChannel;
pub use starts::{Host, Started, START_LIFETIME};
pub use tools::{HudTools, StaleClient, ToolsClient, ToolsState};

/// The plugin module Harness loads.
pub const SCRIPT: &str = concat!(
    include_str!("agent-hud.mjs"),
    include_str!("agent-hud-inbox.mjs"),
    include_str!("agent-hud-starts.mjs"),
    include_str!("agent-hud-steer.mjs"),
    include_str!("agent-hud-queue.mjs"),
    include_str!("agent-hud-archive.mjs"),
    include_str!("agent-hud-tools.mjs")
);
/// A note older than this belongs to a call that ended without removing it.
pub const CALL_LIFETIME: Duration = Duration::from_secs(120);
pub use crate::claude_plugin::STEER_LIFETIME;
/// Every version's row id starts with this.
const ROW: &str = "agent-hud-plugin";

const PLUGIN: Block = Block {
    start: "# >>> agent-hud-plugin (added by Agent HUD; remove it in Agent HUD's Settings)",
    end: "# <<< agent-hud-plugin",
    count: rows,
    by_hand: "DeepSeek Harness's cordis.patch.yml already loads an Agent HUD plugin that Agent HUD did not add. Change or remove it there by hand.",
    layout: "DeepSeek Harness's cordis.patch.yml is not a list Agent HUD can add to safely. Add Agent HUD's plugin there by hand.",
    layout_remove: "DeepSeek Harness's cordis.patch.yml is not a list Agent HUD can change safely. Remove Agent HUD's plugin there by hand.",
};

/// The module's version: the start of its text's SHA-256.
pub fn version() -> String {
    Sha256::digest(SCRIPT.as_bytes())
        .iter()
        .take(6)
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The module's file name, which changes with its version.
pub fn file_name() -> String {
    format!("agent-hud-{}.mjs", version())
}

/// The channel folder in the app's data folder.
pub fn channel_directory(data: &Path) -> PathBuf {
    data.join("deepseek-channel")
}

/// The folder the module is written to, in the app's data folder.
pub fn plugin_directory(data: &Path) -> PathBuf {
    data.join("deepseek-plugin")
}

/// How many patches load a plugin under one of Agent HUD's row ids.
fn rows(items: &[Value]) -> usize {
    patch::inserted(items)
        .filter(|plugin| plugin["id"].as_str().is_some_and(|id| id.starts_with(ROW)))
        .count()
}

/// The row's id: the module's version, then a short hash of `channel`. A
/// moved data folder gets a new id, so Harness drops the module that writes
/// to the old folder and loads the one in the new folder.
fn row_id(channel: &Path) -> String {
    let place: String = Sha256::digest(channel.to_string_lossy().as_bytes())
        .iter()
        .take(3)
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("{ROW}-{}-{place}", version())
}

/// The row that loads `file` and points it at `channel`.
fn block(file: &Path, channel: &Path) -> String {
    format!(
        "{start}\n\
         - insert:\n\
         \x20   - id: {id}\n\
         \x20     name: {file}\n\
         \x20     config:\n\
         \x20       channel: {channel}\n\
         {end}\n",
        start = PLUGIN.start,
        end = PLUGIN.end,
        id = row_id(channel),
        file = patch::quoted(&file.to_string_lossy()),
        channel = patch::quoted(&channel.to_string_lossy()),
    )
}

/// The text of a home's own patch.
fn home_patch(home: &Path) -> Option<String> {
    crate::hud_tools::read(&homes::patch_file(home))
        .ok()
        .flatten()
}

fn home_installed(home: &Path) -> bool {
    home_patch(home)
        .is_some_and(|text| PLUGIN.current(&text).is_some() && PLUGIN.listed(Some(&text)))
}

/// Whether every home's patch loads the plugin through Agent HUD's row.
pub fn installed(places: &Places) -> bool {
    places.deepseek_homes().iter().all(|it| home_installed(it))
}

/// Whether a home has Agent HUD's row, in its own patch or copied into a
/// profile's: the person has the plugin, though a desktop app put in since
/// may not.
pub fn installed_somewhere(places: &Places) -> bool {
    let homes = places.deepseek_homes();
    homes
        .iter()
        .any(|it| home_installed(it) || PLUGIN.copied(it))
}

/// Whether Agent HUD's row in every home loads this version of `file` with
/// `channel`, with no copy of a row left in a profile.
pub fn installed_as(places: &Places, file: &Path, channel: &Path) -> bool {
    let block = block(file, channel);
    places.deepseek_homes().iter().all(|home| {
        home_patch(home).is_some_and(|text| PLUGIN.current(&text).as_ref() == Some(&block))
            && !PLUGIN.copied(home)
    })
}

/// Adds Agent HUD's row for `file` and `channel` to every home (`Some`), or
/// takes it out (`None`), copies in profiles included. Returns whether a file
/// changed. A file Agent HUD cannot edit without risk to the rest of it is
/// refused, as is a row it did not write.
pub fn set_row(places: &Places, plugin: Option<(&Path, &Path)>) -> Result<bool, String> {
    let block = plugin.map(|(file, channel)| block(file, channel));
    homes::each(&places.deepseek_homes(), |home| {
        PLUGIN.set(home, block.as_deref())
    })
}

/// Whether a process here is a Harness host or the app around one: its
/// command line names Harness's own package, or its program is a desktop app
/// built on it. False when the processes cannot be read.
pub fn harness_runs() -> bool {
    crate::os::harness_processes().is_ok_and(|all| {
        all.iter()
            .any(|process| is_harness(&process.executable, &process.command))
    })
}

fn is_harness(executable: &str, command: &str) -> bool {
    const PROGRAMS: [&str; 4] = [
        "deepseek harness",
        "dsh next",
        "dsh desktop",
        "dsh desktop beta",
    ];
    let name = executable.rsplit(['/', '\\']).next().unwrap_or("");
    let name = name.to_ascii_lowercase();
    PROGRAMS.contains(&name.strip_suffix(".exe").unwrap_or(&name))
        || command
            .replace('\\', "/")
            .contains("node_modules/@deepseek-ai/dsh")
}

/// The module's files of other versions in `folder`, beside `current`.
fn other_versions(folder: &Path, current: &Path) -> Vec<PathBuf> {
    let Ok(files) = fs::read_dir(folder) else {
        return Vec::new();
    };
    files
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            path != current && name.starts_with("agent-hud-") && name.ends_with(".mjs")
        })
        .collect()
}

/// Brings the module's files of other versions in `folder` up to this one,
/// `current`. They stay: a row the person copied to a place Agent HUD does
/// not know names one by its file name, and with the file gone that Harness
/// would keep sending through the HUD tools and take no message (Open #266).
pub fn update_other_versions(folder: &Path, current: &Path) {
    for path in other_versions(folder, current) {
        if fs::read(&path).ok().as_deref() != Some(SCRIPT.as_bytes()) {
            let _ = crate::claude_plugin::write_private(&path, SCRIPT.as_bytes());
        }
    }
}

/// Removes every version of the module from `folder`.
pub fn remove_plugin(folder: &Path) {
    for path in other_versions(folder, Path::new("")) {
        let _ = fs::remove_file(path);
    }
    let _ = fs::remove_dir(folder);
}

#[cfg(test)]
mod tests;
