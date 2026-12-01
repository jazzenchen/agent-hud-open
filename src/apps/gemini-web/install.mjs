#!/usr/bin/env node
// Installs Agent HUD's Gemini Web bridge for this user, or removes it.
//
//   node src/apps/gemini-web/install.mjs [--app "<Agent HUD's executable>"] [--all-browsers] [--dry-run]
//   node src/apps/gemini-web/install.mjs --uninstall
//   node src/apps/gemini-web/install.mjs --reset-profile [--force]
//
// It copies the bridge and the extension to ~/.agenthud/gemini-web (AGENT_HUD_GEMINI_WEB_DIR), writes the bridge's
// settings, and writes the native messaging host's note (`app.agenthud.gemini_web`) into Chrome's NativeMessagingHosts
// folder (with --all-browsers, each Chromium browser's installed here), allowing only the extension's own id. `--app`
// names the Agent HUD whose relay the bridge starts. Load <dir>/extension unpacked. `--reset-profile` forgets which
// Chrome profile the bridge serves, so the first to open Gemini next is; only with Chrome quit, as a bridge running
// serves its profile until it ends, and only once every message handed in that profile settled (`--force` resets
// anyway: those end as failed).
import { createHash } from "node:crypto";
import {
  cpSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { DEFAULT_APP, defaultChannel } from "./bridge/config.mjs";
import { owner } from "./bridge/owner.mjs";

export const HOST = "app.agenthud.gemini_web";
const here = dirname(fileURLToPath(import.meta.url));
/** Each browser's folder under ~/Library/Application Support whose NativeMessagingHosts Chrome-like browsers read:
 * Chrome alone unless `--all-browsers` asks for every one installed here. */
const CHROME = ["Google/Chrome"];
const BROWSERS = [
  ...CHROME,
  "Google/Chrome Beta",
  "Google/Chrome Canary",
  "Chromium",
  "Microsoft Edge",
  "BraveSoftware/Brave-Browser",
];

/** The id Chrome gives an extension whose manifest carries `key`: its SHA-256, first 32 hex digits as a–p. */
export function extensionId(key) {
  const digest = createHash("sha256")
    .update(Buffer.from(key, "base64"))
    .digest("hex")
    .slice(0, 32);
  return [...digest]
    .map((digit) => String.fromCharCode(97 + parseInt(digit, 16)))
    .join("");
}

/** A path as one word of a POSIX shell. */
const quoted = (path) => "'" + path.replaceAll("'", "'\\''") + "'";

export function plan({
  home = homedir(),
  env = process.env,
  app,
  node = process.execPath,
  browsers = CHROME,
} = {}) {
  const dir =
    env.AGENT_HUD_GEMINI_WEB_DIR || join(home, ".agenthud", "gemini-web");
  const manifest = JSON.parse(
    readFileSync(join(here, "extension", "manifest.json"), "utf8"),
  );
  const id = extensionId(manifest.key);
  const launcher = join(dir, "bridge", "run");
  return {
    dir,
    id,
    launcher,
    extension: join(dir, "extension"),
    script: `#!/bin/sh\n# Chrome starts this as Agent HUD's Gemini Web bridge (${HOST}).\nexec ${quoted(node)} ${quoted(join(dir, "bridge", "main.mjs"))} "$@"\n`,
    config: { app: app || DEFAULT_APP, channel: defaultChannel(home) },
    note: {
      name: HOST,
      description: "Agent HUD: the Gemini Web bridge",
      path: launcher,
      type: "stdio",
      allowed_origins: [`chrome-extension://${id}/`],
    },
    hosts: browsers
      .map((browser) => join(home, "Library", "Application Support", browser))
      .filter((folder) => existsSync(folder))
      .map((folder) => join(folder, "NativeMessagingHosts", HOST + ".json")),
  };
}

export function install(steps) {
  mkdirSync(steps.dir, { recursive: true, mode: 0o700 });
  for (const part of ["bridge", "extension"]) {
    rmSync(join(steps.dir, part), { recursive: true, force: true });
    cpSync(join(here, part), join(steps.dir, part), { recursive: true });
  }
  // The worker reads Gemini's asks with the bridge's own rules.
  cpSync(
    join(here, "bridge", "actions.mjs"),
    join(steps.extension, "actions.js"),
  );
  writeFileSync(steps.launcher, steps.script, { mode: 0o755 });
  writeFileSync(
    join(steps.dir, "config.json"),
    JSON.stringify(steps.config, null, 2) + "\n",
    { mode: 0o600 },
  );
  for (const file of steps.hosts) {
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, JSON.stringify(steps.note, null, 2) + "\n");
  }
}

