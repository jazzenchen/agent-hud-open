// The host app's own tools, and the agent session that calls one.
import type { StandardSchemaWithJSON } from "@modelcontextprotocol/server";
import { engine } from "./reply.ts";
import { objectArguments } from "./schemas.ts";

/** A tool the host app adds: its own group, which the app's settings switch on and off. */
export type HostTool = {
  name: string;
  description: string;
  inputSchema: Record<string, unknown>;
  readOnly: boolean;
};
/** The host's groups that are on, or null when the app could not be asked. */
export const askHost = () =>
  engine.request<{ tools?: HostTool[] }>("host_tools").then(
    (found) => found.tools ?? [],
    () => null,
  );

/** A host tool's schema as the host wrote it; the host checks the arguments itself. */
export const hostSchema = (
  schema: Record<string, unknown>,
): StandardSchemaWithJSON<Record<string, unknown>> => ({
  "~standard": {
    version: 1,
    vendor: "agent-hud",
    validate: objectArguments<Record<string, unknown>>,
    jsonSchema: { input: () => schema, output: () => schema },
  },
});
/** The agent session that called, as its client names it and never as an argument the
 * agent writes: Codex and Antigravity in each call's `_meta`, Claude Code and Muse Code in the
 * environment each starts this relay with, personal Muse through its bridge. DeepSeek Harness names neither: it runs one
 * relay per host for all its sessions. For a call no client names, the relay says which
 * process started it (`parent`), and the app finds the session from what Agent HUD's
 * plugin in that Harness host noted. On Windows the app's `--mcp` launcher stays as
 * this relay's parent, so it names the client in AGENTHUD_MCP_PARENT. */
export const launchedBy = (() => {
  const named = Number(process.env.AGENTHUD_MCP_PARENT);
  return Number.isSafeInteger(named) && named > 0 ? named : process.ppid;
})();
const parseTurnMetadata = (
  raw: unknown,
): Record<string, unknown> | undefined => {
  if (typeof raw === "string") {
    try {
      const parsed = JSON.parse(raw);
      return parsed && typeof parsed === "object" && !Array.isArray(parsed)
        ? (parsed as Record<string, unknown>)
        : undefined;
    } catch {
      return undefined;
    }
  }
  return raw && typeof raw === "object" && !Array.isArray(raw)
    ? (raw as Record<string, unknown>)
    : undefined;
};
const firstString = (
  meta: Record<string, unknown> | undefined,
  keys: readonly string[],
): string | undefined => {
  if (!meta) return undefined;
  for (const key of keys) {
    const value = meta[key];
    if (typeof value === "string" && value) return value;
  }
  return undefined;
};
/** The client whose entry started this relay: each entry Agent HUD writes names it
 * after `--mcp`, and the app passes it on in AGENTHUD_MCP_CLIENT. Unset for an entry
 * written before entries named their client, or by hand. */
const startedBy = process.env.AGENTHUD_MCP_CLIENT || undefined;
/** Claude Code's session for a relay Claude Code started. Any app started from a
 * Claude Code session inherits the variable: a DeepSeek Harness app opened from one
 * had every call taken for that Claude Code session's, so another client's relay
 * never reads it. */
const claudeSession = () =>
  startedBy === undefined || startedBy === "claudeCode"
    ? process.env.CLAUDE_CODE_SESSION_ID
    : undefined;
export const caller = (meta: Record<string, unknown> | undefined) => {
  // Muse Code names its session in the environment it starts this relay
  // with; only a relay its own entry started may read it, as with Claude
  // Code's variable above. The session id is qualified the way its
  // transcripts name it.
  if (startedBy === "muse-code") {
    const session = process.env.MUSE_SESSION_ID;
    if (session)
      return {
        client: "muse-code",
        sessionId: session.startsWith("muse-code:")
          ? session
          : `muse-code:${session}`,
        turnId: null,
      };
  }
  // Personal Muse runs no local process: its bridge starts this relay
  // with `--client=muse` and may name the session it speaks for.
  if (startedBy === "muse")
    return {
      client: "muse",
      sessionId: process.env.AGENTHUD_CALLER_SESSION || "muse:xixi",
      turnId: null,
    };
  const turn = parseTurnMetadata(meta?.["x-codex-turn-metadata"]);
  const turnId = typeof turn?.turn_id === "string" ? turn.turn_id : null;
  // Prefer client-qualified keys before generic `threadId`/`thread_id` so
  // another client that happens to set `thread_id` alongside its own key
  // (for example Antigravity) is never misidentified as Codex.
  const explicitCodex =
    (typeof turn?.thread_id === "string" && turn.thread_id
      ? turn.thread_id
      : undefined) ??
    firstString(meta, [
      "openai/threadId",
      "openai/thread_id",
      "codexThreadId",
      "codex_thread_id",
    ]);
  if (explicitCodex)
    return { client: "codex", sessionId: explicitCodex, turnId };
  const cascade = meta?.["antigravity.google/conversation_id"];
  if (typeof cascade === "string" && cascade)
    return { client: "antigravity", sessionId: cascade, turnId: null };
  const session = claudeSession();
  if (session) return { client: "claude", sessionId: session, turnId: null };
  const genericCodex = firstString(meta, ["threadId", "thread_id"]);
  if (genericCodex) return { client: "codex", sessionId: genericCodex, turnId };
  return null;
};
