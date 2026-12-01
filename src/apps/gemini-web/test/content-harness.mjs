// The page script run against a stand-in page, panel and browser, with a clock of its own.
import { readFileSync } from "node:fs";
import vm from "node:vm";

const source = readFileSync(
  new URL("../extension/content.js", import.meta.url),
  "utf8",
);
const flush = async () => {
  for (let i = 0; i < 10; i++) await new Promise(setImmediate);
};

export function load({ responses = [] } = {}) {
  const clock = { now: 1_800_000_000_000, timers: [] };
  let ids = 0;
  const schedule = (fn, ms, every) => {
    clock.timers.push({
      id: ++ids,
      at: clock.now + ms,
      fn,
      every: every ? ms : 0,
    });
    return ids;
  };
  const unschedule = (id) => {
    clock.timers = clock.timers.filter((timer) => timer.id !== id);
  };
  const advance = async (ms) => {
    const until = clock.now + ms;
    for (;;) {
      clock.timers.sort((a, b) => a.at - b.at);
      const next = clock.timers[0];
      if (!next || next.at > until) break;
      clock.timers.shift();
      clock.now = next.at;
      if (next.every)
        clock.timers.push({ ...next, at: clock.now + next.every });
      next.fn();
      await flush();
    }
    clock.now = until;
    await flush();
  };
  const state = {
    id: "c1",
    generating: false,
    blank: true,
    responses,
    written: [],
    submitted: 0,
  };
  const page = {
    conversation: () => state.id,
    title: () => "评审",
    model: () => "Gemini 自动",
    blank: () => state.blank,
    draft: () => state.draft ?? "",
    generating: () => state.generating,
    responses: () => state.responses,
    done: (response) => Boolean(response?.done),
    text: (response) => response?.text ?? "",
    codes: (response) => response?.codes ?? [],
    async write(text) {
      state.written.push(text);
      state.draft = (state.draft ?? "") + text;
      state.blank = false;
      state.onWrite?.();
    },
    async submit(still = () => true) {
      state.beforeClick?.();
      if (!still()) throw new Error("The message may no longer go in");
      state.submitted++;
      state.draft = "";
      state.blank = true;
    },
    clear() {
      state.cleared = (state.cleared ?? 0) + 1;
      state.draft = "";
      state.blank = true;
    },
  };
  const cards = [];
  const statuses = [];
  const panel = {
    create: () => ({
      status: (kind, words) => statuses.push({ kind, words }),
      card(spec) {
        const card = {
          spec: { ...spec },
          removed: false,
          update(next) {
            Object.assign(card.spec, next);
            return card;
          },
          remove() {
            card.removed = true;
          },
        };
        cards.push(card);
        return card;
      },
    }),
  };
  const posted = [];
  const listeners = {};
  let receive = () => {};
  let disconnect = () => {};
  let connects = 0;
  let reloads = 0;
  let observing = false;
  const observers = [];
  let uuid = 0;
  const runtime = {
    id: "agent-hud-gemini-web",
    connect: () => {
      connects++;
      return {
        // A port clones what it carries, which also brings it out of the script's own realm.
        postMessage: (message) =>
          posted.push(JSON.parse(JSON.stringify(message))),
        onMessage: { addListener: (fn) => (receive = fn) },
        onDisconnect: { addListener: (fn) => (disconnect = fn) },
      };
    },
  };
  const i18n = {
    getMessage: (key, subs) =>
      subs?.length ? `${key}(${subs.join(",")})` : key,
  };
  /** The extension is updated under the page: this copy of the script is cut off, and all of `chrome` throws. */
  const invalidate = () => {
    const cut = () => {
      throw new Error("Extension context invalidated.");
    };
    delete runtime.id;
    runtime.connect = cut;
    i18n.getMessage = cut;
  };
  const sandbox = {
    globalThis: null,
    AgentHudGeminiPage: page,
    AgentHudGeminiPanel: panel,
    chrome: { runtime, i18n },
    document: {
      addEventListener: (type, fn) => (listeners[type] = fn),
      documentElement: {},
    },
    location: { reload: () => reloads++ },
    MutationObserver: class {
      constructor(fn) {
        observers.push(fn);
      }
      observe() {
        observing = true;
      }
      disconnect() {
        observing = false;
      }
    },
    crypto: { randomUUID: () => "turn-" + ++uuid },
    setTimeout: (fn, ms) => schedule(fn, ms, false),
    setInterval: (fn, ms) => schedule(fn, ms, true),
    clearTimeout: unschedule,
    clearInterval: unschedule,
    Date: class extends Date {
      static now() {
        return clock.now;
      }
    },
  };
  sandbox.globalThis = sandbox;
  vm.runInNewContext(source, sandbox);
  const mutate = async () => {
    for (const fn of observers) fn();
    await advance(300);
  };
  const of = (type) => posted.filter((message) => message.type === type);
  const typing = () =>
    listeners.keydown({ isTrusted: true, target: { closest: () => ({}) } });
  return {
    clock,
    state,
    cards,
    statuses,
    posted,
    of,
    advance,
    mutate,
    listeners,
    typing,
    invalidate,
    receive: (message) => receive(message),
    disconnect: () => disconnect(),
    connects: () => connects,
    reloads: () => reloads,
    observing: () => observing,
  };
}

/** Gemini answers in the open conversation: it starts, then finishes with `text` and `codes`. */
export async function answer(p, text, codes = []) {
  p.state.generating = true;
  await p.mutate();
  p.state.responses = [...p.state.responses, { done: true, text, codes }];
  p.state.generating = false;
  await p.mutate();
  await p.advance(2_000);
}
