// A local connector may serve several chats. Never route by the frontmost
// Gemini window or let one chat enumerate another chat's outbox.
import { randomUUID } from "node:crypto";
import type { HostTool } from "./host-tools.ts";
import { guarded } from "./reply.ts";
import * as z from "zod/v4";

// The client supplies no conversation metadata. A short excerpt lets the Mac
// check the native Task. The agent cannot supply a recipient for its own reply.
const task_hint = z
  .string()
  .trim()
  .min(4)
  .max(96)
  .optional()
  .describe(
    "Copy a distinctive exact phrase from the latest user request in this Task (prefer its unique reference code). Do not invent it or include secrets. Used locally only.",
  );
const list = z.object({ client: z.string().min(1) }).strict();
const send = z
  .object({ task_hint, to: z.string().min(1), text: z.string().min(1) })
  .strict();
const start = z
  .object({ task_hint, client: z.string().min(1), text: z.string().min(1) })
  .strict();

function schema(tool: HostTool) {
  const props = tool.inputSchema.properties as
    Record<string, unknown> | undefined;
  const reply = props?.require_reply
    ? { require_reply: z.boolean().optional() }
    : {};
  switch (tool.name) {
    case "list_sessions":
      return list;
    case "send_message":
      return send.extend(reply);
    case "start_session":
      return start.extend(reply);
  }
}

export function geminiTools(tools: HostTool[]): HostTool[] {
  return tools.flatMap((tool) => {
    const model = schema(tool);
    if (!model) return [];
    const description = {
      list_sessions:
        "List reachable sessions for one agent by client id, e.g. antigravity. Use the exact id with send_message.",
      send_message:
        "Send text once to an existing Agent HUD session by exact id. Never retry uncertain delivery.",
      start_session:
        "Start a new independent agent session with text. Supported clients: " +
        (
          (tool.inputSchema.properties as { client?: { enum?: string[] } })
            ?.client?.enum ?? []
        )
          .filter((c) => c !== "gemini")
          .join(", "),
    }[tool.name];
    if (!description) return [];
    const inputSchema = z.toJSONSchema(model, { target: "draft-7" });
    return [
      {
        ...tool,
        inputSchema,
        description:
          description +
          ("require_reply" in model.shape
            ? " Set require_reply to request a reply. Agent HUD will send it into this Task as a new turn. Do not poll or resend."
            : ""),
      },
    ];
  });
}

export function geminiCall(
  tool: HostTool,
  input: Record<string, unknown>,
  timeout: number,
) {
  const args = schema(tool)?.parse(input) as Record<string, unknown>;
  const { task_hint, ...outgoing } = args;
  if (args.client === "gemini" || String(args.to).startsWith("gemini:"))
    throw new Error("Choose a different agent.");
  const name = tool.name;
  // Gemini caches the original tool schema across reconnects. In that case
  // require the outgoing text prefix to occur verbatim in the Task request.
  const hint =
    task_hint ??
    Array.from(String(args.text ?? "").trim())
      .slice(0, 96)
      .join("");
  const params =
    name === "list_sessions"
      ? { client: args.client, deliverable: true }
      : name === "start_session"
        ? { ...outgoing, folder: "" }
        : outgoing;
  return guarded<Record<string, unknown>>(
    "host_tool",
    {
      name,
      arguments: params,
      ...(tool.readOnly ? {} : { geminiTaskHint: hint }),
      ...(tool.readOnly ? {} : { call: randomUUID() }),
    },
    (result) => {
      if (name === "list_sessions" && Array.isArray(result.sessions)) {
        return {
          sessions: result.sessions
            .filter(
              (s) =>
                s.client === args.client && s.delivery?.status === "available",
            )
            .map(({ id, title, state }) => ({ id, title, state })),
        };
      }
      return result;
    },
    tool.readOnly ? undefined : timeout,
  );
}
