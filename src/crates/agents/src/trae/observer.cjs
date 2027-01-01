// Opt-in local receiver for TRAE CN IDE. One extension tracks several
// explicitly bound native Auto tasks in the same project and wakes them one
// at a time with a one-use nonce; it never types or reads a prompt body. Only
// when the user explicitly allows start does it create a new task through
// `chat.newSessionWithModel`, prove the new native id through the real hook
// probe and registration callback, and wait for several consecutive stable
// Auto + WaitingInput + same-project + idle-window samples before accepting it.
// A failed start is recorded once and never retried, re-probed or duplicated;
// recovery only navigates back to the original binding when the just-created
// id is still selected, idle and inactive. The HUD hook validates the actual
// hook session, project and request id before handing over the body.
const fs = require("node:fs/promises");
const path = require("node:path");
const { createHash, randomUUID } = require("node:crypto");

const SESSION = /^trae-cn:([a-zA-Z0-9_-]{1,116})$/;
const valid = (id) =>
  typeof id === "string" && /^[a-zA-Z0-9_-]{1,116}$/.test(id);
const nativeId = (sessionId) => {
  const match = typeof sessionId === "string" ? SESSION.exec(sessionId) : null;
  return match ? match[1] : null;
};
// Hook-channel observers name the native id, never the HUD-prefixed form.
const rawId = (sessionId) =>
  nativeId(sessionId) ?? (valid(sessionId) ? sessionId : null);
