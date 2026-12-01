import { test } from "node:test";
import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import { Relay, relayEnvironment, unwrap } from "../bridge/relay.mjs";

const fake = fileURLToPath(new URL("./fake-relay.mjs", import.meta.url));

test("the relay starts with the bridge as its caller's process and no Claude Code session", async () => {
  const env = {
    ...process.env,
    CLAUDE_CODE_SESSION_ID: "inherited",
    AGENTHUD_MCP_CLIENT: "claudeCode",
  };
  const relay = new Relay(process.execPath, {
    args: [fake],
    env,
    parent: 4242,
  });
  try {
    assert.deepEqual(await relay.tools(), ["list_sessions", "send_message"]);
    const answer = await relay.call("send_message", { text: "hi" });
    assert.equal(answer.error, false);
    assert.deepEqual(answer.value, {
      name: "send_message",
      arguments: { text: "hi" },
      parent: "4242",
      claude: null,
    });
    const refused = await relay.call("fail", {});
    assert.equal(refused.error, true);
    assert.equal(refused.text, "refused");
  } finally {
    relay.close();
  }
});

test("a relay that cannot start says so, and the next call tries again", async () => {
  const relay = new Relay("/nonexistent/Agent HUD");
  await assert.rejects(relay.tools(), /could not start|exited/);
  await assert.rejects(
    relay.call("list_sessions", {}),
    /could not start|exited/,
  );
});

test("its environment and answers read as the relay gives them", () => {
  const env = relayEnvironment(
    { PATH: "/bin", CLAUDE_CODE_SESSION_ID: "x" },
    7,
  );
  assert.deepEqual(env, { PATH: "/bin", AGENTHUD_MCP_PARENT: "7" });
  assert.deepEqual(
    unwrap({ content: [{ type: "text", text: '{"delivered":true}' }] }).value,
    { delivered: true },
  );
  assert.equal(
    unwrap({ content: [{ type: "text", text: "plain" }] }).value,
    "plain",
  );
  assert.deepEqual(unwrap({ structuredContent: { a: 1 } }).value, { a: 1 });
});
