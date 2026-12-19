// Resetting a screen's panel clears the whole layout and the screen's own
// panel surface (without counting inherited All-screens surface fields as a
// resettable override), and Undo restores what Reset cleared.
import { test } from "node:test";
import assert from "node:assert/strict";
import { defaultHUDConfig, type HUDConfig } from "@agent-hud/hud/model";
import {
  isPanelDefault,
  panelResetPatch,
  panelUndoPatch,
} from "../src/settings/display/panel-reset.ts";

function configWith(patch: Partial<HUDConfig> = {}): HUDConfig {
  return { ...defaultHUDConfig, ...patch };
}

test("default and un-normalized default layouts read as default", () => {
  assert.equal(isPanelDefault(configWith()), true);
  assert.equal(
    isPanelDefault(
      configWith({
        panelLayout: {
          order: [],
          countdown: true,
          sections: [
            "blocks",
            "tokens",
            "sessions",
            "quotaHistory",
            "planValue",
          ],
          hiddenSections: ["quotaHistory", "planValue"],
          style: { spacing: "regular", separators: true, width: 540 },
        },
      }),
    ),
    true,
  );
  assert.equal(
    isPanelDefault(configWith({ panelLayout: { hiddenSections: [] } })),
    true,
  );
});

test("any layout customization or own panel surface enables Reset", () => {
  assert.equal(
    isPanelDefault(
      configWith({
        panelLayout: {
          custom: { orbs: { type: "row", children: [] } },
        },
      }),
    ),
    false,
  );
  assert.equal(
    isPanelDefault(
      configWith({ panelLayout: { style: { separators: false } } }),
    ),
    false,
  );
  assert.equal(
    isPanelDefault(
      configWith({ panelLayout: { blocks: { claude: { widget: "rings" } } } }),
    ),
    false,
  );
  assert.equal(
    isPanelDefault(
      configWith({
        panelLayout: {
          sections: [
            "blocks",
            "tokens",
            "sessions",
            "quotaHistory",
            "planValue",
          ],
          hiddenSections: ["planValue"],
        },
      }),
    ),
    false,
  );
  assert.equal(
    isPanelDefault(
      configWith({
        panelLayout: {
          sections: [
            "blocks",
            "tokens",
            "sessions",
            "quotaHistory",
            "planValue",
          ],
        },
      }),
    ),
    false,
  );
  assert.equal(
    isPanelDefault(
      configWith({ panelLayout: { hud: { agents: ["claude"] } } }),
    ),
    false,
  );
  assert.equal(
    isPanelDefault(configWith(), {
      backgroundImage: "/tmp/diablo-frame.svg",
      transparency: 1,
    }),
    false,
  );
});

test("inherited All-screens panel surface alone does not keep Reset enabled", () => {
  assert.equal(
    isPanelDefault(
      configWith({ panelSurface: { glass: "regular" } }),
      undefined,
    ),
    true,
  );
  assert.equal(
    isPanelDefault(configWith({ panelSurface: { glass: "regular" } }), {
      glass: "regular",
    }),
    false,
  );
});

test("panelResetPatch clears layout and surface, and panelUndoPatch captures only own surface", () => {
  const reset = panelResetPatch();
  assert.deepEqual(reset.panelLayout, {});
  assert.equal(reset.panelSurface, null);

  const customLayout = {
    style: { separators: false },
    custom: { orbs: { type: "row" } },
  };
  const undoWithOwn = panelUndoPatch(
    configWith({
      panelLayout: customLayout,
      panelSurface: { glass: "regular", backgroundImage: "/tmp/frame.svg" },
    }),
    { backgroundImage: "/tmp/frame.svg" },
  );
  assert.deepEqual(undoWithOwn.panelLayout, customLayout);
  assert.deepEqual(undoWithOwn.panelSurface, {
    backgroundImage: "/tmp/frame.svg",
  });

  const undoInheritedOnly = panelUndoPatch(
    configWith({
      panelLayout: customLayout,
      panelSurface: { glass: "regular" },
    }),
    undefined,
  );
  assert.equal(undoInheritedOnly.panelSurface, null);
});
