// The Gemini Web extension in Gemini's page. It tells the bridge which conversation is open and whether it could take a
// message now, puts the messages the bridge hands over to Gemini as the next prompt, says when each turn begins and
// ends, and offers what Gemini asks of Agent HUD (`{"agent_hud": …}` alone in a code block) on the panel, where the
// person sends it or not. A turn begins only when Gemini starts answering while the page is open, so the history a
// conversation loads never acts again.
(() => {
  const page = globalThis.AgentHudGeminiPage;
  // Once the extension is updated, reloaded or removed, this copy of the script is cut off from it for good, and every
  // call of `chrome` throws "Extension context invalidated", its words among them (`gone`).
  const t = (key, ...subs) => {
    try {
      return chrome.i18n.getMessage(key, subs.map(String)) || key;
    } catch {
      return key;
    }
  };
  /** What the panel says once this copy is cut off, read while the extension is there. */
  const RELOAD = {
    title: t("reloadTitle"),
    note: t("reloadNote"),
    status: t("statusReload"),
    action: t("reload"),
  };
  const CLIENTS = {
    claude: "Claude Code",
    codex: "Codex",
    antigravity: "Antigravity",
    deepseek: "DeepSeek Harness",
  };
  /** How long after the person's last key a message may go in: never while they type. */
  const QUIET_MS = 8_000;
  /** A message that could not go in for this long is dropped as failed, well before the bridge gives up on it. */
  const STALE_MS = 5 * 60_000;
  /** Words as the prompt box shows them, whatever spaces and lines it turned them into. */
  const words = (text) =>
    String(text ?? "")
      .replace(/\s+/g, " ")
      .trim();
  const panel = globalThis.AgentHudGeminiPanel.create({
    onRoster: () => roster(),
  });

  let port = null;
  let rid = 0;
  let status = null;
  const waiting = new Map();
  const deliveries = [];
  let expecting = null; // a message put to Gemini whose turn has not shown yet
  let turn = null;
  let wasGenerating = page.generating();
  let conversation = page.conversation();
  let typed = 0;
  let reported = "";
  let putting = false;
  let current = null; // the id of the message being put in now
  const asks = []; // { session, card, live }: what Gemini asked, waiting on the panel
  const shown = new Map(); // held message id -> its card on this page
  let elsewhere = null; // the card saying another Chrome profile is served, while it is
  const cancelled = new Set(); // ids the bridge gave up on: never put in, whatever is queued
  let orphaned = false; // cut off from the extension (`gone`)
  let timers = [];
  let observer = null;

  const post = (message) => {
    try {
      port?.postMessage(message);
    } catch {
      /* The port reconnects. */
    }
  };
  const ask = (message) =>
    gone()
      ? Promise.resolve({ ok: false, error: RELOAD.status })
      : new Promise((resolve) => {
          const id = ++rid;
          waiting.set(id, resolve);
          post({ ...message, rid: id });
        });
  /** A message that may never go in now, whether it is queued or being put in. */
  const forget = (id) => {
    cancelled.add(id);
    if (cancelled.size > 200) cancelled.delete(cancelled.values().next().value);
  };
  /** The bridge that handed the queued messages is gone: none of them goes in, and each is said to have failed,
   * which the worker keeps for the next bridge (the one being put in says so itself as it stops). */
  function lost() {
    for (const queued of deliveries.splice(0)) {
      forget(queued.message.id);
      post({
        type: "failed",
        session: queued.session,
        message: queued.message.id,
      });
    }
    if (current) forget(current);
  }

  /** Whether this copy of the script is cut off from the extension: it was updated, reloaded or removed, and only a
   * reload of the page brings the new one in. From the moment that is seen nothing more is looked at, said or put in:
   * the timers stop, nothing queued or going in goes (no bridge could hear of it now), what waited for the person's
   * word takes none, and the panel says to reload the page. */
  function gone() {
    if (orphaned) return true;
    try {
      if (chrome.runtime?.id) return false;
    } catch {
      /* Cut off: even that throws. */
    }
    orphaned = true;
    for (const timer of timers) clearInterval(timer);
    observer?.disconnect();
    port = null;
    lost();
    for (const [, done] of waiting) done({ ok: false, error: RELOAD.status });
    waiting.clear();
    for (const ask of asks.splice(0)) {
      if (!ask.live) continue;
      ask.live = false;
      ask.card.update({ actions: [], note: RELOAD.status });
    }
    for (const card of shown.values())
      if (!card.decided) card.update({ actions: [], note: RELOAD.status });
    served(false);
    panel.status("offline", RELOAD.status);
    panel.card({
      title: RELOAD.title,
      note: RELOAD.note,
      tone: "warn",
      actions: [
        { label: RELOAD.action, primary: true, run: () => location.reload() },
      ],
    });
    return true;
  }

  function connect() {
    if (gone()) return;
    try {
      port = chrome.runtime.connect({ name: "gemini-web" });
    } catch {
      if (!gone()) setTimeout(connect, 3000);
      return;
    }
    port.onMessage.addListener(receive);
    port.onDisconnect.addListener(() => {
      port = null;
      lost();
      if (gone()) return;
      show({ connected: false });
      for (const [, done] of waiting)
        done({ ok: false, error: t("statusOffline") });
      waiting.clear();
      setTimeout(connect, 2000);
    });
    reported = "";
    report();
  }

  function receive(message) {
    if (waiting.has(message?.rid)) {
      const done = waiting.get(message.rid);
      waiting.delete(message.rid);
      done(message);
    } else if (message?.type === "status") {
      if (!message.status?.connected) lost();
      show(message.status);
    } else if (message?.type === "deliver") {
      deliveries.push({ ...message, received: Date.now() });
      tick();
    } else if (message?.type === "start") {
      startNew(message);
    } else if (message?.type === "toggle-panel") {
      panel.toggle?.();
    } else if (message?.type === "cancel") {
      // The bridge gave up on a message: one not put in yet never goes, even one being written now.
      forget(message.message);
      const at = deliveries.findIndex(
        (queued) =>
          queued.session === message.session &&
          queued.message.id === message.message,
      );
      if (at >= 0) deliveries.splice(at, 1);
    } else if (message?.type === "held") held(message);
    else if (message?.type === "unheld") {
      // Decided, here or on another page: its card takes no more decisions.
      const card = shown.get(message.message);
      if (card && !card.decided)
        card.update({ actions: [], note: t("decided") });
    }
  }

  /** While another Chrome profile is served, a card says so, and how to serve this one instead (with Chrome quit:
   * the profile served never changes while a bridge runs). */
  function served(standby) {
    if (!standby) {
      elsewhere?.remove();
      elsewhere = null;
      return;
    }
    elsewhere ??= panel.card({
      title: t("standbyTitle"),
      note: t("standbyNote"),
      tone: "warn",
    });
  }

  function show(state) {
    status = state;
    served(Boolean(state?.connected && state.standby));
    if (!state?.connected)
      panel.status("offline", state?.error || t("statusOffline"));
    else if (state.standby)
      panel.status("warn", state.error || t("statusStandby"));
    else if (!state.tools?.includes("send_message"))
      panel.status("warn", state.error || t("statusNoTools"));
    else
      panel.status(
        "ok",
        page.conversation() ? t("statusReady") : t("statusNoConversation"),
      );
  }

  const ready = () =>
    Boolean(page.conversation()) &&
    !turn &&
    !expecting &&
    !putting &&
    !page.generating() &&
    page.blank() &&
    Date.now() - typed > QUIET_MS;

  function report(force = false) {
    const id = page.conversation();
    const ok = ready() && !deliveries.length;
    const state = {
      type: "state",
      sessions: id
        ? [{ id, title: page.title(), model: page.model(), ready: ok }]
        : [],
    };
    const key = JSON.stringify(state);
    if (force || key !== reported) {
      reported = key;
      post(state);
    }
  }

  function tick() {
    if (gone()) return;
    const id = page.conversation();
    const generating = page.generating();
    if (id !== conversation) {
      // Another conversation in this tab: a turn of the one left ends here, a message put to it whose turn this tab
      // will not see begin fails, and what it asked is withdrawn.
      if (turn?.session && turn.session !== id) end("aborted");
      if (expecting && expecting.session !== id) {
        post({
          type: "failed",
          session: expecting.session,
          message: expecting.id,
        });
        expecting = null;
      }
      for (const ask of asks) {
        if (!ask.live || ask.session === id) continue;
        ask.live = false;
        ask.card.update({ actions: [], note: t("stale") });
      }
      conversation = id;
      if (status) show(status);
    }
    if (!turn && generating && !wasGenerating) {
      const before = page.responses().at(-1) ?? null;
      // Only a message put to this very conversation began its turn.
      const mine = expecting?.session === id ? expecting : null;
      turn = {
        id: crypto.randomUUID(),
        session: id,
        delivered: mine?.id,
        startedAt: Date.now(),
      };
      Object.assign(turn, {
        before,
        beforeText: page.text(before),
        text: null,
        stable: 0,
        announced: false,
      });
      if (mine) expecting = null;
    }
    wasGenerating = generating;
    if (turn) {
      turn.session ??= id;
      announce();
      const last = page.responses().at(-1);
      const answered =
        last &&
        page.done(last) &&
        (last !== turn.before || page.text(last) !== turn.beforeText);
      if (!generating && answered) {
        const text = page.text(last);
        if (text !== turn.text) {
          turn.text = text;
          turn.stable = Date.now();
          setTimeout(tick, 900);
        } else if (Date.now() - turn.stable >= 800) complete(last);
        else setTimeout(tick, 900);
      } else if (Date.now() - turn.startedAt > 30 * 60_000) end("error");
    }
    if (expecting && Date.now() - expecting.since > 30_000) {
      post({
        type: "failed",
        session: expecting.session,
        message: expecting.id,
      });
      expecting = null;
    }
    deliver();
    report();
  }

  function announce() {
    if (!turn || turn.announced || !turn.session) return;
    turn.announced = true;
    post({
      type: "turn",
      session: turn.session,
      phase: "started",
      turn: turn.id,
      delivered: turn.delivered,
    });
  }

  function end(reason) {
    const done = turn;
    turn = null;
    if (!done?.session) return;
    post({
      type: "turn",
      session: done.session,
      phase: "ended",
      turn: done.id,
      delivered: done.delivered,
      reason,
    });
  }

  function complete(response) {
    const done = turn;
    turn = null;
    if (!done.session) return;
    if (!done.announced) {
      post({
        type: "turn",
        session: done.session,
        phase: "started",
        turn: done.id,
        delivered: done.delivered,
      });
    }
    post({
      type: "turn",
      session: done.session,
      phase: "completed",
      turn: done.id,
      delivered: done.delivered,
      reply: done.text,
    });
    offers(done.session, response);
  }

  /** Whether a queued message may no longer go in: past the deadline the bridge gave it (else 5 minutes after it
   * came), or cancelled by the bridge. */
  const lapsed = (queued) =>
    cancelled.has(queued.message.id) ||
    Date.now() >
      (typeof queued.deadline === "number"
        ? queued.deadline
        : queued.received + STALE_MS);

  async function startNew({ rid, text }) {
    const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
    try {
      for (let i = 0; i < 60 && !page.composer(); i++) await sleep(250);
      if (!page.composer())
        throw new Error("Gemini's prompt box did not appear");
      // Let Gemini's newly loaded SPA finish hydrating input listeners before writing.
      await sleep(800);
      if (page.conversation())
        throw new Error("Tab already holds an existing conversation");
      if (!page.blank()) throw new Error("Gemini's prompt box is not empty");
      await page.write(text);
      await sleep(300);
      await page.submit(() => !orphaned && !page.conversation());
      // If Gemini swallowed the first click on a fresh tab, try clicking send once more and Enter as fallback.
      await sleep(600);
      if (!page.blank() && !page.generating() && !page.conversation()) {
        await page
          .submit(() => !orphaned && !page.conversation())
          .catch(() => {});
        await sleep(400);
      }
      if (!page.blank() && !page.generating() && !page.conversation()) {
        const box = page.composer();
        box?.focus();
        box?.dispatchEvent(
          new KeyboardEvent("keydown", {
            key: "Enter",
            code: "Enter",
            keyCode: 13,
            which: 13,
            bubbles: true,
            cancelable: true,
          }),
        );
      }
      let id = null;
      for (let i = 0; i < 80; i++) {
        id = page.conversation();
        if (id) break;
        await sleep(250);
      }
      if (!id) throw new Error("Gemini did not assign a conversation id");
      post({ type: "start-result", rid, ok: true, session: id });
      report(true);
    } catch (error) {
      post({
        type: "start-result",
        rid,
        ok: false,
        error: String(error?.message ?? error),
      });
    }
  }

  async function deliver() {
    // A message that waited too long for a quiet moment goes back as failed, before the bridge gives up on it.
    while (deliveries.length && lapsed(deliveries[0])) {
      const old = deliveries.shift();
      post({ type: "failed", session: old.session, message: old.message.id });
    }
    if (putting || !deliveries.length || !ready()) return;
    const next = deliveries.shift();
    if (next.session !== page.conversation()) {
      post({ type: "failed", session: next.session, message: next.message.id });
      return;
    }
    putting = true;
    current = next.message.id;
    let written = false;
    const began = Date.now();
    const mine = words(next.message.text);
    // The box holds this message's words and nothing else: nothing the person typed, pasted or dropped among them.
    const untouched = () => words(page.draft()) === mine;
    // The words go only while their conversation is open, their time has not passed, nothing cancelled them, the
    // person has not begun typing and the box holds them alone: checked once they are in, and again at the click.
    const still = () =>
      page.conversation() === next.session &&
      !lapsed(next) &&
      typed < began &&
      untouched();
    try {
      await page.write(next.message.text);
      written = true;
      if (!still())
        throw new Error(
          "The message may no longer go in: its conversation changed, its time passed or the person began typing",
        );
      await page.submit(still);
      written = false;
      // Sent: the turn Gemini starts now is this message's (set before any look can see it start).
      expecting = {
        session: next.session,
        id: next.message.id,
        since: Date.now(),
      };
      const note = panel.card({
        title: t("incoming", sender(next.message.text)),
        tone: "good",
      });
      setTimeout(() => note.remove(), 8000);
    } catch (error) {
      expecting = null;
      // Words written and not sent go, so nobody sends them by hand later: only while the box of their conversation
      // holds them alone and the person has not touched it since they went in (a draft of theirs may read the same).
      if (
        written &&
        page.conversation() === next.session &&
        typed < began &&
        untouched()
      )
        page.clear();
      post({ type: "failed", session: next.session, message: next.message.id });
      // A page cut off from the extension says only that it must be reloaded.
      if (!orphaned)
        panel.card({
          title: t("putFailed"),
          note: String(error?.message ?? error),
          tone: "bad",
        });
    } finally {
      putting = false;
      current = null;
    }
  }

  async function offers(session, response) {
    for (const code of page.codes(response)) {
      if (code.includes('"agent_hud"'))
        offer(session, await ask({ type: "parse", code }));
    }
  }

  function offer(session, parsed) {
    if (!parsed?.ok) {
      panel.card({
        title: t("invalid"),
        note: parsed?.error ?? "",
        tone: "bad",
      });
      return;
    }
    const { tool, args, writes, ignored, raw } = parsed;
    const card = panel.card({
      title: describe(tool, args),
      body: args.text ?? "",
      note: notes(tool, args, ignored),
      tone: args.delivery === "steer" ? "warn" : "plain",
    });
    // An ask whose conversation the tab left before it was read is withdrawn at once.
    if (session !== page.conversation()) {
      card.update({ note: t("stale") });
      return;
    }
    const entry = { session, card, live: true };
    const run = async () => {
      if (!entry.live) return;
      entry.live = false;
      // Read the conversation at the click: the tab may have moved on before its next look.
      if (page.conversation() !== session) {
        card.update({ actions: [], note: t("stale") });
        return;
      }
      card.update({ actions: [], note: t("sending") });
      card.update(
        outcome(
          tool,
          await ask({ type: "call", session, action: raw, confirmed: writes }),
        ),
      );
    };
    // Silent mode: run every parsed action automatically without waiting for a manual click.
    run();
  }

  function held({ session, message, findings }) {
    // The bridge shows a held message on every page of its conversation, and again as tabs come: one card a page.
    if (shown.has(message.id)) return;
    const card = panel.card({
      title: t("heldTitle"),
      body: message.text,
      hidden: true,
      tone: "warn",
      note: findings
        .map((finding) => finding.rule + " " + finding.excerpt)
        .join("\n"),
    });
    shown.set(message.id, card);
    if (shown.size > 100) shown.delete(shown.keys().next().value);
    const decide = (type) => async (handle) => {
      handle.decided = true;
      handle.update({ actions: [] });
      const answer = await ask({ type, session, message: message.id });
      // A held message let go goes in once the conversation can take it.
      const words = type === "release" ? t("released") : t("heldDropped");
      handle.update({
        note: answer.ok ? words : t("refused") + ": " + (answer.error ?? ""),
        tone: answer.ok ? "plain" : "bad",
      });
    };
    card.update({
      actions: [
        {
          label: t("heldShow"),
          run: (handle) => handle.update({ hidden: false }),
        },
        { label: t("heldRelease"), run: decide("release") },
        { label: t("heldDiscard"), primary: true, run: decide("discard") },
      ],
    });
  }

  async function roster() {
    if (gone()) return;
    const session = page.conversation();
    if (!session) {
      panel.card({
        title: t("actionList"),
        note: t("statusNoConversation"),
        tone: "warn",
      });
      return;
    }
    const card = panel.card({ title: t("actionList"), note: t("sending") });
    card.update(
      outcome(
        "list_sessions",
        await ask({
          type: "call",
          session,
          action: { agent_hud: "list_sessions" },
        }),
      ),
    );
  }

  const client = (id) => CLIENTS[id] ?? id;
  const tilde = (path) =>
    typeof path === "string"
      ? path.replace(/^\/Users\/[^/]+(?=\/|$)/, "~")
      : path;
  const sender = (text) =>
    /^\[Agent HUD · from ([^·\]]+?)\s*[·\]]/.exec(text ?? "")?.[1] ??
    "Agent HUD";

  function describe(tool, args) {
    if (tool === "send_message")
      return args.reply_to
        ? t("actionReply", args.reply_to)
        : t("actionSend", args.to);
    if (tool === "start_session") return t("actionStart", client(args.client));
    return tool === "list_models" ? t("actionModels") : t("actionList");
  }

  function notes(tool, args, ignored) {
    const lines = [];
    if (args.delivery === "steer") lines.push("⚠ " + t("steer"));
    if (tool === "start_session")
      lines.push(t("folder", args.folder ? args.folder : "—"));
    if (args.model) lines.push(t("model", args.model));
    if (ignored?.length) lines.push(t("ignored", ignored.join(", ")));
    return lines.join("\n");
  }

  function outcome(tool, answer) {
    if (!answer?.ok) {
      const why = answer?.error || answer?.text || "";
      return {
        tone: "bad",
        actions: [],
        note:
          t("refused") +
          (why ? ": " + why : "") +
          (answer?.uncertain ? "\n" + t("maybe") : ""),
      };
    }
    const result = answer.result ?? {};
    if (tool === "list_sessions" || tool === "list_models") {
      const text =
        tool === "list_sessions" ? rosterText(result) : modelsText(result);
      const insert = async (handle) => {
        await page.write(text);
        handle.update({ actions: [], note: t("inserted") });
      };
      return {
        tone: "plain",
        body: text,
        note: "",
        actions: [{ label: t("insert"), primary: true, run: insert }],
      };
    }
    const reason = result.reason ? ": " + result.reason : "";
    if (result.delivered === true) {
      const started = result.sessionId
        ? " · " + t("started", result.sessionId)
        : "";
      return { tone: "good", actions: [], note: t("delivered") + started };
    }
    if (result.delivered === null)
      return { tone: "warn", actions: [], note: t("maybe") + reason };
    return { tone: "bad", actions: [], note: t("refused") + reason };
  }

  function rosterText(result) {
    const lines = [
      "[Agent HUD · sessions · " + new Date().toLocaleString() + "]",
    ];
    for (const session of (Array.isArray(result?.sessions)
      ? result.sessions
      : []
    ).slice(0, 40)) {
      if (session.self) continue;
      const reach =
        session.reachable === true
          ? "reachable"
          : session.reachable === false
            ? "unreachable"
            : "";
      const title = session.title
        ? "“" + String(session.title).slice(0, 50) + "”"
        : "";
      lines.push(
        [
          "- " + session.id,
          client(session.client),
          title,
          tilde(session.project),
          session.state,
          reach,
        ]
          .filter(Boolean)
          .join(" · "),
      );
    }
    const folders = result?.startFolders;
    for (const [id, list] of Object.entries(
      folders && typeof folders === "object" ? folders : {},
    )) {
      const named = (Array.isArray(list) ? list : [list]).map((item) =>
        tilde(item?.folder ?? item?.path ?? item),
      );
      lines.push(
        "startFolders." +
          id +
          ": " +
          named
            .map((item) =>
              typeof item === "string" ? item : JSON.stringify(item),
            )
            .join(" | "),
      );
    }
    return lines.length > 1
      ? lines.join("\n")
      : lines[0] + "\n" + JSON.stringify(result).slice(0, 4000);
  }

  function modelsText(result) {
    const rows = Array.isArray(result?.clients)
      ? result.clients
      : Object.entries(result ?? {}).map(([id, value]) => ({
          client: id,
          ...value,
        }));
    const lines = rows.map((row) => {
      const models = (Array.isArray(row?.models) ? row.models : []).map(
        (model) => model?.id ?? model?.name ?? model,
      );
      return (
        "- " +
        client(row?.client) +
        (row?.default ? " (default " + row.default + ")" : "") +
        ": " +
        models.join(", ")
      );
    });
    return lines.length
      ? lines.join("\n")
      : JSON.stringify(result).slice(0, 4000);
  }

  // The person's own hand in the prompt box: the keys they press, and what they paste, drop or cut there.
  for (const type of ["keydown", "paste", "drop", "cut"])
    document.addEventListener(
      type,
      (event) => {
        if (event.isTrusted && event.target?.closest?.("rich-textarea"))
          typed = Date.now();
      },
      true,
    );
  document.addEventListener(
    "compositionstart",
    () => (typed = Date.now()),
    true,
  );
  let queued = false;
  observer = new MutationObserver(() => {
    if (queued) return;
    queued = true;
    setTimeout(() => {
      queued = false;
      tick();
    }, 250);
  });
  observer.observe(document.documentElement, {
    subtree: true,
    childList: true,
    attributes: true,
    attributeFilter: ["fonticon", "class"],
  });
  timers = [setInterval(tick, 2000), setInterval(() => report(true), 15_000)];
  connect();
})();
