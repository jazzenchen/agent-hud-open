// The Gemini Web extension's worker: one port to the bridge (Chrome's native messaging, `app.agenthud.gemini_web`) for
// every Gemini tab. It tells the bridge which conversations the tabs hold, hands each tab the messages for its own
// conversation, and reads what Gemini asks of Agent HUD with the bridge's own rules (`actions.js`, the copy of
// bridge/actions.mjs the installer puts beside it). With no Gemini tab open the port closes and the bridge exits, so
// Agent HUD says those conversations take a message once they are open again.
import { fromCode } from "./actions.js";

const HOST = "app.agenthud.gemini_web";
/** What the tabs say of their turns while no bridge is connected waits for the next one: at most this many words. */
const LATER = 200;
const tabs = new Map(); // tab id -> { id, port, sessions, at, turns: Map(turn id -> { session, delivered }) }
const waiting = new Map(); // the bridge's rid -> what answers the tab
const starting = new Map(); // new tab id -> { rid, text, timer }
const later = []; // turns and failures the tabs told while no bridge was connected
let native = null;
let rid = 0;
let status = { connected: false };
let retry = null;
/** This Chrome profile's own id, made once and kept in its storage: the bridge serves one profile at a time. */
const profile = chrome.storage.local
  .get("profile")
  .then(async ({ profile: id }) => {
    if (typeof id === "string" && id) return id;
    const made = crypto.randomUUID();
    await chrome.storage.local.set({ profile: made });
    return made;
  })
  .catch(() => crypto.randomUUID());

/** Posts to a port that may be gone: false when it was. */
function post(port, message) {
  try {
    port.postMessage(message);
    return true;
  } catch {
    return false;
  }
}

function broadcast() {
  for (const { port } of tabs.values()) post(port, { type: "status", status });
}

/** What a tab says of its turns reaches the bridge, or the next one when none is connected: a bridge that took over
 * from one that ended learns how the messages that one handed went. */
function toBridge(message) {
  if (native && post(native, message)) return;
  later.push(message);
  if (later.length > LATER) later.shift();
}

async function connect() {
  const id = await profile;
  if (native || !tabs.size) return;
  try {
    native = chrome.runtime.connectNative(HOST);
  } catch (error) {
    fail(String(error?.message ?? error));
    return;
  }
  native.onMessage.addListener(fromBridge);
  native.onDisconnect.addListener(() =>
    fail(chrome.runtime.lastError?.message),
  );
  request({ type: "hello", profile: id }, (answer) => {
    status = {
      connected: Boolean(answer.ok),
      version: answer.version,
      tools: answer.tools ?? [],
      error: answer.error,
      standby: Boolean(answer.standby),
    };
    broadcast();
  });
  pushState();
  for (const message of later.splice(0)) toBridge(message);
}

function fail(error) {
  native = null;
  status = { connected: false, error };
  for (const [, done] of waiting)
    done({ ok: false, error: error || "The Gemini Web bridge is gone" });
  waiting.clear();
  broadcast();
  clearTimeout(retry);
  retry = setTimeout(connect, 5000);
}

function request(message, done) {
  if (!native) {
    done({
      ok: false,
      error: status.error || "The Gemini Web bridge is not connected",
    });
    return;
  }
  const id = ++rid;
  waiting.set(id, done);
  if (post(native, { ...message, rid: id })) return;
  waiting.delete(id);
  done({ ok: false, error: "The Gemini Web bridge is gone" });
}

/** The tabs holding `session`, the latest to report first; with `ready`, only those that said it can take a message. */
function holders(session, ready = false) {
  return [...tabs.values()]
    .filter((tab) =>
      tab.sessions.some(
        (held) => held.id === session && (!ready || held.ready === true),
      ),
    )
    .sort((a, b) => b.at - a.at);
}

function fromBridge(message) {
  if (message?.type === "result") {
    const done = waiting.get(message.rid);
    waiting.delete(message.rid);
    done?.(message);
  } else if (message?.type === "deliver") {
    // Only a tab that said its conversation can take a message gets one. With none, no page has it: the bridge keeps
    // it for the next moment one can.
    const [holder] = holders(message.session, true);
    if (!holder || !post(holder.port, message)) {
      native?.postMessage({
        type: "unrouted",
        session: message.session,
        message: message.message?.id,
      });
    }
  } else if (message?.type === "standby") {
    // The bridge began serving this profile (the bridge that held the lock before it ended).
    status = { ...status, standby: Boolean(message.standby) };
    broadcast();
  } else if (["held", "unheld", "cancel"].includes(message?.type)) {
    // Every tab of the conversation: a held card stays on the others when one closes, and each page shows it once.
    for (const tab of holders(message.session)) post(tab.port, message);
  } else if (message?.type === "focus") {
    focusConversation(message.rid, message.session);
  } else if (message?.type === "start") {
    startConversation(message.rid, message.text);
  }
}

