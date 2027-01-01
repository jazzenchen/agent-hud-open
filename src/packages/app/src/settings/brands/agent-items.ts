// The Agents page's list: one row per agent found, by what Agent HUD does
// with it — messages and approvals through its engines, and its quota read —
// with one dot for the worst of the two, its quota in a few words, and a
// switch for its engines or its standalone quota providers.
import type {
  BrandRow,
  LaunchCheck,
  PanelLayout,
  Snapshot,
} from "@agent-hud/protocol";
import type { Translate } from "@agent-hud/ui/format";
import { quotaItems, type QuotaItem } from "../agents/quota-rows";
import { pendingHookReview } from "../agents/steps";
import { summary } from "../agents/QuotaList";
import type { BrandListItem, Dot } from "./BrandSplit";

/** A plan without a client has its own provider switch. */
export function switchIds(row: BrandRow) {
  return row.engines.length
    ? row.engines.map((engine) => engine.id)
    : row.quota;
}

export function brandOn(snapshot: Snapshot, row: BrandRow) {
  const ids = switchIds(row);
  const sources = row.engines.length
    ? (snapshot.clients ?? [])
    : snapshot.providers;
  const matches = sources.filter((one) => ids.includes(one.id));
  return matches.length ? matches.some((one) => one.enabled) : true;
}

/** What is wrong with a brand's fittings, in the one row its page shows:
 * none where everything is in place. The check leaves disabled items out of
 * `brands`; an older check without `brands` is read by its failures. */
export function brandProblem(check: LaunchCheck | null, brand: string) {
  if (check?.brands)
    return check.brands.find((row) => row.brand === brand) ?? null;
  return (
    (check?.rows ?? []).find(
      (row) => row.brand === brand && row.state === "failed",
    ) ?? null
  );
}

/** Each agent's quota as read, by the brand it belongs to. */
export function brandQuota(
  snapshot: Snapshot,
  layout: PanelLayout,
  row: BrandRow,
): QuotaItem | undefined {
  return quotaItems(snapshot, layout).find((one) => row.quota.includes(one.id));
}

/** A balance or quota is useful even without a local session client. */
export function quotaOnly(row: BrandRow, quota: QuotaItem | undefined) {
  return !row.here && !!quota && !quota.unread;
}

export function agentItems(
  t: Translate,
  snapshot: Snapshot,
  layout: PanelLayout,
  rows: BrandRow[],
  check: LaunchCheck | null,
): BrandListItem[] {
  return rows.flatMap((row): BrandListItem[] => {
    const quota = brandQuota(snapshot, layout, row);
    const engines = row.engines.length > 0;
    // Nothing to send to and nothing to read: nothing for this page.
    if (!engines && row.quota.length === 0) return [];
    const on = brandOn(snapshot, row);
    // Settings lists detected plans even before their first reading.
    // Keep the switch in reach even when turning it off clears the reading.
    const onlyQuota = quotaOnly(row, quota);
    const present =
      row.here ||
      onlyQuota ||
      (!engines &&
        (!on ||
          snapshot.providers.some(
            (source) => row.quota.includes(source.id) && source.detected,
          )));
    const hookReview =
      on && row.here && row.supportedOnOs !== false
        ? pendingHookReview(snapshot, check, row.id)
        : undefined;
    const fittings =
      engines &&
      (hookReview !== undefined || brandProblem(check, row.id) !== null);
    const ended = quota?.source.accountStatus?.failure === "signedOut";
    const unreadable =
      ended || quota?.unread === "signedOut" || quota?.unread === "failed";
    const unsupported = row.supportedOnOs === false;
    const unsupportedLabel = row.onlyOs
      ? t("{{os}} only", { os: row.onlyOs })
      : t("Not supported on this OS");
    const [dot, dotLabel]: [Dot, string] = unsupported
      ? ["gray", unsupportedLabel]
      : !present
        ? ["gray", t("Not installed")]
        : onlyQuota
          ? ["green", t("Quota only")]
          : !on
            ? ["gray", t("Off")]
            : fittings
              ? ["orange", t("Needs attention")]
              : unreadable
                ? [
                    "orange",
                    ended ? t("Sign-in ended") : t("Could not be read"),
                  ]
                : !engines && (!quota || quota.unread)
                  ? ["gray", t("Nothing read yet")]
                  : ["green", t("Ready")];
    return [
      {
        id: row.id,
        // A link may name the agent by its quota's id (the Panel page's rows).
        aliases: row.quota,
        name: row.name,
        // Read through the web with nothing installed still counts as here.
        absent: unsupported || !present,
        on: !unsupported && (!engines || row.here) ? on : undefined,
        dot,
        dotLabel,
        hookReview,
        value: unsupported
          ? unsupportedLabel
          : !on || !quota
            ? null
            : ended
              ? t("Sign-in ended")
              : quota.unread
                ? null
                : summary(snapshot, quota),
      },
    ];
  });
}
