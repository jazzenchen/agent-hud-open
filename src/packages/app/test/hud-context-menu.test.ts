import { test } from "node:test";
import assert from "node:assert/strict";
import { shouldOpenHUDContextMenu } from "../src/lib/hud-context-menu.ts";

test("opens the HUD context menu on ordinary HUD surfaces", () => {
  const pill = { closest: () => null, isContentEditable: false };
  assert.equal(shouldOpenHUDContextMenu(pill, ""), true);
  assert.equal(shouldOpenHUDContextMenu(pill, "   "), true);
  assert.equal(shouldOpenHUDContextMenu(null, ""), true);
});

test("keeps the native editing menu on inputs, contenteditable nodes and active selections", () => {
  const pill = { closest: () => null, isContentEditable: false };
  const input = {
    closest: (selector: string) => (selector.includes("input") ? {} : null),
    isContentEditable: false,
  };
  const editable = { closest: () => null, isContentEditable: true };

  assert.equal(shouldOpenHUDContextMenu(input, ""), false);
  assert.equal(shouldOpenHUDContextMenu(editable, ""), false);
  assert.equal(shouldOpenHUDContextMenu(pill, "copied text"), false);
});