async function findAppTab(idleOnly = false) {
  const ordered = [...tabs.values()].sort((a, b) => b.at - a.at);
  for (const entry of ordered) {
    if (idleOnly && (entry.turns.size > 0 || starting.has(entry.id))) continue;
    try {
      const info = await chrome.tabs.get(entry.id);
      if (info?.windowId === undefined) continue;
      const win = await chrome.windows.get(info.windowId);
      if (win?.type === "app") return { entry, info, windowId: info.windowId };
    } catch {
      /* Tab or window gone. */
    }
  }
  return null;
}

async function focusConversation(rid, session) {
  try {
    const [holder] = holders(session);
    if (holder) {
      const info = await chrome.tabs.get(holder.id);
      if (info?.windowId !== undefined)
        await chrome.windows.update(info.windowId, { focused: true });
      await chrome.tabs.update(holder.id, { active: true });
      native?.postMessage({ type: "request-result", rid, ok: true });
      return;
    }
    if (!/^[A-Za-z0-9_-]{6,116}$/.test(String(session ?? "")))
      throw new Error("Invalid conversation id");
    const url = "https://gemini.google.com/app/" + session;
    const appTab = await findAppTab(true);
    if (appTab) {
      await chrome.windows.update(appTab.windowId, { focused: true });
      await chrome.tabs.update(appTab.entry.id, { url, active: true });
      native?.postMessage({ type: "request-result", rid, ok: true });
      return;
    }
    const created = await chrome.tabs.create({ url, active: true });
    if (created?.windowId !== undefined)
      await chrome.windows.update(created.windowId, { focused: true });
    native?.postMessage({ type: "request-result", rid, ok: true });
  } catch (error) {
    native?.postMessage({
      type: "request-result",
      rid,
      ok: false,
      error: String(error?.message ?? error),
    });
  }
}

async function startConversation(rid, text) {
  const failStart = (tabId, error) => {
    const job = starting.get(tabId);
    if (!job) return;
    starting.delete(tabId);
    native?.postMessage({
      type: "request-result",
      rid: job.rid,
      ok: false,
      error,
    });
  };
  try {
    const appTab = await findAppTab(true);
    if (appTab) {
      const tabId = appTab.entry.id;
      const onBlankApp =
        appTab.entry.sessions.length === 0 &&
        /^https:\/\/gemini\.google\.com\/(?:u\/\d+\/)?app\/?(?:\?.*)?$/.test(
          appTab.info.url ?? "",
        );
      await chrome.windows
        .update(appTab.windowId, { focused: true })
        .catch(() => {});
      const timer = setTimeout(
        () => failStart(tabId, "Gemini page did not load in time"),
        30_000,
      );
      if (onBlankApp) {
        starting.set(tabId, { rid, text, timer, sent: true });
        post(appTab.entry.port, { type: "start", rid, text });
      } else {
        starting.set(tabId, { rid, text, timer, sent: false });
        await chrome.tabs.update(tabId, {
          url: "https://gemini.google.com/app",
          active: true,
        });
      }
      return;
    }
    const created = await chrome.tabs.create({
      url: "https://gemini.google.com/app",
      active: true,
    });
    if (created?.id === undefined)
      throw new Error("Chrome did not create a Gemini tab");
    if (created.windowId !== undefined)
      await chrome.windows
        .update(created.windowId, { focused: true })
        .catch(() => {});
    const timer = setTimeout(
      () => failStart(created.id, "Gemini page did not load in time"),
      30_000,
    );
    starting.set(created.id, { rid, text, timer });
  } catch (error) {
    native?.postMessage({
      type: "request-result",
      rid,
      ok: false,
      error: String(error?.message ?? error),
    });
  }
}

function pushState() {
  const sessions = new Map();
  for (const tab of [...tabs.values()].sort((a, b) => a.at - b.at)) {
    for (const held of tab.sessions)
      sessions.set(held.id, {
        ...held,
        ready: held.ready || sessions.get(held.id)?.ready,
      });
  }
  if (native) post(native, { type: "state", sessions: [...sessions.values()] });
}