/** Whether a Gemini Web bridge says it runs: every one, serving or standing by, says it is there in the hook
 * channel's observers/ (`mailbox.mjs`) as it starts. */
export function running(channel) {
  if (!channel) return false;
  let names = [];
  try {
    names = readdirSync(join(channel, "observers"));
  } catch (error) {
    // No observer folder: none says it runs. Any other failure to look says nothing, so one may.
    if (error?.code !== "ENOENT") return true;
  }
  const there = names.some((name) => {
    const pid = Number(/^gemini-web@(\d+)-[0-9a-f]+\.json$/.exec(name)?.[1]);
    if (!(pid > 1)) return false;
    try {
      process.kill(pid, 0);
      return true;
    } catch (error) {
      return error?.code === "EPERM";
    }
  });
  return there;
}

/** Whether a message handed in the profile served may still be owed (`pending.mjs`): it may have gone to Gemini, so
 * it settles in that profile. A ledger that cannot be read says nothing, so one may be. */
function handedOwed(dir) {
  let text;
  try {
    text = readFileSync(join(dir, "pending.json"), "utf8");
  } catch (error) {
    return error?.code !== "ENOENT";
  }
  try {
    const entries = JSON.parse(text);
    return (
      !Array.isArray(entries) ||
      entries.some(([, entry]) => entry?.kind === "handed")
    );
  } catch {
    return true;
  }
}

/** Forgets which Chrome profile the bridge serves: `{ ok }`, or `{ ok: false, why }` and nothing changed while a
 * bridge runs ("running") or a message handed in the profile served has not settled ("handed", unless `force`). */
export function resetProfile(
  steps,
  { lock = owner(join(steps.dir, "bridge.lock")), force = false } = {},
) {
  // The hook channel the installed bridge reads: its settings' own, else the one this install would write.
  let channel = steps.config.channel;
  try {
    const written = JSON.parse(
      readFileSync(join(steps.dir, "config.json"), "utf8"),
    );
    if (typeof written.channel === "string") channel = written.channel;
  } catch {
    /* Not installed yet, or no settings: this install's. */
  }
  // The one serving holds the lock: the note goes while this holds it, so none reads it meanwhile.
  if (running(channel) || !lock.holds()) return { ok: false, why: "running" };
  try {
    if (!force && handedOwed(steps.dir)) return { ok: false, why: "handed" };
    rmSync(join(steps.dir, "profile.json"), { force: true });
    return { ok: true };
  } finally {
    lock.release();
  }
}

export function uninstall(steps) {
  for (const file of steps.hosts) rmSync(file, { force: true });
  rmSync(steps.dir, { recursive: true, force: true });
}

function main(argv) {
  const at = argv.indexOf("--app");
  const steps = plan({
    app: at >= 0 ? argv[at + 1] : undefined,
    // Removing looks in every browser's folder, so a note written with --all-browsers goes too.
    browsers:
      argv.includes("--all-browsers") || argv.includes("--uninstall")
        ? BROWSERS
        : CHROME,
  });
  if (argv.includes("--reset-profile")) {
    const done = resetProfile(steps, { force: argv.includes("--force") });
    const said = {
      running:
        "A Gemini Web bridge is running: quit Chrome, then run this again.",
      handed:
        "A message handed in the Chrome profile Gemini Web serves has not settled: open Gemini in that profile until it does (ten minutes at most), quit Chrome, and run this again; or add --force to reset anyway, and it ends as failed.",
    };
    console.log(
      done.ok
        ? "Forgot which Chrome profile Gemini Web serves: the first profile to open Gemini next is the one."
        : said[done.why],
    );
    if (!done.ok) process.exitCode = 1;
    return;
  }
  if (argv.includes("--uninstall")) {
    uninstall(steps);
    console.log(
      `Removed ${steps.dir} and the host notes:\n  ${steps.hosts.join("\n  ") || "(none)"}`,
    );
    return;
  }
  const summary = [
    `Bridge and extension: ${steps.dir}`,
    `Extension id: ${steps.id}`,
    `Agent HUD it calls: ${steps.config.app}`,
    `Hook channel: ${steps.config.channel ?? "(none: set channel in config.json)"}`,
    `Host notes:\n  ${steps.hosts.join("\n  ") || "(no Chromium browser found)"}`,
  ];
  if (argv.includes("--dry-run")) {
    console.log(["Would install:", ...summary].join("\n"));
    return;
  }
  install(steps);
  console.log(
    [
      "Installed.",
      ...summary,
      "",
      "Next: open chrome://extensions, turn on Developer mode, Load unpacked, and choose",
      `  ${steps.extension}`,
      "then reload gemini.google.com. The Agent HUD panel shows at the bottom right.",
    ].join("\n"),
  );
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href)
  main(process.argv.slice(2));
