import assert from "node:assert/strict";
import { EventEmitter } from "node:events";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Readable } from "node:stream";
import { test } from "node:test";
import { devBridge } from "../src/dev-bridge.ts";

// The stand-in runs as a shebang script, as in the engine-client tests.
test(
  "snapshots carry the generation of the child that answered",
  {
    skip: process.platform === "win32",
  },
  async (t) => {
    const folder = mkdtempSync(join(tmpdir(), "hud-bridge-"));
    const binary = join(folder, "engine");
    const httpServer = new EventEmitter();
    const previous = process.env.AGENTHUD_ENGINE;
    t.after(() => {
      httpServer.emit("close");
      if (previous === undefined) delete process.env.AGENTHUD_ENGINE;
      else process.env.AGENTHUD_ENGINE = previous;
      rmSync(folder, { recursive: true, force: true });
    });
    writeFileSync(
      binary,
      `#!${process.execPath}
require("node:readline").createInterface({input: process.stdin}).on("line", (line) => {
  const { id, method } = JSON.parse(line);
  if (method === "refresh") process.exit(1);
  const result = method === "snapshot" ? { schemaVersion: 1, sessionsRevision: 1 } : { items: [] };
  console.log(JSON.stringify({ id, result }));
});
`,
      { mode: 0o755 },
    );
    process.env.AGENTHUD_ENGINE = binary;
    let handle;
    devBridge().configureServer({
      httpServer,
      middlewares: {
        use(_route, callback) {
          handle = callback;
        },
      },
    });
    async function ask(method) {
      const request = Object.assign(
        Readable.from([JSON.stringify({ method })]),
        {
          method: "POST",
          headers: {},
        },
      );
      let answer;
      await handle(request, {
        setHeader() {},
        end(body) {
          answer = JSON.parse(body);
        },
      });
      return answer;
    }
    const first = (await ask("snapshot")).result;
    assert.deepEqual((await ask("sessions")).result, { items: [] });
    assert.deepEqual((await ask("snapshot")).result, first);
    assert.match((await ask("refresh")).error.message, /Engine stopped/);
    const next = (await ask("snapshot")).result;
    assert.equal(next.sessionsRevision, first.sessionsRevision);
    assert.equal(next.engineGeneration, first.engineGeneration + 1);
  },
);