function fromTab(tab, port, message) {
  const entry = tabs.get(tab);
  if (!entry || !message) return;
  if (message.type === "state") {
    const before = new Set(entry.sessions.map((held) => held.id));
    entry.sessions = Array.isArray(message.sessions) ? message.sessions : [];
    entry.at = Date.now();
    pushState();
    // A conversation this tab just began holding gets its held messages shown here too.
    const fresh = entry.sessions
      .map((held) => held.id)
      .filter((id) => !before.has(id));
    if (fresh.length && native)
      post(native, { type: "replay", sessions: fresh });
  } else if (message.type === "turn") {
    // What runs in this tab, so a turn whose tab goes without a word is ended for it.
    if (message.phase === "started")
      entry.turns.set(message.turn, {
        session: message.session,
        delivered: message.delivered,
      });
    else entry.turns.delete(message.turn);
    toBridge(message);
  } else if (message.type === "failed") {
    toBridge(message);
  } else if (message.type === "start-result") {
    const job = starting.get(tab);
    if (job && job.rid === message.rid) {
      clearTimeout(job.timer);
      starting.delete(tab);
    }
    native?.postMessage({
      type: "request-result",
      rid: message.rid,
      ok: Boolean(message.ok),
      session: message.session,
      error: message.error,
    });
  } else if (message.type === "parse") {
    const parsed = fromCode(message.code);
    let raw = null;
    try {
      raw = JSON.parse(message.code);
    } catch {
      /* fromCode says why. */
    }
    post(
      port,
      parsed && !parsed.error
        ? { type: "parsed", rid: message.rid, ok: true, ...parsed, raw }
        : {
            type: "parsed",
            rid: message.rid,
            ok: false,
            error: parsed?.error ?? "Not an action",
          },
    );
  } else if (["call", "release", "discard"].includes(message.type)) {
    const { rid: asked, ...rest } = message;
    // A tab speaks only for the conversation it holds now: an ask left from one it moved away from goes nowhere.
    if (!entry.sessions.some((held) => held.id === message.session)) {
      post(port, {
        type: "result",
        rid: asked,
        ok: false,
        error: "This tab does not hold that conversation now",
      });
      return;
    }
    request(rest, (answer) =>
      post(port, { ...answer, type: "result", rid: asked }),
    );
  }
}

chrome.runtime.onConnect.addListener((port) => {
  const tab = port.sender?.tab?.id;
  if (port.name !== "gemini-web" || tab === undefined) return;
  tabs.set(tab, {
    id: tab,
    port,
    sessions: [],
    at: Date.now(),
    turns: new Map(),
  });
  // A Gemini tab Chrome discards to save memory could take no message.
  chrome.tabs.update(tab, { autoDiscardable: false }).catch(() => {});
  post(port, { type: "status", status });
  connect();
  const pendingStart = starting.get(tab);
  if (pendingStart && !pendingStart.sent) {
    pendingStart.sent = true;
    post(port, {
      type: "start",
      rid: pendingStart.rid,
      text: pendingStart.text,
    });
  }
  port.onMessage.addListener((message) => fromTab(tab, port, message));
  port.onDisconnect.addListener(() => {
    const entry = tabs.get(tab);
    tabs.delete(tab);
    const job = starting.get(tab);
    if (job?.sent) {
      clearTimeout(job.timer);
      starting.delete(tab);
      native?.postMessage({
        type: "request-result",
        rid: job.rid,
        ok: false,
        error: "Gemini tab closed before the conversation started",
      });
    }
    // A tab closed or reloaded mid-turn says no more of it: its turns end here, so its conversation takes messages
    // again.
    for (const [turn, { session, delivered }] of entry?.turns ?? []) {
      const ended = { type: "turn", session, phase: "ended", turn };
      toBridge({ ...ended, delivered, reason: "aborted" });
    }
    pushState();
    if (!tabs.size && native) {
      native.disconnect();
      native = null;
      status = { connected: false };
    }
  });
});

chrome.tabs?.onRemoved?.addListener((tabId) => {
  const job = starting.get(tabId);
  if (!job) return;
  clearTimeout(job.timer);
  starting.delete(tabId);
  native?.postMessage({
    type: "request-result",
    rid: job.rid,
    ok: false,
    error: "Gemini tab closed before the conversation started",
  });
});

chrome.action?.onClicked?.addListener((tab) => {
  const entry = tab?.id !== undefined ? tabs.get(tab.id) : null;
  if (entry) post(entry.port, { type: "toggle-panel" });
});
