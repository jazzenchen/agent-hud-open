import { test } from "node:test";
import assert from "node:assert/strict";
import { botSpecs, portraitStyles } from "../src/bots/bot-spec.ts";

// The public build draws each agent's own artwork. The orange single-lens face
// is an optional style a build (or the dock's `#monocle` hash) may ask for.
test("the default build keeps every agent's own artwork", () => {
  portraitStyles.monocle = false;
  const specs = botSpecs(false);
  assert.equal(specs.openai.portrait, undefined);
  assert.equal(specs.trae.portrait, "trae");
});

test("the openai robot keeps the author's own shape, radius and spin", () => {
  portraitStyles.monocle = false;
  const openai = botSpecs(false).openai;
  assert.equal(openai.radius, 0.37);
  assert.deepEqual(openai.shape, { kind: "outline", keep: 1.1, smooth: 5 });
  assert.equal(openai.spin, 7);
  assert.equal(openai.crossesEyes, true);
});

test("a build may opt into the orange single-lens face", () => {
  portraitStyles.monocle = true;
  try {
    const specs = botSpecs(false);
    assert.equal(specs.openai.portrait, "monocle");
    // The opt-in face uses the round body it was checked on: no outline, no
    // spin. TRAE keeps its dark grey monitor face either way.
    assert.equal(specs.openai.radius, 0.46);
    assert.deepEqual(specs.openai.shape, { kind: "circle" });
    assert.equal(specs.openai.spin, undefined);
    assert.equal(specs.openai.crossesEyes, true);
    assert.equal(specs.trae.portrait, "trae");
  } finally {
    portraitStyles.monocle = false;
  }
});

test("turning the style off again restores the default", () => {
  portraitStyles.monocle = true;
  botSpecs(false);
  portraitStyles.monocle = false;
  assert.equal(botSpecs(false).openai.portrait, undefined);
});
