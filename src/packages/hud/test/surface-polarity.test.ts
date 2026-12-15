import assert from "node:assert/strict";
import test from "node:test";
import { defaultHUDConfig } from "../src/model.ts";
import {
  dockTransparency,
  hudLook,
  panelTransparency,
} from "../src/scene/hud-ground.ts";

test("panelSurface and hudSurface can use opposite light/dark appearances on the same screen", () => {
  const config = {
    ...defaultHUDConfig,
    mode: "simple" as const,
    appearance: "dark" as const,
    panelSurface: { appearance: "light" as const, transparency: 0.15 },
    hudSurface: { appearance: "dark" as const, transparency: 0.05 },
  };
  const look = hudLook(config, false);
  assert.equal(look.light, true, "panel honors explicit light appearance");
  assert.equal(
    look.dockLight,
    false,
    "Simple dock honors explicit dark appearance",
  );
  assert.equal(panelTransparency(config), 0.15);
  assert.equal(dockTransparency(config), 0.05);
});

test("Notch mode keeps hardware-black dock polarity independent of panelSurface", () => {
  const config = {
    ...defaultHUDConfig,
    mode: "notch" as const,
    hasNotch: true,
    appearance: "dark" as const,
    panelSurface: { appearance: "light" as const, transparency: 0.1 },
    hudSurface: { appearance: "light" as const, transparency: 0.5 },
  };
  const look = hudLook(config, false);
  assert.equal(look.light, true, "expanded panel can still be light");
  assert.equal(look.dockLight, false, "Notch dock ignores hudSurface override");
  assert.equal(dockTransparency(config), 0.1);
});

test("a light chosen for the panel or the dock takes the dark ink once its ground has darkened", () => {
  const config = {
    ...defaultHUDConfig,
    mode: "simple" as const,
    appearance: "dark" as const,
    clearGlass: false,
    panelSurface: { appearance: "light" as const, transparency: 0.8 },
    hudSurface: { appearance: "light" as const, transparency: 0.8 },
  };
  const look = hudLook(config, false);
  assert.equal(look.light, false, "panel reads dark over a darkened ground");
  assert.equal(look.dockLight, false, "dock reads dark over a darkened ground");
  // Below the turn both stay light.
  const clearer = hudLook(
    {
      ...config,
      panelSurface: { appearance: "light" as const, transparency: 0.3 },
      hudSurface: { appearance: "light" as const, transparency: 0.3 },
    },
    false,
  );
  assert.equal(clearer.light, true);
  assert.equal(clearer.dockLight, true);
});
