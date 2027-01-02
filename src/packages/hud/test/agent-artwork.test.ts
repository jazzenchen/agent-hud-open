import { test } from "node:test";
import assert from "node:assert/strict";
import {
  agentArtwork,
  agentArtworkKey,
  sessionArtworkSource,
  agentVendorName,
  setCustomAgentIcons,
} from "../src/agent-artwork.ts";
import { botSpecs } from "../src/bots/bot-spec.ts";

test("an agent without its own artwork keeps its vendor's name", () => {
  assert.equal(agentVendorName("droid"), "Factory Droid");
  // It is drawn with the fallback mark.
  assert.equal(agentArtwork("droid"), null);
  assert.equal(agentVendorName("qoder-cn"), "Qoder CN");
  assert.equal(agentVendorName("QoderWork"), "QoderWork");
  assert.equal(agentVendorName("codebuddy-cn"), "CodeBuddy CN");
  assert.equal(agentVendorName("minimax-code"), "MiniMax Code");
  assert.equal(agentVendorName("someone-new"), "someone-new");
});

test("the Ark display name resolves to its color mark and native bot spec on both themes", () => {
  const name = agentVendorName("ark");
  assert.equal(name, "Volcengine Ark");
  assert.equal(agentArtworkKey(name), "ark");
  for (const light of [false, true]) {
    const artwork = agentArtwork(name, light);
    assert.equal(artwork?.file, "ark");
    assert.equal(artwork?.tint, null);
    assert.equal(artwork?.template, false);
    const bot = botSpecs(light).ark;
    assert.ok(bot);
    assert.equal(bot.shape.kind, "outline");
    assert.equal(bot.paint, undefined);
  }
});

test("separate domestic providers keep distinct keys while sharing brand artwork", () => {
  assert.equal(agentArtworkKey("trae"), "trae");
  assert.equal(agentArtworkKey("trae-cn"), "trae-cn");
  assert.equal(agentVendorName("trae-cn"), "TRAE CN");
  for (const source of ["trae", "trae-cn"]) {
    const artwork = agentArtwork(source);
    assert.equal(artwork?.file, "trae");
    assert.equal(artwork?.template, true);
    assert.equal(artwork?.tint, "#ffffff");
  }
  assert.equal(agentArtwork("trae", true)?.tint, "#1d1d1f");

  assert.equal(agentArtworkKey("qoder-cn"), "qoder-cn");
  assert.equal(agentArtworkKey("qoder-work"), "qoder-work");
  assert.equal(agentArtworkKey("QoderWork"), "qoder-work");
  assert.equal(agentArtwork("qoder-cn", false)?.file, "qoder-dark");
  assert.equal(agentArtwork("qoder-work", true)?.file, "qoder");
  assert.equal(agentArtwork("codebuddy-cn")?.file, "codebuddy");
  assert.equal(agentArtwork("minimax-code")?.file, "minimax");
});

test("custom agent icons resolve validated PNG/WebP data URLs and reject unsafe ones", () => {
  const png =
    "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=";
  const webp = "data:image/webp;base64,UklGRh4AAABXRUJQVlA4TBEAAAAvAAAAAAfQ";
  setCustomAgentIcons({
    "custom-muse": png,
    "custom-gemini": webp,
    "custom-svg": "data:image/svg+xml;base64,PHN2Zz48L3N2Zz4=",
    "custom-http": "https://example.com/icon.png",
  });
  try {
    const muse = agentArtwork("custom-muse");
    assert.equal(muse?.key, "custom-muse");
    assert.equal(muse?.url, png);
    assert.equal(muse?.tint, null);
    assert.equal(muse?.template, false);
    assert.equal(agentArtwork("custom-gemini")?.url, webp);
    assert.equal(agentArtwork("custom-svg"), null);
    assert.equal(agentArtwork("custom-http"), null);
    assert.equal(agentArtwork("custom-missing"), null);
  } finally {
    setCustomAgentIcons(null);
  }
  assert.equal(agentArtwork("custom-muse"), null);
});

test("Grok Build keeps Cursor addresses but uses its own mark in lists and details", () => {
  const source = "cursor";
  for (const session of [
    { source, clientId: "grok-build" },
    { source, client: "Grok Build" },
  ]) {
    assert.equal(agentArtwork(sessionArtworkSource(session))?.key, "grok");
  }
  assert.equal(sessionArtworkSource({ source, clientId: "cursor" }), "cursor");
  assert.equal(sessionArtworkSource({ source }), "cursor");
  for (const client of ["grok-cli", "grok-build"])
    assert.equal(agentArtworkKey(client), "grok");
});

test("WorkBuddy International keeps its own name and key while sharing WorkBuddy's artwork", () => {
  assert.equal(agentVendorName("workbuddy"), "WorkBuddy");
  assert.equal(agentVendorName("workbuddy-intl"), "WorkBuddy International");
  assert.equal(agentArtworkKey("workbuddy"), "workbuddy");
  assert.equal(agentArtworkKey("workbuddy-intl"), "workbuddy-intl");
  assert.notEqual(
    agentArtworkKey("workbuddy-intl"),
    agentArtworkKey("workbuddy"),
  );
  assert.equal(agentArtwork("workbuddy-intl")?.file, "workbuddy");
  assert.equal(agentArtwork("WorkBuddy International")?.file, "workbuddy");
});
