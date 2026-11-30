// A short context call verifies this turn without using the dispatch text.
import { randomUUID } from "node:crypto";
import type { HostTool } from "./host-tools.ts";

export const MAUSBOT_CONTEXT = "mausbot_context";
const conversationTools = new Set([
  "send_message",
  "start_session",
  "list_sent_messages",
]);
export const mausbotRelay = process.env.AGENTHUD_MCP_CLIENT === "mausbot";
const server = process.env.AGENTHUD_MAUSBOT_SERVER;
const tag = randomUUID().replace(/-/g, "").slice(0, 24);
let claim: unknown;

export const mausbotContextTool: HostTool = {
  name: MAUSBOT_CONTEXT,
  description: `Verify the active MausBot tool turn before dispatching. Call once per new turn with call_ref ${tag}. The user does not need to supply anything.`,
  readOnly: true,
  inputSchema: {
    type: "object",
    properties: { call_ref: { type: "string", enum: [tag] } },
    required: ["call_ref"],
    additionalProperties: false,
  },
};

export function rememberMausBotContext(answer: { claim: unknown }) {
  if (!answer.claim) throw new Error("MausBot context could not be verified");
  claim = answer.claim;
  return { ready: true };
}

const mausbotAllows = (name: string) =>
  !mausbotRelay ||
  conversationTools.has(name) ||
  name === "list_sessions" ||
  name === "list_models";

export function mausbotTools(tools: HostTool[]) {
  const mounted = tools
    .filter(({ name }) => mausbotAllows(name))
    .map(mausbotTool);
  if (mausbotRelay && mounted.some(({ name }) => name === "start_session"))
    mounted.push(mausbotContextTool);
  return mounted;
}

function mausbotTool(tool: HostTool): HostTool {
  if (!mausbotRelay || !conversationTools.has(tool.name)) return tool;
  const schema = tool.inputSchema;
  return {
    ...tool,
    description:
      tool.description +
      " Call the MausBot context tool once in this turn first." +
      (tool.name === "start_session"
        ? " For MausBot, pass an absolute folder when specified. Otherwise HUD uses this conversation's working directory, then the latest project offered by the recipient. An empty folder starts a projectless task."
        : tool.name === "send_message"
          ? " Reuse only a session started by this MausBot conversation for that workspace."
          : ""),
    inputSchema: {
      ...schema,
      properties: {
        ...(schema.properties as Record<string, unknown>),
        ...(tool.name === "start_session"
          ? {
              folder: {
                type: "string",
                description:
                  "Absolute worker directory. If omitted, use this conversation\x27s directory, then the recipient\x27s latest project. Use an empty string for a projectless task.",
              },
            }
          : {}),
        ...(tool.name === "start_session" || tool.name === "send_message"
          ? {
              mausbot_request_id: {
                type: "string",
                description:
                  "Optional stable request ID. Reuse the same ID and arguments when retrying this operation.",
              },
              mausbot_reply: {
                type: "object",
                description:
                  "For explicit delegation by the MausBot chief only. Default: return to your current conversation.",
                properties: {
                  botId: { type: "string" },
                  threadId: { type: "string" },
                },
                required: ["botId", "threadId"],
                additionalProperties: false,
              },
            }
          : {}),
      },
    },
  };
}

export function mausbotCall(name: string, params: Record<string, unknown>) {
  if (!conversationTools.has(name) && name !== MAUSBOT_CONTEXT)
    return { arguments: params, caller: null };
  return {
    arguments: params,
    caller: null,
    mausbot: {
      relayKey: process.env.AGENTHUD_MAUSBOT_RELAY_KEY,
      server,
      tag,
      ...(name === MAUSBOT_CONTEXT ? {} : { claim }),
    },
  };
}
