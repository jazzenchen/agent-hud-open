import { ArrowRight } from "lucide-react";
import type { HeldAction, HeldMessage } from "@agent-hud/protocol";
import { dateFormat } from "@agent-hud/ui/format";
import { useT } from "@agent-hud/ui/format-context";
import { HUDArtwork } from "../HUDArtwork";
import { clientDisplayName } from "../IslandNews";
import { cardColumn } from "../card-column";
import { useGround } from "../ground";
import { alertInk, alertText } from "../tokens";
import { heldReason } from "./held-reason";

import type { HeldEnd } from "./useHeldEnd";

/** Longer words show their start, until the person asks for the rest. */
const SHORT_TEXT = 320;
const SHORT_LINES = 6;

const buttons = [
  "queue",
  "newSession",
  "open",
  "cancel",
] as const satisfies readonly HeldAction[];
const actionLabel = (
  action: (typeof buttons)[number],
  t: ReturnType<typeof useT>,
) => {
  switch (action) {
    case "queue":
      return t("Queue for delivery");
    case "newSession":
      return t("Start new session");
    case "open":
      return t("View session");
    case "cancel":
      return t("Cancel sending");
  }
};

/** The start of long words, or null when they are short enough to show. */
function shortened(text: string): string | null {
  const lines = text.split("\n");
  const start = lines.slice(0, SHORT_LINES).join("\n").slice(0, SHORT_TEXT);
  return start.length < text.length ? `${start.trimEnd()}…` : null;
}

/** When it was sent: the time alone today, with the day before that. */
function sentAt(at: number): string {
  const sent = new Date(at);
  const today = sent.toDateString() === new Date().toDateString();
  return dateFormat(undefined, {
    ...(today ? {} : { month: "short", day: "numeric" }),
    hour: "numeric",
    minute: "2-digit",
  }).format(sent);
}

/** A session's title beside its client, cut short to fit. */
function Title({ title, light }: { title: string; light: boolean }) {
  const ground = useGround(light);
  return (
    <span
      style={{
        flex: "0 1 auto",
        minWidth: 40,
        fontSize: 11,
        color: alertInk(0.55, ground),
        overflow: "hidden",
        textOverflow: "ellipsis",
        whiteSpace: "nowrap",
      }}
    >
      {title}
    </span>
  );
}

function Client({ client, light }: { client: string; light: boolean }) {
  return (
    <span
      style={{
        display: "inline-flex",
        alignItems: "center",
        gap: 5,
        fontSize: 12,
        fontWeight: 500,
        whiteSpace: "nowrap",
      }}
    >
      <HUDArtwork source={client} size={13} light={light} />
      {clientDisplayName(client)}
    </span>
  );
}

function Action({
  label,
  strong,
  off,
  light,
  onClick,
}: {
  label: string;
  strong?: boolean;
  off?: boolean;
  light: boolean;
  onClick: () => void;
}) {
  const ground = useGround(light);
  return (
    <button
      type="button"
      disabled={off}
      onClick={onClick}
      style={{
        border: 0,
        borderRadius: 7,
        padding: "5px 10px",
        fontSize: 11,
        fontWeight: strong ? 600 : 500,
        fontFamily: "inherit",
        cursor: off ? "default" : "pointer",
        opacity: off ? 0.45 : 1,
        background: strong
          ? "rgba(130, 170, 255, 0.18)"
          : light
            ? "rgba(0,0,0,0.05)"
            : "rgba(255,255,255,0.08)",
        color: strong ? alertText("turn", ground) : alertInk(0.8, ground),
      }}
    >
      {label}
    </button>
  );
}

/** One message: when, who to whom, its words, why it waits, and what can be
 * done with it now. */
