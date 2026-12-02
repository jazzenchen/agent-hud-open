import { test } from "node:test";
import assert from "node:assert/strict";
import { HELD_CODES, heldReason } from "../src/held/held-reason.ts";

const t = (key: string, values?: Record<string, unknown>) =>
  key.replace(/\{\{(\w+)\}\}/g, (_, name) => String(values?.[name] ?? ""));

test("every code the host sends has words of its own for people", () => {
  const fallback = heldReason("someLaterCode", "Codex", t);
  const seen = new Set<string>();
  for (const code of HELD_CODES) {
    const words = heldReason(code, "Codex", t);
    if (code !== "notSent")
      assert.notEqual(words, fallback, `${code} has no words`);
    assert.ok(!seen.has(words), `${code} says what another code says`);
    seen.add(words);
    assert.doesNotMatch(words, /\{\{/, `${code} leaves a placeholder`);
  }
});
