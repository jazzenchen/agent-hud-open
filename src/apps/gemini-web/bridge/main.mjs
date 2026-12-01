#!/usr/bin/env node
// Agent HUD's Gemini Web bridge, as Chrome starts it: the native messaging host of the Gemini Web extension
// (`app.agenthud.gemini_web`), with the extension's origin as its argument. It lives while the extension's port is
// open. Standard output is the browser's: nothing is printed, and what happens goes to the bridge's log.
import { join } from "node:path";
import { bridge, VERSION } from "./bridge.mjs";
import { settings } from "./config.mjs";
import { logger } from "./log.mjs";
import { mailbox } from "./mailbox.mjs";
import { nativePort } from "./native.mjs";
import { owner } from "./owner.mjs";
import { pending } from "./pending.mjs";
import { profiles } from "./profile.mjs";
import { SOURCE, turnRecords } from "./records.mjs";
import { Relay } from "./relay.mjs";

const config = settings();
const log = logger(config.log);
const port = nativePort(process.stdin, process.stdout);
const running = bridge({
  port,
  box: mailbox(config.channel, SOURCE),
  records: turnRecords(config.turns),
  relay: new Relay(config.app),
  owner: owner(join(config.dir, "bridge.lock")),
  served: profiles(join(config.dir, "profile.json")),
  taken: pending(join(config.dir, "pending.json")),
  channel: config.channel,
  log,
});
log("start", {
  version: VERSION,
  channel: Boolean(config.channel),
  origin: process.argv[2] ?? null,
});
const stop = (code) => {
  running.stop();
  log("stop", { code });
  process.exit(code);
};
port.on("end", () => stop(0));
process.on("SIGTERM", () => stop(0));
process.on("uncaughtException", (error) => {
  log("crash", { error: String(error?.stack ?? error) });
  stop(1);
});
