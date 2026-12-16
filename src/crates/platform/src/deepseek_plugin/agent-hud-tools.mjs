// A part of Agent HUD's plugin for DeepSeek Harness: whether Agent HUD's MCP
// tools (the HUD tools) are loaded in this host. Like agent-hud-inbox.mjs it
// is not a module of its own: everything it uses comes from its caller in
// agent-hud.mjs.
//
// Harness checks a plugin's dsh peers against its own version before it
// loads it, and turns off an entry that does not match: in memory only, with
// one line on stderr. A profile's own @deepseek-ai/dsh-mcp-client (in
// <profile>/node_modules) loads before the copy Harness ships and pins its
// dsh peers to its own version, so after a Harness update every MCP server it
// serves goes quiet, Agent HUD's included. The host's check-in says how the
// tools stand (`hudTools`), and each session's whether the session has them,
// so the app can say why a session takes messages but can't reply.
//
// What there is to read differs between Harness versions, so every lookup is
// checked and caught:
// - `loader`: the entry that serves the tools, whether it is turned off
//   (`disabled`), and its fiber's state (2 active, 3 failed) and error;
// - `profileContext`: the profile's name and folder, and the running
//   Harness's package.json (`installAnchor`), whose version is Harness's;
// - `pluginPackages.packageOf`: which dsh-mcp-client the entry loads, from
//   where, and the dsh versions it asks for;
// - `tools`: the tools named mcp__agent-hud__… (`getAll` from 0.3,
//   `schemas` in 0.2), and whether a session sees one (`get`).

/** The entry's server name and plugin, as Agent HUD writes them. */
const HUD_TOOLS_SERVER = "agent-hud";
const HUD_TOOLS_CLIENT = "@deepseek-ai/dsh-mcp-client";
/** An entry that loads but shows no tool is given this long. */
const HUD_TOOLS_GRACE_MS = 20_000;
/** How long what a session sees holds before it is looked at again. */
const HUD_TOOLS_SESSION_MS = 30_000;

