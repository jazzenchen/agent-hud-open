// Turning on Copilot quota reading asks for confirmation each time and names
// the GitHub sign-in locations read on this operating system.
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  copilotConsentBody,
  copilotConsentPlatform,
  copilotQuotaToggle,
} from "../src/settings/agents/copilot-quota.ts";

const identity = (text: string) => text;

test("switching Copilot quota from off to on requires confirmation", () => {
  assert.equal(copilotQuotaToggle(false, true), "confirm");
});

test("switching Copilot quota from on to off disables without confirmation", () => {
  assert.equal(copilotQuotaToggle(true, false), "disable");
});

test("repeated same-state switches are no-ops", () => {
  assert.equal(copilotQuotaToggle(false, false), "noop");
  assert.equal(copilotQuotaToggle(true, true), "noop");
});

test("platform resolution prefers platformCapabilities.os over connection.platform", () => {
  assert.equal(
    copilotConsentPlatform({
      platform: "linux",
      platformCapabilities: { os: "windows" },
    }),
    "windows",
  );
  assert.equal(
    copilotConsentPlatform({
      platform: "macos",
      platformCapabilities: {},
    }),
    "macos",
  );
  assert.equal(copilotConsentPlatform({ platform: "linux" }), "other");
  assert.equal(copilotConsentPlatform({}), "other");
});

const configFiles = [
  "~/.config/gh/hosts.yml",
  "~/.config/github-copilot/apps.json",
];
for (const [platform, files, store, excluded] of [
  ["macos", configFiles, "macOS keychain", /Windows/i],
  [
    "windows",
    [
      "%APPDATA%\\GitHub CLI\\hosts.yml",
      "%LOCALAPPDATA%\\github-copilot\\apps.json",
    ],
    "Windows Credential Manager",
    /macOS/i,
  ],
  ["other", configFiles, "system credential store", /macOS|Windows/i],
] as const) {
  test(
    "Copilot consent names the sign-in sources and endpoint on " + platform,
    () => {
      const text = copilotConsentBody(platform, identity);
      for (const detail of [
        "GH_TOKEN",
        "GITHUB_TOKEN",
        "gh:github.com",
        "hosts.json",
        "api.github.com",
        store,
        ...files,
      ]) {
        assert.ok(text.includes(detail), detail);
      }
      assert.doesNotMatch(text, excluded);
      if (platform === "macos")
        assert.match(text, /macOS may ask for keychain access/);
    },
  );
}
