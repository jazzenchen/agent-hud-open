import type { Approval } from "@agent-hud/protocol";

/** The names a tool's input gives the command it would run, across the
 * agents (Claude Code and Codex "command", Antigravity "CommandLine"). */
const COMMAND_KEYS = ["command", "CommandLine", "commandLine", "cmd", "script"];

/** The command in a tool's input, where the input is a JSON object that
 * names one; a command given as its words is joined by spaces. */
export function commandOf(input: string): string | null {
  const text = input.trim();
  if (!text.startsWith("{")) return null;
  let fields: unknown;
  try {
    fields = JSON.parse(text);
  } catch {
    return null;
  }
  if (!fields || typeof fields !== "object") return null;
  for (const key of COMMAND_KEYS) {
    const value = (fields as Record<string, unknown>)[key];
    if (typeof value === "string" && value.trim()) return value;
    if (
      Array.isArray(value) &&
      value.length &&
      value.every((word) => typeof word === "string")
    )
      return value.join(" ");
  }
  return null;
}

/** What a request asks to do, as its card says it: the detail its agent
 * gave; else the command alone, where its input is the tool's fields as
 * data; else its input as it is. */
export function requestText(
  request: Pick<Approval, "detail" | "input">,
): string | undefined {
  if (request.detail) return request.detail;
  if (!request.input) return undefined;
  return commandOf(request.input) ?? request.input;
}