/** How the HUD tools stand in this host (`host`), and in a session (`session`). */
function hudTools({ fs, path, service, now, prefix, grace = HUD_TOOLS_GRACE_MS }) {
  const caught = (read) => {
    try {
      return read();
    } catch {
      return undefined;
    }
  };
  // The tool names the host lists; undefined until a listing was read.
  let names;
  let harness;
  const errors = new WeakMap();
  const sessions = new Map();
  // When the entry was first seen as it is now, for the grace.
  let seen = { entry: undefined, fiber: undefined, state: undefined, at: 0 };

  /** The tool names a scope sees under Agent HUD's prefix; undefined when nothing tells. */
  const listed = (scope) => {
    const tools = service("tools");
    const all =
      typeof tools?.getAll === "function"
        ? caught(() => tools.getAll(scope))
        : typeof tools?.schemas === "function"
          ? caught(() => tools.schemas(scope))
          : undefined;
    if (!Array.isArray(all)) return undefined;
    return all
      .map((tool) => tool?.name)
      .filter((name) => typeof name === "string" && name.startsWith(prefix));
  };
  /** The loader entry that serves the tools: null when there is none, undefined when nothing tells. */
  const entry = () => {
    const loader = service("loader");
    if (typeof loader?.entries !== "function") return undefined;
    for (const one of loader.entries()) {
      const options = one?.options;
      if (options?.name !== HUD_TOOLS_CLIENT || options.group) continue;
      if (options.id === HUD_TOOLS_SERVER || options.config?.serverName === HUD_TOOLS_SERVER)
        return one;
    }
    return null;
  };
  /** The running Harness's version, from its own package.json. */
  const harnessVersion = (profile) => {
    if (harness !== undefined) return harness;
    const anchor = profile?.installAnchor;
    if (typeof anchor !== "string") return undefined;
    const version = caught(() => JSON.parse(fs.readFileSync(anchor, "utf8")).version);
    if (typeof version === "string") harness = version;
    return harness;
  };
  const within = (dir, folder) => {
    const relative = path.relative(folder, dir);
    return relative === "" || (!relative.startsWith("..") && !path.isAbsolute(relative));
  };
  const real = (dir) => caught(() => fs.realpathSync(dir)) ?? dir;
  /** Whether `dir` is in `folder`, as written or once links are followed. */
  const inside = (dir, folder) => within(dir, folder) || within(real(dir), real(folder));
  /** The dsh-mcp-client the entry loads: its version, whether it is the profile's own, and the dsh versions it asks for. */
  const client = (found, profile) => {
    const base = found?.parent?.tree?.ctx?.baseUrl;
    const packages = service("pluginPackages");
    if (base === undefined || typeof packages?.packageOf !== "function") return undefined;
    const pkg = caught(() => packages.packageOf(HUD_TOOLS_CLIENT, base));
    if (typeof pkg?.dir !== "string") return undefined;
    const manifest = pkg.manifest ?? {};
    // An own engines.dsh decides alone; otherwise each dsh peer must match.
    const asked =
      typeof manifest.engines?.dsh === "string"
        ? [manifest.engines.dsh]
        : Object.entries(manifest.peerDependencies ?? {})
            .filter(([name]) => name === "@deepseek-ai/dsh" || name.startsWith("@deepseek-ai/dsh-"))
            .map(([, range]) => String(range));
    return {
      ...(typeof pkg.version === "string" ? { version: pkg.version } : {}),
      own: typeof profile?.dir === "string" && inside(pkg.dir, profile.dir),
      peers: [...new Set(asked)].sort(),
    };
  };
  /** A failed fiber's error, read once: Harness keeps it for whoever waits. */
  const failure = (fiber) => {
    if (!errors.has(fiber)) {
      errors.set(fiber, undefined);
      Promise.resolve()
        .then(() => fiber.await())
        .then(
          () => {},
          (error) => errors.set(fiber, String(error?.message ?? error).slice(0, 1000)),
        );
    }
    return errors.get(fiber);
  };
  /** How long the entry has stood as it does now. */
  const standing = (found, fiber, state) => {
    if (seen.entry !== found || seen.fiber !== fiber || seen.state !== state)
      seen = { entry: found, fiber, state, at: now() };
    return now() - seen.at;
  };
  /** The entry's state; undefined when nothing tells it. */
  const state = (found) => {
    if (names?.length > 0) return { state: "ready" };
    if (found === null) return names === undefined ? undefined : { state: "missing" };
    if (found.disabled === true) return { state: "off" };
    const fiber = found.fiber;
    const fiberState = fiber?.state;
    if (fiberState === 3) {
      const error = failure(fiber);
      return { state: "failed", ...(error ? { error } : {}) };
    }
    const long = standing(found, fiber, fiberState) >= grace;
    // Active, with no tool: its server never connected. No fiber at all
    // once the import was given its time: the module did not load.
    if (fiberState === 2) {
      if (names === undefined) return undefined;
      return { state: long ? "no-tools" : "loading" };
    }
    if (fiber === undefined && found._initTask === undefined && long) return { state: "failed" };
    return { state: "loading" };
  };

  return {
    /** Reads the tool names again: once per round of check-ins. */
    look() {
      const found = listed(undefined);
      if (found !== undefined) names = found;
    },
    /** The host's record: undefined when nothing here tells. */
    host() {
      const found = caught(entry);
      if (!(names?.length > 0) && found === undefined) return undefined;
      const record = state(found ?? null);
      if (record === undefined) return undefined;
      const profile = caught(() => service("profileContext"));
      const version = harnessVersion(profile);
      const served = found ? caught(() => client(found, profile)) : undefined;
      return {
        ...record,
        ...(typeof profile?.name === "string" ? { profile: profile.name } : {}),
        ...(version === undefined ? {} : { harness: version }),
        ...(served === undefined ? {} : { client: served }),
      };
    },
    /** Whether `agent` sees one of the tools; undefined when nothing tells. */
    session(agent) {
      const id = agent?.id;
      const kept = sessions.get(id);
      const key = (names ?? []).join("\n");
      if (kept && kept.key === key && now() - kept.at < HUD_TOOLS_SESSION_MS) return kept.has;
      const tools = service("tools");
      const sees = (name) => caught(() => tools?.get?.(name, agent)) !== undefined;
      // The host's names first; then the session's own listing, for tools
      // only its scope has.
      let has = (names ?? []).some(sees) || undefined;
      if (has === undefined) {
        const own = listed(agent);
        has = own === undefined ? (names === undefined ? undefined : false) : own.length > 0;
      }
      sessions.set(id, { key, at: now(), has });
      if (sessions.size > 500) sessions.delete(sessions.keys().next().value);
      return has;
    },
    /** Forgets a session that ended. */
    forget(id) {
      sessions.delete(id);
    },
  };
}
