import { test } from "node:test";
import assert from "node:assert/strict";
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import {
  extensionId,
  HOST,
  install,
  plan,
  resetProfile,
  uninstall,
} from "../install.mjs";

const manifest = JSON.parse(
  readFileSync(new URL("../extension/manifest.json", import.meta.url), "utf8"),
);

test("the extension's id follows from its key, as Chrome derives it", () => {
  assert.equal(extensionId(manifest.key), "lpdkgpljmohcbddnnhiihbfiojkjjiac");
});

test("it installs for the browsers there are, allowing the extension alone, and removes what it wrote", () => {
  const home = mkdtempSync(join(tmpdir(), "gemini-web-home-"));
  mkdirSync(join(home, "Library", "Application Support", "Google", "Chrome"), {
    recursive: true,
  });
  const dir = join(home, ".agenthud", "gemini-web");
  const steps = plan({
    home,
    env: {},
    app: "/tmp/Agent HUD's build/Agent HUD",
    node: "/usr/local/bin/node",
  });
  assert.equal(steps.dir, dir);
  assert.deepEqual(steps.hosts, [
    join(
      home,
      "Library",
      "Application Support",
      "Google",
      "Chrome",
      "NativeMessagingHosts",
      HOST + ".json",
    ),
  ]);
  assert.match(
    steps.script,
    /exec '\/usr\/local\/bin\/node' '.*\/bridge\/main\.mjs' "\$@"/,
  );
  install(steps);
  const note = JSON.parse(readFileSync(steps.hosts[0], "utf8"));
  assert.deepEqual(note.allowed_origins, [
    "chrome-extension://lpdkgpljmohcbddnnhiihbfiojkjjiac/",
  ]);
  assert.equal(note.path, join(dir, "bridge", "run"));
  assert.equal(statSync(note.path).mode & 0o111, 0o111, "the launcher runs");
  assert.ok(
    existsSync(join(dir, "extension", "actions.js")),
    "the worker has the bridge's rules",
  );
  assert.ok(existsSync(join(dir, "bridge", "main.mjs")));
  const config = JSON.parse(readFileSync(join(dir, "config.json"), "utf8"));
  assert.equal(config.app, "/tmp/Agent HUD's build/Agent HUD");
  assert.equal(
    config.channel,
    join(
      home,
      "Library",
      "Application Support",
      "app.agenthud.mac",
      "hook-channel",
    ),
  );
  uninstall(steps);
  assert.ok(!existsSync(steps.hosts[0]));
  assert.ok(!existsSync(dir));
});

test("which Chrome profile is served is forgotten only while no bridge runs", () => {
  const home = mkdtempSync(join(tmpdir(), "gemini-web-home-"));
  const base = plan({ home, env: {}, app: "/x", node: "/usr/local/bin/node" });
  const steps = {
    ...base,
    config: { ...base.config, channel: join(home, "channel") },
  };
  mkdirSync(steps.dir, { recursive: true });
  const served = join(steps.dir, "profile.json");
  writeFileSync(served, JSON.stringify({ profile: "p1" }));
  const observers = join(home, "channel", "observers");
  mkdirSync(observers, { recursive: true });
  // A bridge that runs, standing by, says it is there.
  const there = join(
    observers,
    "gemini-web@" + process.pid + "-abcdef123456.json",
  );
  writeFileSync(there, "{}");
  const free = { lock: { holds: () => true, release() {} } };
  assert.deepEqual(resetProfile(steps, free), { ok: false, why: "running" });
  assert.ok(existsSync(served));
  rmSync(there);
  const held = { lock: { holds: () => false, release() {} } };
  assert.deepEqual(
    resetProfile(steps, held),
    { ok: false, why: "running" },
    "the one serving holds the lock",
  );
  assert.ok(existsSync(served));
  // A message handed in the profile served has not settled: it settles there, unless the person forces the reset.
  const owed = join(steps.dir, "pending.json");
  const handed = { session: "c1", kind: "handed", since: 1 };
  writeFileSync(owed, JSON.stringify([["m-1", handed]]));
  assert.deepEqual(resetProfile(steps, free), { ok: false, why: "handed" });
  assert.ok(existsSync(served));
  assert.deepEqual(resetProfile(steps, { ...free, force: true }), { ok: true });
  assert.equal(existsSync(served), false);
  writeFileSync(served, JSON.stringify({ profile: "p1" }));
  writeFileSync(
    owed,
    JSON.stringify([["m-2", { session: "c1", kind: "taken" }]]),
  );
  assert.deepEqual(
    resetProfile(steps, free),
    { ok: true },
    "none a page may have",
  );
});

test("a reset that cannot look for a bridge that runs does nothing", () => {
  const home = mkdtempSync(join(tmpdir(), "gemini-web-home-"));
  const base = plan({ home, env: {}, app: "/x", node: "/usr/local/bin/node" });
  const channel = join(home, "channel");
  const steps = { ...base, config: { ...base.config, channel } };
  mkdirSync(steps.dir, { recursive: true });
  mkdirSync(channel, { recursive: true });
  writeFileSync(join(channel, "observers"), ""); // a file where the folder would be
  const served = join(steps.dir, "profile.json");
  writeFileSync(served, JSON.stringify({ profile: "p1" }));
  const free = { lock: { holds: () => true, release() {} } };
  assert.deepEqual(resetProfile(steps, free), { ok: false, why: "running" });
  assert.ok(existsSync(served));
});
