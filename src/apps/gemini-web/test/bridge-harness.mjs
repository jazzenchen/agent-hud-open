// A bridge over a real mailbox and real turn records in a folder of its own, with a stand-in browser port and relay.
import { EventEmitter } from "node:events";
import fs, {
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  writeFileSync,
} from "node:fs";
import { syncBuiltinESMExports } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { bridge } from "../bridge/bridge.mjs";
import { mailbox } from "../bridge/mailbox.mjs";
import { turnRecords } from "../bridge/records.mjs";

export function harness({
  limit = Infinity,
  owner,
  served,
  profile = "p1",
  taken,
  box: wrap = (box) => box,
  call,
  tools = async () => ["send_message"],
  records: put = (records) => records,
  log,
  dir = mkdtempSync(join(tmpdir(), "gemini-web-bridge-")),
} = {}) {
  const channel = join(dir, "channel");
  const turns = join(dir, "turns");
  const clock = { now: Date.now() };
  const sent = [];
  const events = new EventEmitter();
  const port = {
    on: (name, listener) => events.on(name, listener),
    // As the native port does, a message over the browser's limit throws.
    send(message) {
      if (JSON.stringify(message).length > limit)
        throw new Error("The message is too large for the browser");
      sent.push(message);
    },
  };
  const notes = () => {
    try {
      return readdirSync(join(channel, "calls", String(process.pid))).length;
    } catch {
      return 0;
    }
  };
  const calls = [];
  let closed = 0;
  const relay = {
    async call(name, args) {
      calls.push({ name, args, notes: notes() });
      if (call) return call(name, args);
      return {
        error: false,
        value: { delivered: true },
        text: '{"delivered":true}',
      };
    },
    tools,
    close() {
      closed++;
    },
  };
  const running = bridge({
    port,
    box: wrap(mailbox(channel, "gemini-web")),
    records: put(turnRecords(turns)),
    relay,
    owner,
    served,
    profile,
    taken,
    home: "/Users/someone",
    log,
    now: () => clock.now,
    every: () => 0,
  });
  const emit = async (message) => {
    events.emit("message", message);
    for (let i = 0; i < 5; i++) await new Promise(setImmediate);
  };
  const leave = (session, id, text) => {
    const box = join(channel, "prompts", "gemini-web--" + session);
    mkdirSync(box, { recursive: true });
    writeFileSync(
      join(box, id + ".json"),
      JSON.stringify({ text, at: Date.now() }),
    );
  };
  const records = () =>
    readdirSync(turns).map((name) =>
      JSON.parse(readFileSync(join(turns, name), "utf8")),
    );
  return {
    dir,
    channel,
    clock,
    sent,
    emit,
    leave,
    records,
    running,
    calls,
    notes,
    closed: () => closed,
  };
}

export const open = (ready = true, id = "c1") => ({
  type: "state",
  sessions: [{ id, title: "评审", model: "Gemini", ready }],
});

/** Makes `fs[call]` fail with EIO for `file`, as a disk may for a moment, until the returned function or the end of
 * test `t` puts it right. */
export function unreadable(t, call, file) {
  const real = fs[call];
  const stub = t.mock.method(fs, call, (path, ...rest) => {
    if (path !== file) return real(path, ...rest);
    const error = new Error("EIO: i/o error, " + call);
    throw Object.assign(error, { code: "EIO" });
  });
  syncBuiltinESMExports();
  const heal = () => {
    stub.mock.restore();
    syncBuiltinESMExports();
  };
  t.after(heal);
  return heal;
}
