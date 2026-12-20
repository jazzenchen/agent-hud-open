// Words that differ by system: Option and the menu bar on the Mac, Alt and
// the tray on Windows and Linux.
import { test } from "node:test";
import assert from "node:assert/strict";
import type { PlatformCapabilities } from "@agent-hud/protocol";
import { snapshotWith } from "@agent-hud/protocol/test-fixtures";
import { usesMacWords } from "../src/lib/host-os.ts";
import { hudStepText } from "../src/guide/copy.ts";

const identity = (text: string) => text;
const on = (platform: string, os?: PlatformCapabilities["os"]) =>
  snapshotWith({
    connection: {
      platform,
      status: "connected",
      message: null,
      platformCapabilities: os && {
        os,
        validation: "unverified",
        clientDiscovery: "implemented",
        portableAccountReaders: {
          claude: "unverified",
          codex: "unverified",
          cursor: "unverified",
          deepseek: "unverified",
        },
        antigravityLocalService: "unverified",
        legacyMacHistory: false,
        scripts: "build-time-embedded",
      },
    },
  });

test("only Windows and Linux leave the Mac's words", () => {
  assert.equal(usesMacWords(on("macos")), true);
  assert.equal(usesMacWords(on("windows")), false);
  assert.equal(usesMacWords(on("linux")), false);
  assert.equal(usesMacWords(on("Desktop", "windows")), false);
  assert.equal(usesMacWords(on("Desktop")), true);
  assert.equal(usesMacWords(null), true);
});

test("the guide names the key this system uses", () => {
  const place = {
    mode: "notch",
    edge: "top",
    requiresOptionToOpen: true,
  } as const;
  assert.match(hudStepText(place, false, identity).body, /^Hold Option/);
  assert.match(hudStepText(place, false, identity, false).body, /^Hold Alt/);
});
