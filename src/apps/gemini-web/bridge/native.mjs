// Chrome's native messaging: each message is a 32-bit length in the machine's
// byte order, then that much UTF-8 JSON, in both directions.
import { EventEmitter } from "node:events";
import { endianness } from "node:os";

/** Chrome refuses a message from its host over 1 MiB. */
export const MAX_OUT = 1024 * 1024;
/** And sends at most 64 MiB to it. */
const MAX_IN = 64 * 1024 * 1024;
const LITTLE = endianness() === "LE";

/** One message as it goes over the pipe. */
export function frame(message) {
  const body = Buffer.from(JSON.stringify(message), "utf8");
  if (body.length > MAX_OUT)
    throw new Error("The message is too large for the browser");
  const head = Buffer.alloc(4);
  if (LITTLE) head.writeUInt32LE(body.length, 0);
  else head.writeUInt32BE(body.length, 0);
  return Buffer.concat([head, body]);
}

/** A send that never throws: false, logged, for a message the browser would refuse (over 1 MiB) or a closed pipe. */
export function sends(port, log = () => {}) {
  return (message) => {
    try {
      port.send(message);
      return true;
    } catch (error) {
      log("send-failed", {
        type: message?.type,
        error: String(error?.message ?? error),
      });
      return false;
    }
  };
}

/** The browser's messages as they arrive on `input` ("message", "end"); `send` writes one to `output`. */
export function nativePort(input, output) {
  const events = new EventEmitter();
  let buffer = Buffer.alloc(0);
  input.on("data", (chunk) => {
    buffer = Buffer.concat([buffer, chunk]);
    while (buffer.length >= 4) {
      const length = LITTLE ? buffer.readUInt32LE(0) : buffer.readUInt32BE(0);
      if (length > MAX_IN) {
        buffer = Buffer.alloc(0);
        events.emit("unreadable", "too large");
        return;
      }
      if (buffer.length < 4 + length) return;
      const body = buffer.subarray(4, 4 + length).toString("utf8");
      buffer = buffer.subarray(4 + length);
      let message;
      try {
        message = JSON.parse(body);
      } catch {
        events.emit("unreadable", "not JSON");
        continue;
      }
      events.emit("message", message);
    }
  });
  const end = () => events.emit("end");
  input.on("end", end);
  input.on("error", end);
  return {
    on(name, listener) {
      events.on(name, listener);
      return this;
    },
    send(message) {
      output.write(frame(message));
    },
  };
}
