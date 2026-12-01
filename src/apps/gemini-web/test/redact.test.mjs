import { test } from "node:test";
import assert from "node:assert/strict";
import { scan } from "../bridge/redact.mjs";

test("credentials and private folders are found, with their words masked", () => {
  // Made-up credentials, assembled here so no credential-shaped words sit in the source.
  const text = [
    "token = 'abcd1234efgh5678ijkl'",
    "see .private/notes.md",
    "key " + ["sk", "ant", "api03", "abcdefghijklmnopqrstu"].join("-"),
    "-----BEGIN OPENSSH " + "PRIVATE KEY-----",
    "AKIA" + "ABCDEFGHIJKLMNOP",
  ].join("\n");
  const found = scan(text);
  const rules = found.map((finding) => finding.rule);
  for (const rule of [
    "secret-assignment",
    "private-folder",
    "anthropic-key",
    "private-key",
    "aws-access-key",
  ]) {
    assert.ok(rules.includes(rule), rule);
  }
  for (const finding of found)
    assert.ok(!finding.excerpt.includes("efgh5678"), finding.excerpt);
});

test("ordinary words pass", () => {
  assert.deepEqual(
    scan(
      "请审一下 src/app.ts 的改动；token 用量见 README，private 方法不用改。",
    ),
    [],
  );
  assert.deepEqual(scan(""), []);
  assert.deepEqual(scan(undefined), []);
});
