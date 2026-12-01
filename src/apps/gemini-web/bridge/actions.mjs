// What Gemini may ask of Agent HUD: an object it writes alone in a code block, `{"agent_hud": "<tool>", ...arguments}`,
// read into one of Agent HUD's agent message tools with only the arguments that tool takes (its schema refuses others).
const CLIENTS = ["claude", "codex", "antigravity", "deepseek"];

const kinds = {
  client: (value) => typeof value === "string" && CLIENTS.includes(value),
  id: (value) =>
    typeof value === "string" && /^[A-Za-z0-9:._-]{1,200}$/.test(value),
  text: (value) =>
    typeof value === "string" &&
    value.trim().length > 0 &&
    value.length <= 100_000,
  delivery: (value) => value === "queue" || value === "steer",
  folder: (value) =>
    typeof value === "string" &&
    value.length <= 1024 &&
    !/[\0\r\n]/.test(value),
  name: (value) =>
    typeof value === "string" && value.length > 0 && value.length <= 200,
  flag: (value) => typeof value === "boolean",
};

/** The tools Gemini may call, whether each writes (and so waits for the person), and what each takes. */
export const TOOLS = {
  list_sessions: { writes: false, fields: {} },
  list_models: { writes: false, fields: { client: "client" } },
  send_message: {
    writes: true,
    fields: {
      to: "id",
      text: "text",
      reply_to: "id",
      delivery: "delivery",
      model: "name",
      require_reply: "flag",
    },
    required: ["text"],
  },
  start_session: {
    writes: true,
    fields: {
      client: "client",
      folder: "folder",
      text: "text",
      model: "name",
      reasoningEffort: "name",
    },
    required: ["client", "text"],
  },
};

/** `value` as a call: `{ tool, args, writes, ignored }`; throws with the reason when it is none. */
export function action(value) {
  if (!value || typeof value !== "object" || Array.isArray(value))
    throw new Error("The action is not an object");
  const tool = value.agent_hud;
  const spec = Object.hasOwn(TOOLS, tool) ? TOOLS[tool] : undefined;
  if (!spec) throw new Error("Unknown action: " + String(tool));
  const args = {};
  const ignored = [];
  for (const [key, raw] of Object.entries(value)) {
    if (key === "agent_hud") continue;
    const kind = Object.hasOwn(spec.fields, key) ? spec.fields[key] : undefined;
    if (!kind) {
      ignored.push(key);
      continue;
    }
    if (raw === null || raw === undefined) continue;
    if (!kinds[kind](raw))
      throw new Error("The action's " + key + " is not valid");
    args[key] = raw;
  }
  for (const key of spec.required ?? []) {
    if (!(key in args)) throw new Error("The action needs " + key);
  }
  if (tool === "send_message" && !args.to && !args.reply_to)
    throw new Error("send_message needs to or reply_to");
  return { tool, args, writes: spec.writes, ignored };
}

/** The action a code block holds: undefined for other code, `{ error }` for an action that cannot be read. */
export function fromCode(text) {
  const trimmed = typeof text === "string" ? text.trim() : "";
  if (!trimmed.startsWith("{") || !trimmed.includes('"agent_hud"'))
    return undefined;
  let value;
  try {
    value = JSON.parse(trimmed);
  } catch {
    return { error: "The action is not valid JSON" };
  }
  try {
    return action(value);
  } catch (error) {
    return { error: error.message };
  }
}