const folderKey = (value) => {
  let text = path.resolve(value);
  if (process.platform === "win32") {
    text = text.replace(/[\\/]+$/, "");
    if (/^\\\\\?\\UNC\\/i.test(text))
      text = "\\\\" + text.slice("\\\\?\\UNC\\".length);
    else if (text.startsWith("\\\\?\\")) text = text.slice(4);
    return text.replace(/\//g, "\\").toLowerCase();
  }
  return text.replace(/\/+$/, "").toLowerCase();
};
const same = (a, b) =>
  typeof a === "string" &&
  typeof b === "string" &&
  folderKey(a) === folderKey(b);
const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
// A task this receiver woke may finish before the next survey observes it
// busy. Forget that explanation after a short grace so it cannot linger;
// a task actually seen busy stays explained until it returns to WaitingInput.
const WOKEN_GRACE_MS = 15_000;
// A newly created task becomes idle/Auto/WaitingInput asynchronously after
// the probe callback. Wait up to this window for consecutive stable samples.
const STABLE_WINDOW_MS = 8000;
const STABLE_SAMPLES = 3;
const STABLE_POLL_MS = 250;
const exists = (file) =>
  fs.lstat(file).then(
    () => true,
    (e) => e.code !== "ENOENT",
  );

// Accepts the old single binding and the multi binding:
//   {workspace, sessionId} | {workspace, sessionId, sessions:[...]}
// Every listed id must be a full trae-cn:<native> id; duplicates are removed
// in order. An invalid binding yields null so nothing is ever sent.
function parseBindings(binding) {
  if (
    !binding ||
    typeof binding !== "object" ||
    typeof binding.workspace !== "string" ||
    !path.isAbsolute(binding.workspace)
  )
    return null;
  const raw = [];
  if (binding.sessionId !== undefined) raw.push(binding.sessionId);
  if (binding.sessions !== undefined) {
    if (!Array.isArray(binding.sessions)) return null;
    raw.push(...binding.sessions);
  }
  if (!raw.length) return null;
  if (binding.allowStart !== undefined && typeof binding.allowStart !== "boolean")
    return null;
  const sessions = [];
  for (const entry of raw) {
    if (typeof entry !== "string" || !SESSION.test(entry)) return null;
    if (!sessions.includes(entry)) sessions.push(entry);
  }
  return { workspace: binding.workspace, sessions, allowStart: binding.allowStart === true };
}

async function read(file) {
  const meta = await fs.lstat(file);
  if (!meta.isFile() || meta.size > 1024 * 1024)
    throw new Error("Invalid envelope");
  return JSON.parse(await fs.readFile(file, "utf8"));
}

async function next(box, session, now) {
  const found = [];
  const names = await fs.readdir(box).catch((e) => {
    if (e.code === "ENOENT") return [];
    throw e;
  });
  for (const name of names) {
    if (!name.endsWith(".json") || !valid(name.slice(0, -5))) continue;
    const id = name.slice(0, -5);
    const {
      targetSession,
      id: request,
      at,
      subMsNanos,
      expiresAt,
      takenAt,
      startedAt,
      expiredAt,
      cancelledAt,
      refused,
    } = await read(path.join(box, name));
    if (
      targetSession !== session ||
      request !== id ||
      !Number.isSafeInteger(at) ||
      !Number.isSafeInteger(expiresAt) ||
      at > now + 1000 ||
      expiresAt <= now ||
      [takenAt, startedAt, expiredAt, cancelledAt, refused].some(
        (x) => x !== undefined,
      ) ||
      names.includes(id + ".cancel") ||
      names.includes(id + ".claim")
    )
      continue;
    found.push({ id, at, fraction: subMsNanos || 0, expiresAt });
  }
  found.sort(
    (a, b) =>
      a.at - b.at || a.fraction - b.fraction || a.id.localeCompare(b.id),
  );
  return found[0];
}

function receiver(v, channel, binding) {
  const parsed = parseBindings(binding);
  if (!parsed) return;
  const { workspace, allowStart } = parsed;
  const sessions = [...parsed.sessions];
  const folder = path.join(channel, "trae-wake");
  const boxOf = (sessionId) =>
    path.join(channel, "prompts", "trae--" + nativeId(sessionId));
  const call = (name, ...args) =>
    v.commands.executeCommand("icube." + name, ...args);
  // TRAE chat V2 keeps getSessionRunningStatus at WaitingInput for every
  // task; the real turn state is in the HUD hook inbox. Use only lstat mtimes
  // of the exact source/session/kind files and the startedAt of this woken
  // request: an observation at/after start with no newer completion means
  // our own task is running. No prompt, body or hook file content is read.
  // `channel` is `<data>/hook-channel`; the hook inbox lives beside it at
  // `<data>/hooks/inbox`, never under the channel folder itself.
  const hookInbox = path.join(path.dirname(channel), "hooks", "inbox");
  const hookFile = (sessionId, kind) => {
    const hash = createHash("sha256");
    for (const field of ["trae-cn", sessionId, kind]) {
      const bytes = Buffer.from(field, "utf8");
      const length = Buffer.alloc(8);
      length.writeBigUInt64LE(BigInt(bytes.length));
      hash.update(length);
      hash.update(bytes);
    }
    return path.join(hookInbox, hash.digest("hex") + ".json");
  };
  const hookMtime = async (sessionId, kind) => {
    try {
      const metadata = await fs.lstat(hookFile(sessionId, kind));
      return metadata.isFile() && Number.isFinite(metadata.mtimeMs)
        ? metadata.mtimeMs
        : null;
    } catch {
      return null;
    }
  };
  const hookState = async (sessionId, startedAt) => {
    if (!Number.isFinite(startedAt)) return "unknown";
    const [seen, done] = await Promise.all([
      hookMtime(sessionId, "session-observation"),
      hookMtime(sessionId, "completion"),
    ]);
    if (done !== null && done >= startedAt) return "finished";
    if (seen !== null && seen >= startedAt) return "running";
    return "unknown";
  };
  const startRoot = path.join(channel, "trae-start");
  const startId = createHash("sha256")
    .update(folderKey(workspace))
    .digest("hex")
    .slice(0, 32);
  const ownBinding = path.join(startRoot, "bindings", startId + ".json");
  const capability = path.join(startRoot, "capability.json");
  const owner = "pid-" + process.pid + "-" + randomUUID().replaceAll("-", "").slice(0, 12);
  const writeJson = async (file, value) => {
    await fs.mkdir(path.dirname(file), { recursive: true, mode: 0o700 });
    const tmp = file + "." + randomUUID().slice(0, 8) + ".tmp";
    await fs.writeFile(tmp, JSON.stringify(value), { flag: "wx", mode: 0o600 });
    await fs.rename(tmp, file);
  };
  const readOwnBindings = async () => {
    const own = await read(ownBinding).catch(() => null);
    if (
      !own ||
      !same(own.workspace, workspace) ||
      !Array.isArray(own.sessions) ||
      own.sessions.length > 128
    )
      return;
    for (const id of own.sessions) {
      if (typeof id !== "string" || !SESSION.test(id)) return;
      if (!sessions.includes(id)) sessions.push(id);
    }
  };
  let stopped = false,
    active = false,
    lastCheck = 0,
    state = "starting",
    lastSessions = "";
  // Native ids this receiver started and confirmed by the client's actual
  // hook callback. Only those may explain a busy window while we move to
  // another idle bound task.
  const woken = new Map();

  const local = () => {
    const roots = v.workspace.workspaceFolders;
    return (
      !stopped &&
      !v.env.remoteName &&
      v.env.uriScheme === "trae-cn" &&
      v.workspace.isTrusted &&
      roots?.length === 1 &&
      roots[0].uri.scheme === "file" &&
      same(roots[0].uri.fsPath, workspace)
    );
  };
  const hasSelection = () =>
    v.window.activeTextEditor?.selections?.some((s) => !s.isEmpty) === true;
  const clean = () => {
    const dirtyText = v.workspace.textDocuments?.some((d) => d.isDirty);
    const dirtyNotebook = v.workspace.notebookDocuments?.some(
      (d) => d.isDirty,
    );
    const dirtyTab = v.window.tabGroups?.all?.some((group) =>
      group.tabs?.some((tab) => tab.isDirty),
    );
    return (
      !dirtyText &&
      !dirtyNotebook &&
      !dirtyTab &&
      !v.debug?.activeDebugSession &&
      !(v.tasks?.taskExecutions?.length)
    );
  };
  const accessible = () =>
    local() && !v.window.state.focused && !hasSelection() && clean();

  const stamp = randomUUID().replaceAll("-", "");
  const presence = path.join(
    channel,
    "observers",
    "trae-cn@" + process.pid + "-" + stamp.slice(0, 12) + ".json",
  );
  const say = async (status, wakeable = []) => {
    const ordered = [
      ...new Set(wakeable.map(rawId).filter(Boolean)),
    ].sort();
    const text = ordered.join(",");
    if (
      stopped ||
      (state === status && lastSessions === text && Date.now() - lastCheck < 20000)
    )
      return;
    const note = {
      client: "trae-cn",
      pid: process.pid,
      at: Date.now(),
      sessions: ordered,
      status,
    };
    await fs.mkdir(path.dirname(presence), { recursive: true, mode: 0o700 });
    const tmp = presence + "." + stamp + ".tmp";
    await fs.writeFile(tmp, JSON.stringify(note), { mode: 0o600, flag: "wx" });
    await fs.rename(tmp, presence);
    state = status;
    lastSessions = text;
    lastCheck = note.at;
    if (stopped) await fs.unlink(presence).catch(() => {});
  };

  const autoState = async (sessionId) => {
    const native = nativeId(sessionId);
    if (!native) return "unknown";
    let model;
    try {
      model = await call("chat.localThread.readSelection", {
        threadId: native,
        connectionId: "agent-hud",
        deadline: Date.now() + 5000,
      });
    } catch {
      return "unknown";
    }
    const modes = Object.values(model?.data?.models ?? {});
    if (model?.code !== 0 || model.data.threadId !== native || !modes.length)
      return "unknown";
    return modes.every((m) => m.mode === "auto" && !m.fallback)
      ? "auto"
      : "wrong";
  };
  const autoOf = async (sessionId) => (await autoState(sessionId)) === "auto";
  const statusOf = (sessionId) =>
    call("chat.getSessionRunningStatus", { sessionId: nativeId(sessionId) });

  // A start needs a genuinely available window: background, clean, same
  // project, not the Agent window, no busy/stranger task, idle window. Bound
  // terminals are not a refusal by themselves; only active debug/tasks are.
  const startWindow = async (extraNative = null) => {
    if (!accessible()) return false;
    if ((await call("isAgentWindow")) !== false) return false;
    const window = await call("chat.getWindowTaskState");
    if (window?.idle !== true) return false;
    const current = await call("chat.getCurrentSessionId");
    if (
      current &&
      !sessions.some((sessionId) => nativeId(sessionId) === current) &&
      current !== extraNative
    )
      return false;
    for (const sessionId of sessions) {
      if ((await statusOf(sessionId)) !== "WaitingInput") return false;
    }
    return true;
  };

  // A transiently busy window or a not-yet-ready selection resets the
  // consecutive count and keeps waiting until the window elapses. A hard
  // mismatch (focus/selection/project/access or an explicit non-Auto model)
  // is refused immediately; the probe is never sent again.
  const stableNew = async (sessionId) => {
    const native = nativeId(sessionId);
    if (!native) return false;
    const deadline = Date.now() + STABLE_WINDOW_MS;
    let consecutive = 0;
    while (Date.now() < deadline) {
      if (stopped) return false;
      if (!accessible()) return false;
      if ((await call("isAgentWindow")) !== false) return false;
      const current = await call("chat.getCurrentSessionId");
      if (typeof current === "string" && current !== native) return false;
      const selection = await autoState(sessionId);
      if (selection === "wrong") return false;
      const window = await call("chat.getWindowTaskState");
      const status = await statusOf(sessionId);
      if (
        current === native &&
        selection === "auto" &&
        window?.idle === true &&
        status === "WaitingInput"
      ) {
        consecutive += 1;
        if (consecutive >= STABLE_SAMPLES) return !stopped;
      } else {
        consecutive = 0;
      }
      if (Date.now() + STABLE_POLL_MS > deadline) break;
      await wait(STABLE_POLL_MS);
    }
    return false;
  };

  const publishCapability = async () => {
    if (!allowStart || !(await startWindow())) return;
    await writeJson(capability, {
      version: 1,
      client: "trae-cn",
      allowStart: true,
      workspace,
      sessions,
      at: Date.now(),
    });
  };

  // A probe ticket is blocked before inference by the real hook. Its result
  // file proves that callback ran; no unknown id is read from this result.
  const probe = async (fields, guard) => {
    if (guard) await guard();
    await fs.mkdir(folder, { recursive: true, mode: 0o700 });
    const nonce = randomUUID().replaceAll("-", "");
    const ticket = path.join(folder, nonce);
    await writeJson(ticket + ".json", {
      at: Date.now(),
      sessionId: sessions[0],
      workspace,
      probe: true,
      ...fields,
    });
    try {
      if (guard) await guard();
      await v.commands.executeCommand("workbench.action.chat.icube.open", {
        keepOpen: true,
        query: "Agent HUD wake " + nonce,
      });
      for (let i = 0; i < 80; i++) {
        if (stopped) throw new Error("disposed");
        const result = await read(ticket + ".result").catch(() => null);
        if (result) return result;
        await wait(250);
      }
      throw new Error("hook probe timed out");
    } finally {
      await fs.unlink(ticket + ".json").catch(() => {});
      await fs.unlink(ticket + ".used").catch(() => {});
      await fs.unlink(ticket + ".result").catch(() => {});
    }
  };

  const createAndRegister = async (request) => {
    let native = null;
    try {
    if (!(await startWindow()))
      throw new Error("window changed before native create");
    const started = await call("chat.newSessionWithModel");
    if (started?.success !== true) throw new Error("native create was not accepted");
    let selected = await call("chat.getCurrentSessionId");
    for (let i = 0; selected && i < 5; i++) {
      await wait(200);
      selected = await call("chat.getCurrentSessionId");
    }
    if (selected) throw new Error("new empty task was not selected");
    const first = await probe({}, async () => {
      if (!(await startWindow()))
        throw new Error("window changed before create probe");
      if (await call("chat.getCurrentSessionId"))
        throw new Error("selection changed before create probe");
    });
    if (first.project !== true || first.session !== false)
      throw new Error("probe did not prove a different task in this project");
    for (let i = 0; i < 20; i++) {
      native = await call("chat.getCurrentSessionId");
      if (typeof native === "string" && valid(native)) break;
      native = null;
      await wait(200);
    }
    if (!native) throw new Error("native id was not available");
    const sessionId = "trae-cn:" + native;
    if (sessions.includes(sessionId))
      throw new Error("native create did not yield a new task");
    if (!(await stableNew(sessionId)))
      throw new Error("new task is not stable Auto WaitingInput");
    const registered = await probe(
      {
        register: true,
        expectedSessionId: sessionId,
      },
      async () => {
        if (!(await startWindow(native)))
          throw new Error("window changed before register probe");
        if ((await call("chat.getCurrentSessionId")) !== native)
          throw new Error("selection changed before register probe");
        if (!(await autoOf(sessionId)) || (await statusOf(sessionId)) !== "WaitingInput")
          throw new Error("new task changed before register probe");
      },
    );
    if (
      registered.project !== true ||
      registered.registered !== true ||
      registered.sessionId !== sessionId
    )
      throw new Error("new task registration was not confirmed");
    if (!(await stableNew(sessionId)))
      throw new Error("registered task did not stay Auto WaitingInput");
    const next = [...sessions, sessionId];
    await writeJson(ownBinding, {
      workspace,
      sessions: next,
      allowStart,
      at: Date.now(),
      requestId: request.requestId,
    });
    sessions.push(sessionId);
    await publishCapability();
    // Make the newly registered task visible to HUD's delivery readiness
    // check before the result lets HUD write its ordinary first envelope.
    await say("ready", [sessionId]);
    return {
      version: 1,
      requestId: request.requestId,
      ok: true,
      workspace,
      sessionId,
      auto: true,
      at: Date.now(),
    };
    } catch (e) {
      // The caller may recover only from the exact native id this create
      // produced, and only while it is not yet part of the own binding.
      if (
        native &&
        e &&
        typeof e === "object" &&
        !sessions.includes("trae-cn:" + native)
      )
        e.createdNative = native;
      throw e;
    }
  };

  // At most one create per request, claimed exclusively before the native
  // call. Failures are recorded once and never retried or sent to a guess.
  let recovery = null;
  const tryRecovery = async () => {
    if (!recovery) return;
    const { native, original, at } = recovery;
    const created = "trae-cn:" + native;
    if (
      Date.now() - at > 8000 ||
      !original ||
      !sessions.includes("trae-cn:" + original) ||
      sessions.includes(created)
    ) {
      recovery = null;
      return;
    }
    if (!accessible() || (await call("isAgentWindow")) !== false) return;
    const current = await call("chat.getCurrentSessionId");
    if (current !== native) {
      // Only the exact newly created task may be left by recovery. Anything
      // else selected (a bound task or a stranger) is never overridden.
      if (typeof current === "string") recovery = null;
      return;
    }
    if ((await statusOf(created)) !== "WaitingInput") return;
    if ((await call("chat.getWindowTaskState"))?.idle !== true) return;
    if ((await statusOf(original)) !== "WaitingInput") return;
    const navigation = await call("chat.localThread.navigate", {
      targetThreadId: original,
      deadline: Date.now() + 7000,
    });
    if (
      !(
        navigation?.navigated === true ||
        navigation?.data?.navigated === true
      )
    )
      return;
    let currentAfter = await call("chat.getCurrentSessionId");
    for (let i = 0; currentAfter !== original && i < 5; i++) {
      await wait(200);
      currentAfter = await call("chat.getCurrentSessionId");
    }
    if (currentAfter === original) recovery = null;
  };
  const handleStart = async () => {
    if (!allowStart || !sessions.length || !(await startWindow())) return;
    // Creation switches the IDE's selection. Never do that while a task this
    // receiver does not own is selected; only empty or explicitly bound is OK.
    const selected = await call("chat.getCurrentSessionId");
    if (
      selected &&
      !sessions.some((sessionId) => nativeId(sessionId) === selected)
    )
      return;
    const requests = path.join(startRoot, "requests");
    const names = (await fs.readdir(requests).catch(() => []))
      .filter((name) => /^[a-zA-Z0-9-]{1,80}\.json$/.test(name))
      .sort();
    for (const name of names) {
      const requestId = name.slice(0, -5);
      const resultFile = path.join(startRoot, "results", requestId + ".json");
      if (await exists(resultFile)) continue;
      const request = await read(path.join(requests, name)).catch(() => null);
      const now = Date.now();
      if (
        !request ||
        request.requestId !== requestId ||
        !same(request.workspace, workspace) ||
        !Number.isSafeInteger(request.at) ||
        request.at > now + 1000 ||
        now - request.at > 60000
      )
        continue;
      const claim = path.join(startRoot, "claims", requestId + ".json");
      await fs.mkdir(path.dirname(claim), { recursive: true, mode: 0o700 });
      try {
        await fs.writeFile(claim, JSON.stringify({ owner, at: now }), {
          flag: "wx",
          mode: 0o600,
        });
      } catch (e) {
        if (e.code === "EEXIST") continue;
        throw e;
      }
      if (await exists(resultFile)) return;
      if (!(await startWindow())) return;
      let result;
      try {
        result = await createAndRegister(request);
      } catch (e) {
        const why = String(e?.message || "start failed").slice(0, 300);
        if (
          !recovery &&
          e?.createdNative &&
          sessions.length &&
          !sessions.includes("trae-cn:" + e.createdNative)
        )
          recovery = {
            native: e.createdNative,
            original: nativeId(sessions[0]),
            at: Date.now(),
          };
        result = {
          version: 1,
          requestId,
          ok: false,
          workspace,
          reason: why,
          at: Date.now(),
        };
      }
      await writeJson(resultFile, result);
      return;
    }
  };

  // A survey never navigates. It enumerates every bound task and lists the
  // ones that are Background-ready, Auto, WaitingInput and therefore wakeable.
  // A busy window is acceptable only when every non-idle bound task is one
  // this receiver has actually woken (and an optional window count agrees).
  const survey = async () => {
    if (!local()) return { status: "foreground", wakeable: [], selected: null };
    if (v.window.state.focused || hasSelection())
      return { status: "foreground", wakeable: [], selected: null };
    if (!clean()) return { status: "unsaved", wakeable: [], selected: null };
    if ((await call("isAgentWindow")) !== false)
      return { status: "unsupported", wakeable: [], selected: null };
    const current = await call("chat.getCurrentSessionId");
    const selected = typeof current === "string" && current ? current : null;
    if (
      selected &&
      !sessions.some((sessionId) => nativeId(sessionId) === selected)
    )
      return { status: "stranger", wakeable: [], selected };
    const statuses = {};
    for (const sessionId of sessions)
      statuses[sessionId] = await statusOf(sessionId);
    for (const [sessionId, entry] of [...woken]) {
      entry.hook = await hookState(sessionId, entry.startedAt);
      if (entry.hook === "finished") {
        woken.delete(sessionId);
        continue;
      }
      // V2's status command always says WaitingInput, so a fresh hook
      // observation is the credential that keeps our running task busy. It
      // must not be erased because the window is still busy for another task.
      if (entry.hook === "running") {
        entry.seenBusy = true;
        continue;
      }
      if (statuses[sessionId] !== "WaitingInput") entry.seenBusy = true;
      else if (entry.seenBusy || Date.now() - entry.at >= WOKEN_GRACE_MS)
        woken.delete(sessionId);
    }
    const busy = (sessionId) =>
      woken.get(sessionId)?.hook === "running" ||
      statuses[sessionId] !== "WaitingInput";
    const unknownBusy = sessions.filter(
      (sessionId) => busy(sessionId) && !woken.has(sessionId),
    );
    const knownBusy = sessions.filter(
      (sessionId) => busy(sessionId) && woken.has(sessionId),
    );
    if (unknownBusy.length)
      return { status: "busy", wakeable: [], selected };
    const window = await call("chat.getWindowTaskState");
    const idle = window?.idle === true;
    if (!idle) {
      if (!knownBusy.length) return { status: "busy", wakeable: [], selected };
      const counts = [
        "runningTaskCount",
        "busyCount",
        "activeTaskCount",
        "runningCount",
        "taskCount",
      ]
        .map((key) => window?.[key])
        .filter((n) => typeof n === "number" && Number.isFinite(n));
      if (counts.some((count) => count > knownBusy.length))
        return { status: "busy", wakeable: [], selected };
    }
    const wakeable = [];
    for (const sessionId of sessions) {
      if (
        statuses[sessionId] === "WaitingInput" &&
        woken.get(sessionId)?.hook !== "running" &&
        (await autoOf(sessionId))
      )
        wakeable.push(sessionId);
    }
    return { status: "ready", wakeable, statuses, selected };
  };

  const check = async () => {
    const status = await survey();
    if (status.status !== "ready") return status.status;
    return status.wakeable.length ? "ready" : "busy";
  };

  const step = async () => {
    if (active || stopped) return;
    active = true;
    try {
      await readOwnBindings();
      await tryRecovery();
      await publishCapability();
      await handleStart();
      const first = await survey();
      if (first.status !== "ready") {
        await say(first.status, []);
        return;
      }
      await say("ready", first.wakeable);
      // Only tasks with a real queued envelope are acted on: no navigation or
      // switching while idle, and no prompt is ever read into the client.
      const pending = [];
      for (const sessionId of first.wakeable) {
        const box = boxOf(sessionId);
        const item = await next(box, sessionId, Date.now());
        if (item) pending.push({ sessionId, box, item });
      }
      if (!pending.length) return;
      const chosen =
        pending.find(
          (entry) => nativeId(entry.sessionId) === first.selected,
        ) || pending[0];
      const target = chosen.sessionId;
      const native = nativeId(target);
      const box = chosen.box;
      if (first.selected !== native) {
        const navigation = await call("chat.localThread.navigate", {
          targetThreadId: native,
          deadline: Date.now() + 7000,
        });
        if (
          !(
            navigation?.navigated === true ||
            navigation?.data?.navigated === true
          )
        ) {
          await say("navigate-failed");
          return;
        }
        let current = await call("chat.getCurrentSessionId");
        for (let i = 0; current !== native && i < 5; i++) {
          await wait(200);
          current = await call("chat.getCurrentSessionId");
        }
        if (current !== native) {
          await say("not-selected");
          return;
        }
      }
      const ready = await survey();
      if (
        ready.status !== "ready" ||
        !ready.wakeable.includes(target) ||
        ready.selected !== native
      ) {
        await say(
          ready.status === "ready" ? "not-selected" : ready.status,
          ready.wakeable,
        );
        return;
      }
      const base = path.join(box, chosen.item.id);
      // Never resend an uncertain submission. A normal Stop can still take
      // the message. Only HUD owns the .claim and the delivery receipt.
      if (await exists(base + ".wake")) {
        await say("awaiting-hook", ready.wakeable);
        return;
      }
      await fs.mkdir(folder, { recursive: true, mode: 0o700 });
      const nonce = randomUUID().replaceAll("-", "");
      const ticket = path.join(folder, nonce);
      const record = {
        at: Date.now(),
        sessionId: target,
        workspace,
        requestId: chosen.item.id,
      };
      await fs.writeFile(ticket + ".json", JSON.stringify(record), {
        flag: "wx",
        mode: 0o600,
      });
      let owned = false,
        submitted = false;
      try {
        await fs.writeFile(base + ".wake", "", { flag: "wx", mode: 0o600 });
        owned = true;
        // The checks above cross the extension host. A normal Stop may have
        // claimed the envelope, or the window may have changed in the meantime.
        const finalReady = await survey();
        if (
          finalReady.status !== "ready" ||
          !finalReady.wakeable.includes(target) ||
          finalReady.selected !== native ||
          !accessible()
        ) {
          await say(
            finalReady.status === "ready" ? "not-selected" : finalReady.status,
            finalReady.wakeable,
          );
          return;
        }
        if ((await call("isAgentWindow")) !== false) {
          await say("unsupported");
          return;
        }
        const pendingNow = await next(box, target, Date.now());
        if (
          pendingNow?.id !== chosen.item.id ||
          Date.now() >= pendingNow.expiresAt ||
          Date.now() - record.at >= 30000
        ) {
          await say("changed");
          return;
        }
        // The generic nonblocking command addresses the legacy session store
        // even when TRAE uses Chat V2. Only the IDE routes Side AI Chat to
        // its active task. The HUD hook validates the actual destination.
        submitted = true;
        await v.commands.executeCommand("workbench.action.chat.icube.open", {
          keepOpen: true,
          query: "Agent HUD wake " + nonce,
        });
        await say("submitted", finalReady.wakeable);
        for (let i = 0; !stopped && i < 60; i++) {
          const value = await read(base + ".json").catch(() => null);
          if (value?.startedAt) {
            // The real hook took the envelope; mark this task as one we woke.
            // Do not wait for its completion: another idle bound task may now
            // be navigated to and woken independently.
            woken.set(target, {
              seenBusy: false,
              at: Date.now(),
              requestId: chosen.item.id,
              startedAt: Number.isFinite(value.startedAt)
                ? value.startedAt
                : null,
            });
            await say("hook-started", finalReady.wakeable);
            return;
          }
          if (!value || value.cancelledAt || value.expiredAt || value.refused)
            return;
          await wait(500);
        }
      } finally {
        // Release only our own unsubmitted attempt. An ambiguous send
        // must never be retried by this receiver or a competing window.
        if (owned && !submitted)
          await fs.unlink(base + ".wake").catch(() => {});
        await fs.unlink(ticket + ".json").catch(() => {});
        await fs.unlink(ticket + ".used").catch(() => {});
      }
    } catch {
      await say("unavailable").catch(() => {});
    } finally {
      active = false;
    }
  };
  return {
    local,
    check,
    survey,
    step,
    async dispose() {
      stopped = true;
      await fs.unlink(presence).catch(() => {});
      await fs.unlink(capability).catch(() => {});
    },
  };
}

exports.activate = async (context) => {
  const v = require("vscode");
  if (
    process.platform !== "win32" ||
    v.env.remoteName ||
    v.env.uriScheme !== "trae-cn" ||
    !v.workspace.isTrusted
  )
    return;
  const channel = path.join(
    require("node:os").homedir(),
    ".agenthud",
    "data",
    "hook-channel",
  );
  const binding = await read(path.join(__dirname, "binding.json")).catch(
    () => null,
  );
  const r = receiver(v, channel, binding);
  if (
    !r?.local() ||
    (await v.commands.executeCommand("icube.isAgentWindow")) !== false
  )
    return;
  const timer = setInterval(r.step, 1800);
  context.subscriptions.push({
    dispose() {
      clearInterval(timer);
      void r.dispose();
    },
  });
  void r.step();
};
exports.receiver = receiver;
exports.next = next;
exports.parseBindings = parseBindings;
