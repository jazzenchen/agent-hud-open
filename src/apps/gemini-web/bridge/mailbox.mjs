// Agent HUD's mailbox (src/crates/agents/src/hooks/mailbox.js) as the Gemini Web bridge keeps it: the same files in the
// same hook channel, claimed the same way (`ClaudeChannel::take_next`), so Agent HUD reads this process as the observer
// of its Gemini conversations. Other agents' messages wait in `prompts/<source>--<id>/`; the bridge says which sessions
// it holds (`observers/`) and notes each call a conversation makes to Agent HUD's tools (`calls/<pid>/`), which is how
// Agent HUD knows the sender. Nothing here throws.
import * as fs from "node:fs";
import { join } from "node:path";
import { createHash } from "node:crypto";

const sha256 = (text) => createHash("sha256").update(text).digest("hex");

export const valid = (id) =>
  typeof id === "string" &&
  id.length > 0 &&
  id.length <= 116 &&
  /^[A-Za-z0-9_-]+$/.test(id);

export function mailbox(channel, source, pid = process.pid) {
  const instance =
    pid + "-" + sha256(String(Math.random()) + Date.now()).slice(0, 12);
  const presence = () =>
    join(channel, "observers", source + "@" + instance + ".json");
  const calls = () => join(channel, "calls", String(pid));
  function write(file, value) {
    const temporary = file + "." + pid + ".tmp";
    fs.writeFileSync(temporary, JSON.stringify(value), { mode: 0o600 });
    fs.renameSync(temporary, file);
  }
  function folder(path) {
    fs.mkdirSync(path, { recursive: true, mode: 0o700 });
    return path;
  }

  return {
    /** The sessions this process can take messages for now, newest first. */
    present(ids) {
      if (!channel) return;
      try {
        const observers = folder(join(channel, "observers"));
        write(presence(), {
          pid,
          at: Date.now(),
          client: source,
          sessions: ids.filter(valid).slice(0, 200),
        });
        // Words left by processes that ended without saying so (killed, crashed) go.
        for (const name of fs.readdirSync(observers)) {
          const owner = Number(/@(\d+)-[0-9a-f]+\.json$/.exec(name)?.[1]);
          if (!(owner > 1) || owner === pid) continue;
          try {
            process.kill(owner, 0);
          } catch (error) {
            if (error?.code === "ESRCH") {
              try {
                fs.unlinkSync(join(observers, name));
              } catch {
                /* Gone. */
              }
            }
          }
        }
      } catch {
        /* Agent HUD then says the conversation takes a message once it is open again. */
      }
    },
    absent() {
      if (!channel) return;
      try {
        fs.unlinkSync(presence());
      } catch {
        /* Already gone. */
      }
    },
    /** The sessions of this client that have messages waiting, by id. */
    boxes() {
      if (!channel) return [];
      try {
        return fs
          .readdirSync(join(channel, "prompts"))
          .filter((name) => name.startsWith(source + "--"))
          .map((name) => name.slice(source.length + 2))
          .filter(valid);
      } catch {
        return [];
      }
    },
    /** The oldest message waiting for session `id`, now claimed by this process: `{ id, text }`, else undefined.
     * `owe(message)` runs once the message is claimed and before it is marked taken, so whoever keeps what is owed
     * hears of it first; one that throws leaves the message unmarked under its claim, for Agent HUD to expire. */
    take(id, owe = () => {}) {
      if (!channel || !valid(id)) return undefined;
      const box = join(channel, "prompts", source + "--" + id);
      let names;
      try {
        names = fs
          .readdirSync(box)
          .filter((name) => /^[A-Za-z0-9_-]+\.json$/.test(name));
      } catch {
        return undefined;
      }
      const waiting = [];
      const done = [
        "takenAt",
        "startedAt",
        "cancelledAt",
        "expiredAt",
        "refused",
      ];
      for (const name of names) {
        try {
          const value = JSON.parse(fs.readFileSync(join(box, name), "utf8"));
          if (typeof value.text !== "string") continue;
          if (done.some((key) => value[key] !== undefined)) continue;
          waiting.push({ path: join(box, name), id: name.slice(0, -5), value });
        } catch {
          /* A message still being written is read on a later look. */
        }
      }
      waiting.sort(
        (a, b) =>
          (Number(a.value.at) || 0) - (Number(b.value.at) || 0) ||
          (a.id < b.id ? -1 : a.id > b.id ? 1 : 0),
      );
      // Unlike the observers' mailbox.js, a message is claimed before anything is written to it, and read again under
      // the claim: a cancel or an expiry is never written from a stale read over another process's claim. A claim
      // whose writer ended before it marked the message leaves it waiting, which Agent HUD reads as expired once its
      // `expiresAt` passes (an hour), as it does for its own channel.
      for (const { path, id: message } of waiting) {
        const base = path.slice(0, -".json".length);
        try {
          fs.closeSync(fs.openSync(base + ".claim", "wx", 0o600));
        } catch {
          continue; // Another process took it a moment ago.
        }
        try {
          const value = JSON.parse(fs.readFileSync(path, "utf8"));
          if (done.some((key) => value[key] !== undefined)) continue;
          const at = Date.now();
          if (fs.existsSync(base + ".cancel")) {
            write(path, { ...value, cancelledAt: at });
            try {
              fs.unlinkSync(base + ".cancel");
            } catch {
              /* Already gone. */
            }
            continue;
          }
          if (typeof value.expiresAt === "number" && value.expiresAt <= at) {
            write(path, { ...value, expiredAt: at });
            continue;
          }
          owe(message);
          write(path, { ...value, takenAt: at, startedAt: at });
          return { id: message, text: value.text };
        } catch {
          /* Left waiting under its claim: Agent HUD expires it. */
        }
      }
      return undefined;
    },
    /** Settles message `message` of session `id` that an ended bridge owed: "taken" when the mailbox marked it taken
     * (its turn is to be ended), "refused" when it never was (refused here, with `reason`), "closed" for any other
     * end, "gone" when it is not there, and "retry" when the disk could not say now. Only the active bridge calls it,
     * so the claim that held it is no one's. */
    seal(id, message, reason) {
      if (!channel || !valid(id) || !valid(message)) return "gone";
      const path = join(
        channel,
        "prompts",
        source + "--" + id,
        message + ".json",
      );
      let value;
      try {
        value = JSON.parse(fs.readFileSync(path, "utf8"));
      } catch (error) {
        // Only a message that is not there is gone: one that could not be read now is asked about again.
        return error?.code === "ENOENT" ? "gone" : "retry";
      }
      if (value.takenAt !== undefined) return "taken";
      const ended = ["cancelledAt", "expiredAt", "refused", "startedAt"];
      if (ended.some((key) => value[key] !== undefined)) return "closed";
      try {
        write(path, { ...value, refused: reason });
        return "refused";
      } catch {
        return "retry";
      }
    },
    /** Session `id` is calling Agent HUD's tool `tool` with `args`: noted until `called(call)`. False when the note
     * could not be written: the call must not go, or Agent HUD could name another session calling the same tool. */
    calling(id, tool, args, call) {
      if (!channel || !valid(id) || !tool) return false;
      try {
        const name = sha256(String(call ?? Math.random()));
        write(join(folder(calls()), name + ".json"), {
          tool,
          arguments: args ?? null,
          sessionId: source + ":" + id,
          at: Date.now(),
        });
        return true;
      } catch {
        return false;
      }
    },
    /** Removes the call's note; false while it stands (it could not be removed), true once it is gone. */
    called(call) {
      if (!channel) return true;
      try {
        fs.unlinkSync(join(calls(), sha256(String(call)) + ".json"));
        return true;
      } catch (error) {
        return error?.code === "ENOENT";
      }
    },
    /** Claims the oldest waiting browser action (`focus` / `start`) left by Agent HUD under `requests/<source>/`. */
    takeRequest() {
      if (!channel) return undefined;
      const box = join(channel, "requests", source);
      let names;
      try {
        names = fs
          .readdirSync(box)
          .filter((name) => /^[A-Za-z0-9_-]+\.json$/.test(name));
      } catch {
        return undefined;
      }
      const done = ["takenAt", "doneAt", "refused", "expiredAt"];
      const waiting = [];
      for (const name of names) {
        try {
          const value = JSON.parse(fs.readFileSync(join(box, name), "utf8"));
          if (done.some((key) => value[key] !== undefined)) continue;
          waiting.push({ path: join(box, name), id: name.slice(0, -5), value });
        } catch {
          /* Still being written. */
        }
      }
      waiting.sort(
        (a, b) =>
          (Number(a.value.at) || 0) - (Number(b.value.at) || 0) ||
          (a.id < b.id ? -1 : a.id > b.id ? 1 : 0),
      );
      for (const { path, id } of waiting) {
        const base = path.slice(0, -".json".length);
        try {
          fs.closeSync(fs.openSync(base + ".claim", "wx", 0o600));
        } catch {
          continue;
        }
        try {
          const value = JSON.parse(fs.readFileSync(path, "utf8"));
          if (done.some((key) => value[key] !== undefined)) continue;
          const at = Date.now();
          if (typeof value.expiresAt === "number" && value.expiresAt <= at) {
            write(path, { ...value, expiredAt: at });
            continue;
          }
          write(path, { ...value, takenAt: at });
          return { ...value, id };
        } catch {
          /* Left under its claim to expire. */
        }
      }
      return undefined;
    },
    /** Writes the outcome (`doneAt`, `sessionId`, `refused`) back to a claimed browser action. */
    finishRequest(id, patch) {
      if (!channel || !valid(id)) return;
      const path = join(channel, "requests", source, id + ".json");
      try {
        const value = JSON.parse(fs.readFileSync(path, "utf8"));
        write(path, { ...value, ...patch });
      } catch {
        /* Gone. */
      }
    },
  };
}
