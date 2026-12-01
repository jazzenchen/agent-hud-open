import { test } from "node:test";
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { owner } from "../bridge/owner.mjs";

const lock = () =>
  join(mkdtempSync(join(tmpdir(), "gemini-web-owner-")), "bridge.lock");
const module = fileURLToPath(new URL("../bridge/owner.mjs", import.meta.url));

/** A bridge in a process of its own that takes the lock, says so, and holds it until it is killed. */
function holder(file) {
  const script = `import { owner } from ${JSON.stringify(module)};
    console.log(owner(${JSON.stringify(file)}).holds() ? "holds" : "stands by");
    setInterval(() => {}, 1000);`;
  const child = spawn(process.execPath, ["--input-type=module", "-e", script]);
  const said = new Promise((resolve) =>
    child.stdout.once("data", (data) => resolve(String(data).trim())),
  );
  return { child, said };
}

test(
  "one bridge holds the lock while its process runs; the kernel lets go when it ends",
  { skip: process.platform !== "darwin" },
  async () => {
    const file = lock();
    const first = holder(file);
    assert.equal(await first.said, "holds");
    const second = owner(file);
    assert.equal(second.holds(), false, "a running bridge holds it");
    const gone = new Promise((resolve) => first.child.once("exit", resolve));
    first.child.kill("SIGKILL");
    await gone;
    assert.equal(
      second.holds(),
      true,
      "taken once the first ended, however it ended",
    );
    assert.equal(second.holds(), true, "and kept");
    second.release();
    const third = owner(file);
    assert.equal(third.holds(), true, "released for the next");
    third.release();
  },
);

test("where there is no lock to rely on, a bridge stands by", () => {
  assert.equal(owner(lock(), "linux").holds(), false);
});
