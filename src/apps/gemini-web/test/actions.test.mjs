import { test } from "node:test";
import assert from "node:assert/strict";
import { action, fromCode } from "../bridge/actions.mjs";

test("a send reads into send_message with only the arguments it takes", () => {
  const parsed = action({
    agent_hud: "send_message",
    to: "codex:019a",
    text: "review",
    note: "x",
    delivery: "queue",
  });
  assert.deepEqual(parsed, {
    tool: "send_message",
    args: { to: "codex:019a", text: "review", delivery: "queue" },
    writes: true,
    ignored: ["note"],
  });
  assert.deepEqual(
    action({
      agent_hud: "send_message",
      reply_to: "m-0123456789ab",
      text: "ok",
    }).args,
    {
      reply_to: "m-0123456789ab",
      text: "ok",
    },
  );
});

test("a start needs a client Agent HUD starts, and its words", () => {
  assert.throws(
    () =>
      action({ agent_hud: "start_session", client: "gemini-web", text: "x" }),
    /client/,
  );
  assert.throws(
    () => action({ agent_hud: "start_session", client: "codex" }),
    /needs text/,
  );
  const parsed = action({
    agent_hud: "start_session",
    client: "codex",
    folder: "",
    text: "go",
    model: null,
  });
  assert.deepEqual(parsed.args, { client: "codex", folder: "", text: "go" });
});

test("reads are not writes; unknown actions and inherited names are refused", () => {
  assert.equal(action({ agent_hud: "list_sessions" }).writes, false);
  assert.deepEqual(action({ agent_hud: "list_models", client: "codex" }).args, {
    client: "codex",
  });
  assert.throws(() => action({ agent_hud: "toString" }), /Unknown action/);
  assert.throws(
    () => action({ agent_hud: "send_message", text: "x", constructor: 1 }),
    /to or reply_to/,
  );
  assert.throws(
    () => action({ agent_hud: "send_message", text: "x" }),
    /to or reply_to/,
  );
  assert.throws(
    () => action({ agent_hud: "send_message", to: "a b", text: "x" }),
    /to is not valid/,
  );
  assert.throws(() => action([]), /not an object/);
});

test("only a code block that holds an action is one", () => {
  assert.equal(fromCode("const x = 1;"), undefined);
  assert.equal(fromCode('{"name": "x"}'), undefined);
  assert.match(
    fromCode('{"agent_hud": "send_message", "text": "x"').error,
    /not valid JSON/,
  );
  assert.match(fromCode('{"agent_hud": "erase_disk"}').error, /Unknown action/);
  assert.equal(
    fromCode('  {"agent_hud":"list_sessions"}\n').tool,
    "list_sessions",
  );
});
