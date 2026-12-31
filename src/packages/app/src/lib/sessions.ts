// How the Statistics window names a session's client and place, as
// agent-hud-native-open's session list (SessionCard) and session page do.

import type { OtherCost } from "@agent-hud/protocol";
import {
  listSeparator,
  moneyAmount,
  translate,
  type Language,
} from "@agent-hud/ui/format";

interface ClientFacts {
  source: string;
  client?: string | null;
}

interface PlaceFacts {
  model: string;
  modelName?: string | null;
  cwd: string | null;
}

/**
 * The client that drives a session (Open's `SessionSource.name`): Core's name
 * for it ("Codex Desktop", "Claude Code IDE extension"), else its agent's
 * name ("DeepSeek"), else the agent's id.
 */
export function sessionClient(
  session: ClientFacts,
  providers: readonly { id: string; name: string }[] = [],
): string {
  return (
    session.client ||
    providers.find((provider) => provider.id === session.source)?.name ||
    session.source
  );
}

/**
 * A Sessions page row's second line (the phone's `SessionCard`): the model as
 * people read it, the project (Core writes it with ~) else the folder, and the
 * client that drives it.
 */
export function sessionWhere(
  session: PlaceFacts & {
    project?: string | null;
    desktopProject?: { projectLabel?: string };
  },
  client: string,
): string[] {
  return [
    session.modelName || session.model || "—",
    session.desktopProject?.projectLabel || session.project || session.cwd,
    client,
  ].filter((part): part is string => Boolean(part));
}

/** A client that answers the HUD only through its hooks keeps no measured
 * usage: Core sends its rows `usageStatus: "unavailable"` with tokens 0 as a
 * wire sentinel (`hook_events.rs`). Its zero is not a measurement. The field
 * is on the wire but not in `Session` yet, so it is read as sent. */
export function usageUnavailable(session: object): boolean {
  return (
    (session as { usageStatus?: string | null }).usageStatus === "unavailable"
  );
}

/**
 * When a session's last message was written (the person's prompt or the
 * agent's text reply), else its last event. Lists order, group and date
 * sessions by it, never by their state, which can read wrong (owner,
 * 2026-10-26).
 */
export function lastMessageTime(session: {
  lastMessageAt?: string | null;
  updatedAt: string;
}): string {
  return session.lastMessageAt || session.updatedAt;
}

/** A session row's tooltip: its title, its client and its folder. */
export function sessionHelp(
  session: { title: string; cwd: string | null },
  client: string,
): string {
  return [session.title, client, session.cwd].filter(Boolean).join(" · ");
}

// How the Sessions page splits its tokens by kind, as agent-hud-native-open's
// `SessionsTodayCard` does.

/** The five token kinds in Open's display order (`TokenKind.allCases`): what a call adds, then what it reads back from the cache. */
export const tokenKindOrder = [
  "cacheWrite",
  "input",
  "reasoning",
  "output",
  "cacheRead",
] as const;
export type TokenKindName = (typeof tokenKindOrder)[number];

/** The kinds present in `tokens`, in Open's order (`TokenKind.allCases`). */
export function presentKinds(
  tokens: Partial<Record<TokenKindName, number>> | null | undefined,
): { kind: TokenKindName; value: number }[] {
  return tokenKindOrder
    .map((kind) => ({ kind, value: tokens?.[kind] ?? 0 }))
    .filter((entry) => entry.value > 0);
}

/** What a session's, a turn's or a day's list-price money is made of (`cost`, `pricedCost`, `unpricedTokens`, `currency`, `otherCost`). */
export interface MoneyFacts {
  cost: number | null;
  pricedCost?: number | null;
  unpricedTokens?: number;
  currency?: string;
  otherCost?: OtherCost;
}

/** Money at list prices, in the one currency its API is priced in: the whole cost, else what the priced calls cost, with what that leaves out: the tokens of the calls that have no list price, and what calls priced in another currency cost. */
export interface ListMoney {
  value: number | null;
  unpriced: number;
  currency: string;
  other?: OtherCost;
}

/** A session's or a day's list-price money: its whole cost, else its priced calls' with what it leaves out. */
export function sessionMoney(session: MoneyFacts): ListMoney {
  const currency = session.currency ?? "USD";
  if (session.cost !== null)
    return { value: session.cost, unpriced: 0, currency };
  return {
    value: session.pricedCost ?? null,
    unpriced: session.unpricedTokens ?? 0,
    currency,
    other: session.otherCost,
  };
}

/** Whether the money leaves something out, which its "+" says. */
export const isPartial = (money: ListMoney) =>
  money.unpriced > 0 || money.other !== undefined;

/** What the money leaves out, as its tooltip says it; undefined when nothing. */
export function moneyHelp(
  money: ListMoney,
  lang: Language = "en",
  models: string[] = [],
): string | undefined {
  const other =
    money.other &&
    translate(
      lang,
      "{{cost}} more came from an API priced in another currency and is not included",
      {
        cost: `≈${moneyAmount(money.other.amount, money.other.currency, lang)}`,
      },
    );
  const said = [other, unpricedHelp(money.unpriced, lang, models)].filter(
    Boolean,
  );
  return said.length ? said.join(". ") : undefined;
}

/** What a cost leaves out, as its tooltip says it; undefined when nothing. */
export function unpricedHelp(
  unpriced: number,
  lang: Language = "en",
  models: string[] = [],
): string | undefined {
  if (unpriced <= 0) return undefined;
  const tokens = new Intl.NumberFormat("en").format(unpriced);
  return models.length
    ? translate(
        lang,
        "{{tokens}} more tokens came from models with no API list price and are not included: {{models}}",
        { tokens, models: models.join(listSeparator(lang)) },
      )
    : translate(
        lang,
        "{{tokens}} more tokens came from models with no API list price and are not included",
        { tokens },
      );
}

interface MessagePage<M> {
  messages?: M[] | null;
  nextMessageCursor?: number | null;
  messagesPending?: boolean;
  messagesComplete?: boolean;
}

/**
 * A session detail with the next page of its messages added. A page carries
 * messages only: the rest stays as the detail had it, the selected turn's
 * calls included, which a page is asked without.
 */
export function withMessagePage<M, D extends MessagePage<M>>(
  detail: D,
  page: MessagePage<M>,
): D {
  return {
    ...detail,
    messages: [...(detail.messages ?? []), ...(page.messages ?? [])],
    nextMessageCursor: page.nextMessageCursor,
    messagesPending: page.messagesPending,
    messagesComplete: page.messagesComplete,
  };
}
