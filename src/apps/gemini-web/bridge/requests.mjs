// Browser actions Agent HUD asks of the active Gemini Web bridge through `hook-channel/requests/gemini-web/`:
// focusing a conversation tab (`focus`) and opening a new conversation with its first message (`start`).
import { valid } from "./mailbox.mjs";
import { scan } from "./redact.mjs";

const START_REFUSED =
  "Blocked before sending to Gemini Web: message looks like a credential or .private/ path";

export function requester({ box, send, log, now = Date.now }) {
  const pending = new Map(); // rid -> { id, action, expiresAt }
  let seq = 0;

  function poll() {
    if (!box.takeRequest) return;
    const at = now();
    for (const [rid, item] of pending) {
      if (item.expiresAt > at) continue;
      pending.delete(rid);
      box.finishRequest?.(item.id, {
        refused: `Gemini Web ${item.action} timed out`,
      });
    }
    if (pending.size) return;
    const req = box.takeRequest();
    if (!req) return;
    if (req.action === "focus") {
      if (!valid(req.session)) {
        box.finishRequest?.(req.id, { refused: "Invalid conversation id" });
        return;
      }
      const rid = "req-" + ++seq;
      pending.set(rid, {
        id: req.id,
        action: "focus",
        expiresAt: Number(req.expiresAt) || at + 10_000,
      });
      if (!send({ type: "focus", rid, session: req.session })) {
        pending.delete(rid);
        box.finishRequest?.(req.id, {
          refused: "Chrome extension port is not connected",
        });
      }
      return;
    }
    if (req.action === "start") {
      if (typeof req.text !== "string" || !req.text.trim()) {
        box.finishRequest?.(req.id, { refused: "Empty start prompt" });
        return;
      }
      if (scan(req.text).length) {
        log("start-blocked", { request: req.id });
        box.finishRequest?.(req.id, { refused: START_REFUSED });
        return;
      }
      const rid = "req-" + ++seq;
      pending.set(rid, {
        id: req.id,
        action: "start",
        expiresAt: Number(req.expiresAt) || at + 60_000,
      });
      log("start-request", { request: req.id });
      if (!send({ type: "start", rid, text: req.text })) {
        pending.delete(rid);
        box.finishRequest?.(req.id, {
          refused: "Chrome extension port is not connected",
        });
      }
      return;
    }
    box.finishRequest?.(req.id, { refused: "Unknown Gemini Web action" });
  }

  function done(message) {
    const item = pending.get(message?.rid);
    if (!item) return;
    pending.delete(message.rid);
    if (!message.ok) {
      box.finishRequest?.(item.id, {
        refused: String(message.error || "Gemini Web action failed"),
      });
      return;
    }
    if (item.action === "start") {
      if (!valid(message.session)) {
        box.finishRequest?.(item.id, {
          refused: "Gemini Web did not return a conversation id",
        });
        return;
      }
      box.finishRequest?.(item.id, {
        sessionId: message.session,
        doneAt: now(),
      });
      return;
    }
    box.finishRequest?.(item.id, { doneAt: now() });
  }

  return { poll, done };
}
