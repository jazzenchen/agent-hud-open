import { Card } from "@agent-hud/ui/components/card";
import {
  TraeValue,
  useTraePricing,
  yuan,
} from "@agent-hud/ui/components/trae-value";
import type { Session, SessionDetail } from "@agent-hud/protocol";
import { Tween } from "../statistics/motion";
import {
  accountAt,
  integerAt,
  moneyAt,
  percentAt,
  tokensAt,
} from "./SessionMotion";
import {
  card,
  clipped,
  compact,
  numeric,
  sessionMoney,
  type Theme,
  isPartial,
  moneyHelp,
} from "./SessionTheme";
import { useFormat, useT } from "@agent-hud/ui/format-context";
import { moneyAmount } from "@agent-hud/ui/format";
import {
  creditsRetailCNY,
  sumTurnCredits,
  isTurnAggregate,
  referenceCost,
} from "@agent-hud/ui/lib/measured-usage";
import { usageUnavailable } from "../lib/sessions";
import {
  cacheCounts,
  cacheHit,
  isCount,
  meteredCacheHelp,
} from "../lib/metered-cache";

/** The session's figures in a row: each counts up when first drawn and moves to new values, written as it is at rest. */
export function DetailFigures({
  session,
  detail,
  theme,
}: {
  session: Session;
  detail: SessionDetail | null;
  theme: Theme;
}) {
  const t = useT();
  const { language } = useFormat();
  const context =
    detail?.contextTokens ?? detail?.turns.at(-1)?.context ?? null;
  // Every share reads as a percent, so one from the list carries on into Core's.
  const percent =
    detail?.contextFill != null
      ? detail.contextFill * 100
      : context === null
        ? session.contextPercent
        : null;
  // The session with its sub-agents, as Core counts it on its row too.
  const totals = detail?.usage ?? session.usage ?? null;
  // A Project counts only what its workers ran on this Mac.
  const localOnly =
    (detail?.session.desktopProject?.localWorkerCount ??
      session.desktopProject?.localWorkerCount ??
      0) > 0;
  // A priced account's own estimate comes first, as Open's SessionMoney.
  const account = session.accountCost !== undefined;
  const money = sessionMoney(session);
  const unpricedModels = (detail?.models ?? [])
    .filter((model) => model.priced === false)
    .map((model) => model.name ?? model.id ?? "")
    .filter(Boolean);
  const credits = detail?.credits ?? null;
  const breakdown = detail?.turnsBy != null;
  const calls = detail?.callCount ?? 0;
  // A hook-only client's row carries 0 as a sentinel, not a measurement: its
  // figures say so instead of counting a zero it never measured.
  const measured = !usageUnavailable(session);
  const unpriced = moneyHelp(money, language, unpricedModels);
  // TRAE CN meters by turn. Auto leaves the route undisclosed and
  // yuan is the currency its plan is sold in, so the session's real tokens are
  // read against a yuan list price and said to be an estimate. A dollar reading
  // is never mixed in.
  const source = detail?.session.source ?? session.source;
  const aggregate = isTurnAggregate(source);
  const hit = aggregate
    ? measured && detail?.usage
      ? cacheHit(detail.usage)
      : null
    : detail?.cacheHitRate;
  const { reference, custom } = useTraePricing();
  const meter = detail?.turnMeter ?? null;
  const detailTurns = detail?.turns ?? [];
  const shown = detailTurns.length;
  const turnCount = detail?.turnCount ?? shown;
  // The page keeps only the newest 200 turns. The full-session credits come
  // from Core's meter over every ledger event; summing the visible turns is
  // only used when nothing was left out, and an unknown total stays null.
  const points = meter
    ? meter.credits
    : aggregate && turnCount > shown
      ? null
      : sumTurnCredits(detailTurns);
  const pointsPartial = meter
    ? meter.known < meter.turns
    : detailTurns.some((x) => x.credits?.amount == null);
  const complete =
    totals &&
    isCount(totals.input) &&
    isCount(totals.output) &&
    isCount(totals.cacheRead) &&
    isCount(totals.cacheWrite);
  const estimate =
    aggregate && measured && complete && money.value === null
      ? referenceCost(totals, reference)
      : null;
  // Real credits, at the add-on retail price: a second, separate reference.
  const retail = aggregate ? creditsRetailCNY(credits?.total) : null;
  const listPriceHelp = t(
    "What the same calls cost at the vendor's API list price; not a charge",
  );
  const items = [
    {
      title: t("Tokens"),
      value: measured ? (
        <Tween value={totals?.total ?? session.tokens} format={tokensAt} />
      ) : (
        "—"
      ),
      note: !measured
        ? t("No recorded usage")
        : localOnly
          ? t("Local execution sessions only")
          : detail?.subagents
            ? t("Sub-agents {{tokens}}", {
                tokens: compact(detail.subagents.total),
              })
            : totals &&
                isCount(totals.cacheRead) &&
                totals.total >= totals.cacheRead
              ? t("Excl. cache reads {{tokens}}", {
                  tokens: compact(totals.total - totals.cacheRead),
                })
              : t("Excl. cache reads —"),
      help: t("All five kinds, cache reads included"),
    },
    aggregate && estimate != null
      ? {
          title: t("Estimated API value"),
          value: "≈" + yuan(estimate),
          note: t("API reference"),
          help: t("Reference {{model}}", {
            model: custom ? t("Custom rates") : reference.name,
          }),
        }
      : account
        ? {
            title: t("Cost"),
            value: session.accountCost ? (
              <Tween
                value={session.accountCost.amount}
                format={accountAt(session.accountCost, language)}
              />
            ) : (
              "—"
            ),
            note: t("This session"),
            help: t("This session's cost at the account's prices"),
          }
        : {
            title: t("Cost"),
            value:
              money.value === null ? (
                "—"
              ) : (
                <Tween value={money.value} format={moneyAt(money, language)} />
              ),
            note:
              money.value === null
                ? "—"
                : isPartial(money)
                  ? t("Partial · at API prices")
                  : t("At API prices"),
            help: unpriced
              ? t("{{listPrice}}. {{unpriced}}", {
                  listPrice: listPriceHelp,
                  unpriced,
                })
              : listPriceHelp,
          },
    ...(credits
      ? [
          {
            title: t("Credits"),
            value: credits.text,
            note: credits.unattributedText
              ? t("Unattributed {{credits}}", {
                  credits: credits.unattributedText,
                })
              : t("Attributed to models"),
            help: t(
              "Credits the client's own meter recorded for the session; the part no one model could be pinned on shows as unattributed",
            ),
          },
          ...(credits.used != null && credits.size != null
            ? [
                {
                  title: t("Metered context"),
                  value: <Tween value={credits.used} format={tokensAt} />,
                  note: t("Of {{tokens}}", { tokens: compact(credits.size) }),
                  help: t(
                    "The context usage and limit WorkBuddy's own metering recorded",
                  ),
                },
              ]
            : []),
        ]
      : []),
    ...(aggregate && points != null
      ? [
          {
            title: t("Credits"),
            value: (pointsPartial ? "≥" : "") + points.toFixed(2),
            note: t("Metered turns"),
            help: t("Credits reported by TRAE CN"),
          },
        ]
      : []),
    ...(retail != null
      ? [
          {
            title: t("Credits retail"),
            value: `≈${moneyAmount(retail, "CNY", language, true)}`,
            note: t("{{credits}} credits", { credits: credits?.text ?? "—" }),
            help: t(
              "Real credits at the add-on retail price (1,000 credits for 50 yuan). A separate reference: not an API price, not a charge.",
            ),
          },
        ]
      : []),
    breakdown
      ? {
          title: t("Turns"),
          value: detail?.turnCount ? (
            <Tween value={detail.turnCount} format={integerAt} />
          ) : (
            "—"
          ),
          note: aggregate
            ? t("Metered turns")
            : t("{{count}} calls", { count: calls }),
          help: aggregate
            ? t("Each turn is one service-metered summary, not a model call")
            : t("Each prompt starts a turn"),
        }
      : {
          title: t("Usage entries"),
          value: detail ? (
            <Tween value={detail.turns.length} format={integerAt} />
          ) : (
            "—"
          ),
          note: detail
            ? aggregate
              ? t("{{count}} turns metered by the service", {
                  count: detail.turns.length,
                })
              : t("{{count}} calls loaded", { count: detail.calls.length })
            : "—",
          help: t(
            "Recorded usage changes; these are not assumed to be prompt-defined turns.",
          ),
        },
    {
      title: t("Context"),
      value: aggregate ? (
        t("Unknown")
      ) : percent != null ? (
        <Tween key="percent" value={percent} format={percentAt} />
      ) : context !== null ? (
        <Tween key="tokens" value={context} format={tokensAt} />
      ) : (
        "—"
      ),
      note: aggregate
        ? t("Undisclosed")
        : detail?.contextWindow != null && detail.contextWindow > 0
          ? t("Of {{tokens}}", { tokens: compact(detail.contextWindow) })
          : t("Latest call"),
      help: aggregate
        ? t("TRAE CN reports turn totals. Current context usage is unknown.")
        : t(
            "The latest model call's input: fresh, cache writes and cache reads",
          ),
      warn:
        !aggregate && detail?.contextFill != null && detail.contextFill >= 0.8,
    },
    {
      title: aggregate ? t("Metered cache hits") : t("Cache hits"),
      value: hit != null ? <Tween value={hit * 100} format={percentAt} /> : "—",
      note: aggregate
        ? measured && detail?.usage
          ? cacheCounts(detail.usage, compact, t)
          : t("Unknown")
        : detail?.usage
          ? t("{{read}} read · {{write}} write", {
              read: compact(detail.usage.cacheRead),
              write: compact(detail.usage.cacheWrite),
            })
          : t("Of prompts, from cache"),
      help: aggregate
        ? meteredCacheHelp(t)
        : t(
            "Cache reads as a share of every prompt: fresh input, cache writes and cache reads",
          ),
    },
  ];
  return (
    <div style={{ display: "grid", gap: 8, minWidth: 0 }}>
      <Card
        style={{
          ...card(theme, "10px 8px"),
          display: "grid",
          // Narrow windows fit the figures on two or three rows instead of
          // squeezing eight columns until the labels clip.
          gridTemplateColumns: "repeat(auto-fit,minmax(92px,1fr))",
          gap: 0,
        }}
      >
        {items.map((item, index) => (
          <div
            key={item.title}
            title={item.help}
            style={{
              padding: "0 7px",
              minWidth: 0,
              textAlign: "center",
              borderLeft: index > 0 ? `1px solid ${theme.divider}` : 0,
            }}
          >
            <div style={{ fontSize: 11, color: theme.secondary, ...clipped }}>
              {item.title}
            </div>
            <div
              style={{
                fontSize: 17,
                fontWeight: 600,
                margin: "4px 0",
                color: "warn" in item && item.warn ? theme.warning : undefined,
                ...numeric,
              }}
            >
              {item.value}
            </div>
            <div style={{ fontSize: 11, color: theme.secondary, ...clipped }}>
              {item.note}
            </div>
          </div>
        ))}
      </Card>
      {aggregate && (
        <Card style={{ ...card(theme, "8px 10px") }}>
          <TraeValue
            tokens={complete && measured ? totals : null}
            compact
            credits={credits}
            meter={meter}
            turns={meter || turnCount <= shown ? detailTurns : null}
          />
        </Card>
      )}
    </div>
  );
}
