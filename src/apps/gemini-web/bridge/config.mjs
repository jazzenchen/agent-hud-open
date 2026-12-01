// Where the bridge keeps its files and finds Agent HUD: `config.json` in its folder (written by install.mjs), else the
// channel note a product build of Agent HUD writes (`channel.mjs`), else the macOS app's own folders.
import { readFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";

export const DEFAULT_APP =
  "/Applications/Agent HUD.app/Contents/MacOS/Agent HUD";

/** The folder of Agent HUD's hook channel the note in `channel.mjs` names, if one does. */
export function noted(dir) {
  try {
    const text = readFileSync(join(dir, "channel.mjs"), "utf8");
    const match = /export const CHANNEL = ("(?:[^"\\]|\\.)*")/.exec(text);
    return match ? JSON.parse(match[1]) : null;
  } catch {
    return null;
  }
}

/** Agent HUD's hook channel when nothing names it: the macOS app's data folder. */
export function defaultChannel(home, platform = process.platform) {
  return platform === "darwin"
    ? join(
        home,
        "Library",
        "Application Support",
        "app.agenthud.mac",
        "hook-channel",
      )
    : null;
}

export function settings(
  env = process.env,
  home = homedir(),
  platform = process.platform,
) {
  const dir =
    env.AGENT_HUD_GEMINI_WEB_DIR || join(home, ".agenthud", "gemini-web");
  let file = {};
  try {
    file = JSON.parse(readFileSync(join(dir, "config.json"), "utf8"));
  } catch {
    /* No settings yet: the defaults. */
  }
  const text = (value) =>
    typeof value === "string" && value.trim() ? value : null;
  return {
    dir,
    channel: text(file.channel) ?? noted(dir) ?? defaultChannel(home, platform),
    app: text(file.app) ?? DEFAULT_APP,
    turns: join(dir, "turns"),
    log: join(dir, "bridge.log"),
  };
}
