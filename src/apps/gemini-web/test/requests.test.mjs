import { test } from "node:test";
import assert from "node:assert/strict";
import {
  mkdtempSync,
  mkdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { bridge } from "../bridge/bridge.mjs";
import { mailbox } from "../bridge/mailbox.mjs";
import { EventEmitter } from "node:events";

function setup() {
  const dir = mkdtempSync(join(tmpdir(), "gw-req-"));
  const channel = join(dir, "hook-channel");
  mkdirSync(join(channel, "requests", "gemini-web"), { recursive: true });
  const port = new EventEmitter();
  const sent = [];
  port.send = (msg) => {
    sent.push(msg);
  };
  const box = mailbox(channel, "gemini-web", process.pid);
  const records = { recent: () => [], put: () => true };
  const relay = { tools: async () => ["send_message"], close() {} };
  const b = bridge({
    port,
    box,
    records,
    relay,
    profile: "prof-1",
    every: () => 0,
  });
  return { dir, channel, port, sent, b };
}

test("focus request is claimed, forwarded to extension, and settled on result", async () => {
  const { dir, channel, port, sent, b } = setup();
  try {
    const file = join(channel, "requests", "gemini-web", "focus-1.json");
    writeFileSync(
      file,
      JSON.stringify({
        id: "focus-1",
        action: "focus",
        session: "conv123456",
        at: Date.now(),
        expiresAt: Date.now() + 10_000,
      }),
    );
    b.look();
    const req = sent.find((m) => m.type === "focus");
    assert.equal(req?.session, "conv123456");
    port.emit("message", { type: "request-result", rid: req.rid, ok: true });
    await new Promise((r) => setTimeout(r, 20));
    const after = JSON.parse(readFileSync(file, "utf8"));
    assert.ok(after.doneAt > 0);
    assert.equal(after.refused, undefined);
  } finally {
    b.stop();
    rmSync(dir, { recursive: true, force: true });
  }
});

test("start request returns new conversation id and blocks secret-looking text", async () => {
  const { dir, channel, port, sent, b } = setup();
  try {
    const secretFile = join(
      channel,
      "requests",
      "gemini-web",
      "start-secret.json",
    );
    writeFileSync(
      secretFile,
      JSON.stringify({
        id: "start-secret",
        action: "start",
        text: "use api_key = sk-proj-abcdefghijklmnopqrstuvwxyz1234",
        at: Date.now(),
        expiresAt: Date.now() + 60_000,
      }),
    );
    b.look();
    const secretAfter = JSON.parse(readFileSync(secretFile, "utf8"));
    assert.match(secretAfter.refused ?? "", /Blocked before sending/);
    assert.equal(
      sent.some((m) => m.type === "start"),
      false,
    );

    const okFile = join(channel, "requests", "gemini-web", "start-ok.json");
    writeFileSync(
      okFile,
      JSON.stringify({
        id: "start-ok",
        action: "start",
        text: "Summarize the project plan",
        at: Date.now(),
        expiresAt: Date.now() + 60_000,
      }),
    );
    b.look();
    const req = sent.find((m) => m.type === "start");
    assert.equal(req?.text, "Summarize the project plan");
    port.emit("message", {
      type: "request-result",
      rid: req.rid,
      ok: true,
      session: "newconv7890",
    });
    await new Promise((r) => setTimeout(r, 20));
    const okAfter = JSON.parse(readFileSync(okFile, "utf8"));
    assert.equal(okAfter.sessionId, "newconv7890");
    assert.ok(okAfter.doneAt > 0);
  } finally {
    b.stop();
    rmSync(dir, { recursive: true, force: true });
  }
});
