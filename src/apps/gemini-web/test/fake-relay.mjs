// A stand-in for Agent HUD's relay in the tests: it answers initialize, lists two tools, refuses the tool "fail", and
// echoes every other call with the environment the bridge started it with.
import { createInterface } from "node:readline";

const send = (message) => process.stdout.write(JSON.stringify(message) + "\n");

createInterface({ input: process.stdin }).on("line", (line) => {
  const message = JSON.parse(line);
  const answer = (result) => send({ jsonrpc: "2.0", id: message.id, result });
  if (message.method === "initialize") {
    answer({
      protocolVersion: message.params.protocolVersion,
      capabilities: { tools: {} },
      serverInfo: { name: "fake-relay", version: "0" },
    });
  } else if (message.method === "tools/list") {
    answer({ tools: [{ name: "list_sessions" }, { name: "send_message" }] });
  } else if (
    message.method === "tools/call" &&
    message.params.name === "fail"
  ) {
    answer({ isError: true, content: [{ type: "text", text: "refused" }] });
  } else if (message.method === "tools/call") {
    const echo = {
      name: message.params.name,
      arguments: message.params.arguments,
      parent: process.env.AGENTHUD_MCP_PARENT,
      claude: process.env.CLAUDE_CODE_SESSION_ID ?? null,
    };
    answer({ content: [{ type: "text", text: JSON.stringify(echo) }] });
  }
});
