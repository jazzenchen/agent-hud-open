import type { StatisticsTokens } from "@agent-hud/protocol";
import type { Translate } from "@agent-hud/ui/format";

type Counts = Partial<StatisticsTokens>;

export function isCount(n: unknown): n is number {
  return typeof n === "number" && Number.isSafeInteger(n) && n >= 0;
}

/** The ledger keeps new input, writes and reads separate, including when the
 * chart excludes reads. Missing counters cannot be used as a measured zero. */
export function cacheHit({
  input,
  cacheRead,
  cacheWrite,
}: Counts): number | null {
  if (!isCount(input) || !isCount(cacheRead) || !isCount(cacheWrite))
    return null;
  const prompt = input + cacheWrite + cacheRead;
  return prompt > 0 ? cacheRead / prompt : null;
}

export function cacheCounts(
  tokens: Counts,
  compact: (n: number) => string,
  t: Translate,
) {
  const show = (n?: number) => (isCount(n) ? compact(n) : "—");
  return t("Read {{read}} · write {{write}}", {
    read: show(tokens.cacheRead),
    write: show(tokens.cacheWrite),
  });
}

export function meteredCacheHelp(t: Translate) {
  return [
    t(
      "TRAE CN reports metered cache tokens. The underlying cache hit rate is unknown.",
    ),
    t("Cache reads ÷ (new input + cache writes + cache reads)"),
  ].join("\n");
}