export function HeldRow({
  message,
  held,
  light,
  handoff,
}: {
  message: HeldMessage;
  held: HeldEnd;
  light: boolean;
  handoff: () => void;
}) {
  const t = useT();
  const ground = useGround(light);
  const { id, from, to, text, code, stage, actions } = message;
  const reason = heldReason(
    code,
    clientDisplayName(to.client),
    t,
    message.waitingFor,
  );
  const hint =
    stage === "queued" || stage === "unsure"
      ? t(
          "Cancel sending stops Agent HUD only. The recipient may still get this message.",
        )
      : null;
  const short = shortened(text);
  const whole = held.whole.includes(id);
  const busy = held.busy === id || stage === "sending" || stage === "starting";
  const asked = held.asked?.id === id;
  const quiet = { fontSize: 11, lineHeight: 1.4, overflowWrap: "anywhere" };
  return (
    <article
      aria-label={t("From {{from}} to {{to}}", {
        from: clientDisplayName(from.client),
        to: clientDisplayName(to.client),
      })}
      style={{
        ...cardColumn(7),
        borderRadius: 10,
        padding: "10px 12px",
        background: light ? "rgba(0,0,0,0.035)" : "rgba(255,255,255,0.05)",
      }}
    >
      <header
        style={{
          display: "flex",
          alignItems: "center",
          flexWrap: "wrap",
          gap: 6,
        }}
      >
        <Client client={from.client} light={light} />
        {from.title && <Title title={from.title} light={light} />}
        <ArrowRight
          size={12}
          strokeWidth={2}
          color={alertInk(0.45, ground)}
          aria-hidden="true"
        />
        <Client client={to.client} light={light} />
        {to.title && <Title title={to.title} light={light} />}
        <time
          dateTime={new Date(message.sentAtMs).toISOString()}
          style={{
            marginLeft: "auto",
            fontSize: 11,
            fontVariantNumeric: "tabular-nums",
            color: alertInk(0.45, ground),
          }}
        >
          {sentAt(message.sentAtMs)}
        </time>
      </header>
      <div
        style={{
          fontSize: 12,
          lineHeight: 1.5,
          whiteSpace: "pre-wrap",
          overflowWrap: "anywhere",
          userSelect: "text",
        }}
      >
        {short && !whole ? short : text}
      </div>
      {short && (
        <button
          type="button"
          aria-expanded={whole}
          onClick={() => held.toggle(id)}
          style={{
            justifySelf: "start",
            border: 0,
            padding: 0,
            background: "transparent",
            fontSize: 11,
            fontFamily: "inherit",
            cursor: "pointer",
            color: alertText("turn", ground),
          }}
        >
          {whole ? t("Show less") : t("Show all")}
        </button>
      )}
      <div
        style={{
          ...quiet,
          overflowWrap: "anywhere",
          color:
            stage === "unsure" || stage === "tooLate"
              ? alertText("warning", ground)
              : alertInk(0.55, ground),
        }}
      >
        {reason}
      </div>
      {hint && (
        <div
          style={{
            ...quiet,
            overflowWrap: "anywhere",
            color: alertInk(0.55, ground),
          }}
        >
          {hint}
        </div>
      )}
      {asked && (
        <div
          role="alert"
          style={{
            ...quiet,
            overflowWrap: "anywhere",
            color: alertText("warning", ground),
          }}
        >
          {held.asked?.action === "newSession"
            ? t(
                "Send this message to a new {{client}} session without the original conversation history?",
                { client: clientDisplayName(to.client) },
              )
            : t("This was sent {{time}}, so it may be out of date.", {
                time: sentAt(message.sentAtMs),
              })}
        </div>
      )}
      {held.failed?.id === id && (
        <div
          role="alert"
          style={{
            ...quiet,
            overflowWrap: "anywhere",
            color: alertText("warning", ground),
          }}
        >
          {held.failed.reason}
        </div>
      )}
      <div style={{ display: "flex", flexWrap: "wrap", gap: 6 }}>
        {busy ? (
          <span style={{ fontSize: 11, color: alertInk(0.55, ground) }}>
            {t("Working…")}
          </span>
        ) : asked ? (
          <>
            <Action
              strong
              label={
                held.asked?.action === "newSession"
                  ? t("Start new session")
                  : t("Send anyway")
              }
              off={Boolean(held.busy)}
              light={light}
              onClick={held.confirm}
            />
            <Action label={t("Back")} light={light} onClick={held.back} />
          </>
        ) : (
          buttons.map((action) => (
            <Action
              key={action}
              label={actionLabel(action, t)}
              strong={
                actions.includes(action) &&
                (action === "queue" ||
                  (action === "newSession" && !actions.includes("queue")))
              }
              off={Boolean(held.busy) || !actions.includes(action)}
              light={light}
              onClick={() => held.choose(id, action, handoff)}
            />
          ))
        )}
      </div>
    </article>
  );
}
