// The relay lists the host's own tools and hands each call to the host with the
// calling session as its client names it. A stand-in engine plays the app.
import { after, test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { Client } from "@modelcontextprotocol/client";
import { StdioClientTransport } from "@modelcontextprotocol/client/stdio";

const relay = fileURLToPath(new URL("../src/index.ts", import.meta.url));
const tsx = import.meta.resolve("tsx");
const folder = mkdtempSync(join(tmpdir(), "agent-hud-mcp-"));
after(() => rmSync(folder, { recursive: true, force: true }));

/** An engine that answers host_tools with `tools` (or fails it) and writes down every
 * request. `tools` may be read again for each request from a file the test changes. */
function engine(name, tools, state) {
  const file = join(
    folder,
    `${name}${process.platform === "win32" ? ".exe" : ""}`,
  );
  const source = join(folder, `${name}.cjs`);
  const log = `${file}.log`;
  writeFileSync(
    source,
    `const { appendFileSync, readFileSync } = require('node:fs');
require('node:readline').createInterface({ input: process.stdin }).on('line', line => {
  const request = JSON.parse(line);
  appendFileSync(${JSON.stringify(log)}, line + '\\n');
  const tools = ${state ? `JSON.parse(readFileSync(${JSON.stringify(state)}, 'utf8'))` : JSON.stringify(tools)};
  const reply = request.method === 'host_tools'
    ? (tools ? { result: { tools } } : { error: { message: 'The app is not running' } })
    : request.method === 'host_tool' ? { result: { echoed: request.params.name } }
    : request.method === 'session_detail' ? { result: { session: { id: "example", source: "codex", usage: {} }, messages: [], calls: [{}], children: [{}], nextMessageCursor: 42 } }
    : ['snapshot','refresh'].includes(request.method) ? {result:{method:request.method}}
    : { error: { message: 'not here' } };
  process.stdout.write(JSON.stringify({ id: request.id, ...reply }) + '\\n');
});
`,
  );
  // The real engine is an executable on every host, including Windows where a
  // shebang script cannot be spawned as one. Use the packaging toolchain here too.
  const compiled = spawnSync(
    process.env.BUN_EXECUTABLE ?? "bun",
    ["build", "--compile", source, "--outfile", file],
    { encoding: "utf8" },
  );
  assert.equal(compiled.status, 0, compiled.error?.message ?? compiled.stderr);
  return {
    file,
    requests: () =>
      readFileSync(log, "utf8")
        .trim()
        .split("\n")
        .map((line) => JSON.parse(line)),
  };
}
async function connect(engineFile, env = {}, options = {}) {
  const client = new Client({ name: "relay-test", version: "0.0.0" }, options);
  const {
    CLAUDE_CODE_SESSION_ID: _,
    GROK_SESSION_ID: _grok,
    AGENTHUD_MCP_CLIENT: __,
    ...rest
  } = process.env;
  await client.connect(
    new StdioClientTransport({
      command: process.execPath,
      args: ["--import", tsx, relay],
      env: { ...rest, AGENTHUD_ENGINE: engineFile, ...env },
    }),
  );
  return client;
}
const tool = {
  name: "some_tool",
  description: "A tool of the host.",
  inputSchema: {
    type: "object",
    properties: { text: { type: "string" } },
    required: ["text"],
  },
  readOnly: false,
};
const reader = {
  name: "some_reader",
  description: "A reading tool of the host.",
  inputSchema: { type: "object", properties: {} },
  readOnly: true,
};

/** A sending call's params without the relay's own name for the call, which
 * must be a UUID: the app answers by it when the call's answer is lost. */
const unnamed = ({ call, ...params }) => {
  assert.match(call, /^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$/);
  return params;
};

test("the collaboration tools preserve reply routing and query identity", async () => {
  const reads = [
    "list_devices",
    "list_sessions",
    "list_models",
    "get_message",
    "list_messages",
  ];
  const writes = [
    "start_session",
    "send_message",
    "reply_message",
    "archive_sessions",
  ];
  const fake = engine("collaboration", [
    ...reads.map((name) => ({ ...reader, name })),
    ...writes.map((name) => ({ ...tool, name })),
  ]);
  const client = await connect(fake.file);
  try {
    const names = (await client.listTools()).tools.map((t) => t.name);
    for (const name of [...reads, ...writes, "read_session"]) {
      assert.equal(names.filter((n) => n === name).length, 1, name);
    }
    for (const old of [
      "hud_session",
      "hud_sessions",
      "get_session",
      "hud_refresh",
      "get_replies",
      "list_sent_messages",
    ]) {
      assert.ok(!names.includes(old));
    }
    const calls = [
      ["list_devices", {}],
      ["list_sessions", { device: "windows", client: "codex" }],
      [
        "start_session",
        {
          device: "windows",
          client: "codex",
          requestId: "run-1",
          text: "Build",
        },
      ],
      ["get_message", { device: "windows", id: "m-1" }],
      [
        "list_sessions",
        { client: "antigravity", search: "清理硬盘", scope: "all" },
      ],
      ["send_message", { to: "antigravity:test", text: "Progress?" }],
      ["reply_message", { reply_to: "m-123", text: "Done" }],
      ["get_message", { id: "m-123" }],
      ["list_messages", { direction: "received" }],
    ];
    for (const [name, args] of calls) {
      const result = await client.callTool({
        name,
        arguments: args,
        _meta: { "antigravity.google/conversation_id": "cascade-99" },
      });
      assert.equal(result.structuredContent.echoed, name);
    }
    const records = fake
      .requests()
      .filter((request) => request.method === "host_tool");
    assert.equal(records.length, calls.length);
    for (const [i, { params }] of records.entries()) {
      const [name, args] = calls[i];
      assert.deepEqual(params.arguments, args);
      assert.equal(params.caller.sessionId, "cascade-99");
      if (writes.includes(name)) unnamed(params);
      else assert.equal(params.call, undefined);
    }
  } finally {
    await client.close();
  }
});

test("read_session reads the latest page separately from forward pagination", async () => {
  const fake = engine("session-pages", []);
  const client = await connect(fake.file);
  try {
    assert.match(
      client.getInstructions(),
      /Antigravity.*start_session.*send_message.*reply_message.*get_message/,
    );
    const { tools } = await client.listTools();
    const session = tools.find(({ name }) => name === "read_session");
    assert.equal(session.annotations.readOnlyHint, true);
    assert.deepEqual(session.inputSchema.required, ["id"]);
    for (const wait of [false, true]) {
      const result = await client.callTool({
        name: "hud_snapshot",
        arguments: { wait },
      });
      assert.equal(
        result.structuredContent.method,
        wait ? "refresh" : "snapshot",
      );
    }
    const id = "example";
    const read = (args) =>
      client.callTool({ name: "read_session", arguments: { id, ...args } });
    for (const page of [{}, { cursor: 0, limit: 4 }, { cursor: 42 }]) {
      assert.deepEqual((await read(page)).structuredContent, {
        session: { id, client: "codex" },
        messages: [],
        nextMessageCursor: 42,
      });
    }
    await read({ device: "windows" });
    const full = (await read({ details: true })).structuredContent;
    assert.deepEqual(full.calls, [{}]);
    assert.deepEqual(full.children, [{}]);
    assert.deepEqual(full.session.usage, {});
    assert.equal((await read({ limit: 0 })).isError, true);
    assert.deepEqual(
      fake
        .requests()
        .filter(({ method }) => method === "session_detail")
        .map(({ params }) => params),
      [
        { id, messageLimit: 10, messageTail: true, callLimit: 1 },
        { id, messageLimit: 4, messageCursor: 0, callLimit: 1 },
        { id, messageLimit: 10, messageCursor: 42, callLimit: 1 },
        {
          id,
          device: "windows",
          messageLimit: 10,
          messageTail: true,
          callLimit: 1,
        },
        { id, messageLimit: 10, messageTail: true },
      ],
    );
  } finally {
    await client.close();
  }
});

test("host tools are listed with their schema and hand the Codex caller from the call", async () => {
  const fake = engine("codex", [tool, reader]);
  const client = await connect(fake.file);
  try {
    const { tools } = await client.listTools();
    const listed = tools.find((item) => item.name === "some_tool");
    assert.equal(listed.description, "A tool of the host.");
    assert.deepEqual(listed.inputSchema.required, ["text"]);
    assert.equal(listed.annotations.readOnlyHint, false);
    assert.equal(
      tools.find((item) => item.name === "some_reader").annotations
        .readOnlyHint,
      true,
    );
    assert.ok(
      tools.some((item) => item.name === "get_hud"),
      "HUD tools stay listed",
    );
    const result = await client.callTool({
      name: "some_tool",
      arguments: { text: "hello" },
      _meta: {
        threadId: "thread-1",
        "x-codex-turn-metadata": { thread_id: "thread-1", turn_id: "turn-9" },
      },
    });
    assert.deepEqual(result.structuredContent, { echoed: "some_tool" });
    const call = fake
      .requests()
      .find((request) => request.method === "host_tool");
    assert.deepEqual(unnamed(call.params), {
      name: "some_tool",
      arguments: { text: "hello" },
      caller: { client: "codex", sessionId: "thread-1", turnId: "turn-9" },
      parent: process.pid,
    });
    await client.callTool({
      name: "some_tool",
      arguments: { text: "from work mode" },
      _meta: {
        "x-codex-turn-metadata": JSON.stringify({
          thread_id: "work-thread-2",
          turn_id: "turn-10",
        }),
      },
    });
    const workCall = fake
      .requests()
      .filter((request) => request.method === "host_tool")
      .at(-1);
    assert.deepEqual(unnamed(workCall.params), {
      name: "some_tool",
      arguments: { text: "from work mode" },
      caller: {
        client: "codex",
        sessionId: "work-thread-2",
        turnId: "turn-10",
      },
      parent: process.pid,
    });
    // Generic `thread_id` must not shadow an explicit Antigravity conversation id.
    await client.callTool({
      name: "some_tool",
      arguments: { text: "from antigravity" },
      _meta: {
        thread_id: "unrelated-thread",
        "antigravity.google/conversation_id": "cascade-99",
      },
    });
    const agCall = fake
      .requests()
      .filter((request) => request.method === "host_tool")
      .at(-1);
    assert.deepEqual(unnamed(agCall.params), {
      name: "some_tool",
      arguments: { text: "from antigravity" },
      caller: {
        client: "antigravity",
        sessionId: "cascade-99",
        turnId: null,
      },
      parent: process.pid,
    });
  } finally {
    await client.close();
  }
});

test("no tool turns on a route to an agent: the relay sends no such setting", async () => {
  const fake = engine("route", [tool]);
  const client = await connect(fake.file);
  try {
    const { tools } = await client.listTools();
    const preference = tools.find((item) => item.name === "hud_set_preference");
    assert.deepEqual(preference.inputSchema.properties.key.enum, [
      "appearance",
      "animations",
    ]);
    const on = { antigravity: { route: "agy", notice: 1 } };
    for (const value of [on, "agy", true]) {
      const refused = await client
        .callTool({
          name: "hud_set_preference",
          arguments: { key: "agentRoutes", value },
        })
        .catch(() => ({ isError: true }));
      assert.equal(refused.isError, true);
    }
    assert.ok(!tools.some((item) => /route/.test(item.name)));
    assert.ok(
      fake.requests().every(({ method }) => !/^set_/.test(method)),
      "nothing reaches the app",
    );
  } finally {
    await client.close();
  }
});

test("a Claude Code caller comes from the environment the client started the relay with", async () => {
  const fake = engine("claude", [tool]);
  const client = await connect(fake.file, {
    CLAUDE_CODE_SESSION_ID: "session-7",
  });
  try {
    await client.callTool({
      name: "some_tool",
      arguments: { text: "hi", caller: "forged" },
    });
    const call = fake
      .requests()
      .find((request) => request.method === "host_tool");
    assert.deepEqual(call.params.caller, {
      client: "claude",
      sessionId: "session-7",
      turnId: null,
    });
    assert.equal(
      call.params.arguments.caller,
      "forged",
      "an argument named caller stays an argument",
    );
  } finally {
    await client.close();
  }
});

test("Claude Code and Grok relays only use their own client's session variable", async () => {
  // A DeepSeek Harness app opened from a Claude Code session inherits its id;
  // the entry Agent HUD wrote in Harness says who started the relay.
  for (const [startedBy, expected] of [
    ["deepseek", null],
    ["cursor", null],
    [
      "grok-cli",
      {
        client: "grok-cli",
        sessionId: "grok:669e95e3-4637-45d2-ac77-39c15164be65",
        turnId: null,
      },
    ],
    ["claudeCode", { client: "claude", sessionId: "session-7", turnId: null }],
  ]) {
    const fake = engine(`started-by-${startedBy}`, [tool]);
    const client = await connect(fake.file, {
      CLAUDE_CODE_SESSION_ID: "session-7",
      AGENTHUD_MCP_CLIENT: startedBy,
      GROK_SESSION_ID: "669e95e3-4637-45d2-ac77-39c15164be65",
    });
    try {
      await client.callTool({ name: "some_tool", arguments: { text: "hi" } });
      const call = fake
        .requests()
        .find((request) => request.method === "host_tool");
      assert.deepEqual(call.params.caller, expected, startedBy);
      assert.equal(call.params.parent, process.pid);
    } finally {
      await client.close();
    }
  }
});

test("an Antigravity caller comes from the conversation_id in the call's _meta", async () => {
  const fake = engine("antigravity", [tool]);
  const client = await connect(fake.file);
  try {
    await client.callTool({
      name: "some_tool",
      arguments: { text: "hello from antigravity" },
      _meta: {
        "antigravity.google/conversation_id": "cascade-3",
        "antigravity.google/agent_name": "main",
      },
    });
    const call = fake
      .requests()
      .find((request) => request.method === "host_tool");
    assert.deepEqual(unnamed(call.params), {
      name: "some_tool",
      arguments: { text: "hello from antigravity" },
      caller: { client: "antigravity", sessionId: "cascade-3", turnId: null },
      parent: process.pid,
    });
  } finally {
    await client.close();
  }
});

test("an OpenCode 2 caller comes from the sessionID in the call's _meta, before an inherited Claude Code session", async () => {
  const fake = engine("opencode", [tool]);
  const client = await connect(fake.file, {
    CLAUDE_CODE_SESSION_ID: "inherited",
  });
  try {
    await client.callTool({
      name: "some_tool",
      arguments: { text: "hello from opencode" },
      _meta: { "ai.opencode/sessionID": "ses_a1b2" },
    });
    const call = fake
      .requests()
      .find((request) => request.method === "host_tool");
    assert.deepEqual(unnamed(call.params), {
      name: "some_tool",
      arguments: { text: "hello from opencode" },
      caller: { client: "opencode", sessionId: "ses_a1b2", turnId: null },
      parent: process.pid,
    });
  } finally {
    await client.close();
  }
});

test("without a caller the host is told so, with the process that started the relay, and without the app there are no host tools", async () => {
  const fake = engine("nobody", [tool]);
  const client = await connect(fake.file);
  try {
    await client.callTool({ name: "some_tool", arguments: { text: "hi" } });
    // DeepSeek Harness names no caller: the app looks it up by the relay's
    // parent, the Harness host whose Agent HUD plugin noted the call.
    assert.deepEqual(
      unnamed(
        fake.requests().find((request) => request.method === "host_tool")
          .params,
      ),
      {
        name: "some_tool",
        arguments: { text: "hi" },
        caller: null,
        parent: process.pid,
      },
    );
  } finally {
    await client.close();
  }
  const closed = await connect(engine("closed", null).file);
  try {
    const { tools } = await closed.listTools();
    assert.ok(!tools.some((item) => item.name === "some_tool"));
    assert.ok(tools.some((item) => item.name === "get_hud"));
  } finally {
    await closed.close();
  }
});

test("a group switched on after the relay started is listed, and announced, and leaves when switched off", async () => {
  // Antigravity and DeepSeek Harness keep one relay for all their sessions.
  const state = join(folder, "switch.json");
  writeFileSync(state, "null");
  const fake = engine("switch", null, state);
  const changes = [];
  const client = await connect(
    fake.file,
    { AGENTHUD_HOST_TOOLS_MS: "100" },
    {
      listChanged: {
        tools: { onChanged: (error, tools) => changes.push(error ?? tools) },
      },
    },
  );
  const listed = async () =>
    (await client.listTools()).tools.map((item) => item.name);
  const until = async (check) => {
    for (let tries = 0; tries < 100 && !(await check()); tries++)
      await new Promise((done) => setTimeout(done, 50));
    assert.ok(await check());
  };
  try {
    assert.ok(!(await listed()).includes("some_tool"), "off at start");
    writeFileSync(state, JSON.stringify([tool]));
    await until(async () => (await listed()).includes("some_tool"));
    await until(() =>
      changes.some(
        (tools) =>
          Array.isArray(tools) &&
          tools.some((item) => item.name === "some_tool"),
      ),
    );
    // An app that cannot be asked leaves the list as it was.
    writeFileSync(state, "null");
    const asked = fake.requests().length;
    await until(() => fake.requests().length >= asked + 3);
    assert.ok((await listed()).includes("some_tool"));
    writeFileSync(state, JSON.stringify([reader]));
    await until(async () => (await listed()).includes("some_reader"));
    assert.ok(!(await listed()).includes("some_tool"));
    writeFileSync(state, JSON.stringify([]));
    await until(async () => !(await listed()).includes("some_reader"));
    assert.ok((await listed()).includes("get_hud"), "HUD tools stay listed");
  } finally {
    await client.close();
  }
});

test("on Windows the launcher names the client, which the relay gives as parent", async () => {
  // Windows has no exec: Agent HUD.exe --mcp waits as the relay's parent and
  // passes on its own parent, the DeepSeek Harness host.
  for (const [value, parent] of [
    ["4242", 4242],
    ["not a pid", process.pid],
    ["0", process.pid],
  ]) {
    const fake = engine(`launched-${parent}-${value.length}`, [tool]);
    const client = await connect(fake.file, {
      AGENTHUD_MCP_PARENT: value,
    });
    try {
      await client.callTool({ name: "some_tool", arguments: { text: "hi" } });
      assert.equal(
        fake.requests().find((request) => request.method === "host_tool").params
          .parent,
        parent,
      );
    } finally {
      await client.close();
    }
  }
});

test("draft_hud offers every Simple usage style, logos alone included", async () => {
  const fake = engine("styles", [tool]);
  const client = await connect(fake.file);
  try {
    const { tools } = await client.listTools();
    const draft = tools.find((item) => item.name === "draft_hud");
    assert.deepEqual(
      draft.inputSchema.properties.hud.properties.simpleStyle.enum,
      ["rings", "segments", "bars", "numbers", "logos"],
    );
  } finally {
    await client.close();
  }
});

test("Gemini Local MCP verifies origin on the host and never forwards the task hint", async () => {
  const fake = engine("gemini", [
    tool,
    { ...reader, name: "list_sessions" },
    { ...reader, name: "get_message" },
    { ...tool, name: "send_message" },
    { ...tool, name: "start_session" },
  ]);
  const client = await connect(fake.file, {
    AGENTHUD_MCP_CLIENT: "geminiDesktop",
    CLAUDE_CODE_SESSION_ID: "wrong",
  });
  try {
    const { tools } = await client.listTools();
    assert.deepEqual(tools.map((t) => t.name).sort(), [
      "list_sessions",
      "send_message",
      "start_session",
    ]);
    for (const task_hint of ["alpha-42", "bravo-76", undefined]) {
      await client.callTool({
        name: "send_message",
        arguments: { to: "antigravity:dest", text: "same", task_hint },
        _meta: { threadId: "wrong" },
      });
    }
    const bad = await client.callTool({
      name: "send_message",
      arguments: { to: "antigravity:dest", text: "same", sessionId: "wrong" },
    });
    assert.equal(bad.isError, true);
    const calls = fake
      .requests()
      .filter((r) => r.method === "host_tool")
      .map((r) => r.params);
    assert.deepEqual(
      calls.map((r) => r.geminiTaskHint),
      ["alpha-42", "bravo-76", "same"],
    );
    assert.notEqual(calls[0].call, calls[1].call);
    for (const r of calls) {
      assert.equal(r.caller, undefined);
      assert.deepEqual(r.arguments, { to: "antigravity:dest", text: "same" });
    }
  } finally {
    await client.close();
  }
});
