// What a client's own meter says about a call, and what a like-for-like price
// reference makes of it. TRAE CN meters by turn on the service side: its rows
// arrive with a real token count and a real credit count, the model named
// "Auto" without the route it took, and several calls' work in one record.
// Nothing here invents a route, a call count or a currency: an undisclosed
// model stays undisclosed, an unpriced model has no API price, and a
// reference estimate is said to be one.
import type { StatisticsTokens } from "@agent-hud/protocol";

/** How a recorded model name reads: a service that discloses no route, a
 * model nobody named, or the model's own name. */
export type ModelDisclosure = "auto" | "unknown" | "named";

/** Core's name for a service-metered call whose route it does not disclose. */
export const AUTO_MODEL = "auto";
/** Core's name for a call recorded before any model was known. */
export const UNKNOWN_MODEL = "unknown";

const NAMELESS = new Set(["", "-", "—", "?", "n/a", "na", "none", "null"]);

/** Whether a recorded model name is the undisclosed "Auto" reading. */
export function modelIsAuto(name: string | null | undefined): boolean {
  return (name ?? "").trim().toLowerCase() === AUTO_MODEL;
}

/** Whether a recorded model name is no model at all: absent, or one of the
 * spellings a client writes where it knew none. */
export function modelIsUnknown(name: string | null | undefined): boolean {
  const value = (name ?? "").trim().toLowerCase();
  return NAMELESS.has(value) || value === UNKNOWN_MODEL;
}

/** How a model name reads, for a label that never passes "Auto" off as a
 * model: an undisclosed route, an unnamed call, or a named model. */
export function modelDisclosure(
  name: string | null | undefined,
): ModelDisclosure {
  if (modelIsAuto(name)) return "auto";
  if (modelIsUnknown(name)) return "unknown";
  return "named";
}

/** A published list price for one model, per million tokens, in the currency
 * its vendor publishes it in. Only ever compared against its own currency. */
export interface ReferencePrice {
  id: string;
  name: string;
  currency: "USD" | "CNY";
  /** The vendor's own region for this price (`crates/core/src/pricing/catalog.json`). */
  region: "china" | "international";
  /** Per million tokens. */
  input: number;
  output: number;
  cacheRead: number;
  cacheWrite: number;
}

/** `deepseek-flash`'s catalog price in China, in yuan a million tokens: the
 * catalog's pico-currency rates (1,000,000 / 4,000,000 / 20,000 / 1,000,000)
 * divided by a million. TRAE CN sells its plans in yuan, so a yuan reference
 * is the one an estimate opens with. */
export const DEEPSEEK_FLASH_CNY: ReferencePrice = {
  id: "deepseek-flash/china",
  name: "deepseek-flash",
  currency: "CNY",
  region: "china",
  input: 1,
  output: 4,
  cacheRead: 0.02,
  cacheWrite: 1,
};

/** The same model's international price in dollars (150,000 / 600,000 / 3,000
 * / 150,000 pico-USD a token). A dollar estimate never meets a yuan plan. */
export const DEEPSEEK_FLASH_USD: ReferencePrice = {
  id: "deepseek-flash/international",
  name: "deepseek-flash",
  currency: "USD",
  region: "international",
  input: 0.15,
  output: 0.6,
  cacheRead: 0.003,
  cacheWrite: 0.15,
};

/** The reference models an estimate may be read against: the catalog's own
 * named models, not an invented average. They are what these tokens would
 * cost had they gone through that model at its list price; they are not
 * Auto's route, not what TRAE CN charged, and not an invoice. */
export const REFERENCE_PRICES: readonly ReferencePrice[] = [
  DEEPSEEK_FLASH_CNY,
  DEEPSEEK_FLASH_USD,
];

/** The reference an estimate opens with: the one in the plan's own currency,
 * so a yuan plan is never valued in dollars. */
export function defaultReference(currency: "USD" | "CNY"): ReferencePrice {
  return (
    REFERENCE_PRICES.find((price) => price.currency === currency) ??
    REFERENCE_PRICES[0]
  );
}

/** What these tokens would cost at a reference model's list prices, in that
 * model's currency. Cache reads are cheaper than input and priced apart;
 * reasoning is billed as output, as the vendors that report it do. */
export function referenceCost(
  tokens: Partial<StatisticsTokens>,
  price: ReferencePrice,
): number {
  const perMillion = (count: number | undefined, rate: number) =>
    ((count ?? 0) / 1_000_000) * rate;
  return (
    perMillion(tokens.input, price.input) +
    perMillion((tokens.output ?? 0) + (tokens.reasoning ?? 0), price.output) +
    perMillion(tokens.cacheRead, price.cacheRead) +
    perMillion(tokens.cacheWrite, price.cacheWrite)
  );
}

/** An estimate and whether it is a floor: a token kind the record did not
 * report, or calls with no list price, leave the figure incomplete. Null
 * where no kind was reported at all — an estimate of nothing is unknown, not
 * zero. */
export function estimatedApiValue(
  tokens: Partial<StatisticsTokens> | null | undefined,
  price: ReferencePrice,
  { unpricedTokens = 0 } = {},
): {
  amount: number;
  currency: ReferencePrice["currency"];
  partial: boolean;
} | null {
  if (!tokens) return null;
  const kinds = ["input", "output", "cacheRead", "cacheWrite"] as const;
  const known = kinds.filter((kind) => typeof tokens[kind] === "number");
  if (!known.length) return null;
  const missing = kinds.some((kind) => typeof tokens[kind] !== "number");
  return {
    amount: referenceCost(tokens, price),
    currency: price.currency,
    partial: missing || unpricedTokens > 0,
  };
}

/** TRAE CN's own subscription prices, in yuan: the published catalog, which a
 * person may change because they may be on a promotion. */
export interface SubscriptionPlan {
  id: "lite" | "pro" | "pro-plus" | "ultra";
  name: string;
  /** Yuan a month, billed monthly. */
  monthlyCNY: number;
  /** Yuan a month, billed yearly (the yearly total divided by twelve). */
  yearlyMonthlyCNY: number;
  /** Yuan a year, billed yearly. */
  yearlyCNY: number;
  /** Yuan a month on continuous monthly billing. */
  recurringMonthlyCNY: number;
}

export const TRAE_CN_PLANS: readonly SubscriptionPlan[] = [
  {
    id: "lite",
    name: "Lite",
    monthlyCNY: 49,
    yearlyMonthlyCNY: 490 / 12,
    yearlyCNY: 490,
    recurringMonthlyCNY: 45,
  },
  {
    id: "pro",
    name: "Pro",
    monthlyCNY: 99,
    yearlyMonthlyCNY: 990 / 12,
    yearlyCNY: 990,
    recurringMonthlyCNY: 89,
  },
  {
    id: "pro-plus",
    name: "Pro+",
    monthlyCNY: 239,
    yearlyMonthlyCNY: 2390 / 12,
    yearlyCNY: 2390,
    recurringMonthlyCNY: 219,
  },
  {
    id: "ultra",
    name: "Ultra",
    monthlyCNY: 699,
    yearlyMonthlyCNY: 6990 / 12,
    yearlyCNY: 6990,
    recurringMonthlyCNY: 629,
  },
];

/** The days a subscription is billed through, as TRAE CN states its cycle. */
export const TRAE_CN_CYCLE_DAYS = 31;

/** The plan an estimate opens with: the monthly list price of the tier the
 * owner is on unless they say otherwise, and never a price written into code. */
export const DEFAULT_TRAE_PLAN_ID: SubscriptionPlan["id"] = "pro-plus";

/** A plan by its id, falling back to the opening one for an id no catalogue
 * names, so a saved setting cannot leave the card without a price. */
export function traePlanById(id: string | null | undefined): SubscriptionPlan {
  return (
    TRAE_CN_PLANS.find((plan) => plan.id === id) ??
    TRAE_CN_PLANS.find((plan) => plan.id === DEFAULT_TRAE_PLAN_ID) ??
    TRAE_CN_PLANS[0]
  );
}

const planWords = (value: string) =>
  value
    .trim()
    .toLowerCase()
    .replace(/\+/g, "plus")
    .replace(/[\s_-]/g, "");

/** The catalogue tier a client reports its plan by ("Pro+", "pro-plus", "Pro
 * Plus"), or null where the words name no tier of the catalogue. A reading
 * that names none leaves the card on its opening plan rather than guessing. */
export function planIdFromLabel(
  label: string | null | undefined,
): SubscriptionPlan["id"] | null {
  const words = planWords(label ?? "");
  if (!words) return null;
  const match = TRAE_CN_PLANS.find(
    (plan) => planWords(plan.id) === words || planWords(plan.name) === words,
  );
  return match?.id ?? null;
}

/** A reference with the owner's own figures: the model name and the four
 * rates per million tokens. The currency and the region stay the catalogue's,
 * so an edited yuan reference never becomes a dollar one. */
export function editReference(
  price: ReferencePrice,
  edit: Partial<
    Pick<
      ReferencePrice,
      "name" | "input" | "output" | "cacheRead" | "cacheWrite"
    >
  >,
): ReferencePrice {
  const rate = (value: number | undefined, fallback: number) =>
    typeof value === "number" && Number.isFinite(value) && value >= 0
      ? value
      : fallback;
  return {
    ...price,
    name: edit.name?.trim() || price.name,
    input: rate(edit.input, price.input),
    output: rate(edit.output, price.output),
    cacheRead: rate(edit.cacheRead, price.cacheRead),
    cacheWrite: rate(edit.cacheWrite, price.cacheWrite),
  };
}

/** The real credits of these turns, where the service reported them: the sum
 * of the turns that carry one. Null where no turn carries one, so a figure is
 * never made up for the turns that do not. */
export function sumTurnCredits(
  turns:
    | readonly { credits?: { amount?: number | null } | null }[]
    | null
    | undefined,
): number | null {
  if (!turns?.length) return null;
  let seen = false;
  let sum = 0;
  for (const turn of turns) {
    const amount = turn.credits?.amount;
    if (typeof amount !== "number" || !Number.isFinite(amount)) continue;
    seen = true;
    sum += amount;
  }
  return seen ? sum : null;
}

/** Whether a turn is the service's metered turn summary: Core's own
 * `aggregate` where it sends one, else the client's records, which are metered
 * by turn (TRAE today). */
export function turnIsAggregate(turn: {
  aggregate?: boolean | null;
  source?: string | null;
}): boolean {
  if (turn.aggregate != null) return turn.aggregate;
  return isTurnAggregate(turn.source);
}

/** The plan a catalogue price opens with: the monthly list price, which no
 * promotion and no yearly discount has touched. */
export function planMonthlyCNY(plan: SubscriptionPlan): number {
  return plan.monthlyCNY;
}

/** An estimate over `days` as a multiple of what the plan costs for the same
 * stretch: the like-for-like reading of "did this pay for itself". Null where
 * the price or the estimate is unknown, never zero. */
export function paybackMultiple(
  estimateCNY: number | null,
  monthlyCNY: number | null,
  { days = TRAE_CN_CYCLE_DAYS, cycleDays = TRAE_CN_CYCLE_DAYS } = {},
): number | null {
  if (estimateCNY == null || monthlyCNY == null) return null;
  if (!(monthlyCNY > 0) || !(cycleDays > 0) || !(days > 0)) return null;
  return estimateCNY / ((monthlyCNY * days) / cycleDays);
}

/** What a credit is worth at the add-on retail price, in yuan: 1000 credits
 * sell for 50 yuan. A separate reference, never an API price or a charge. */
export const CREDIT_RETAIL_CNY = 50 / 1000;

/** Real credits at the add-on retail price. Null where the credits are
 * unknown; a real zero stays zero. */
export function creditsRetailCNY(
  credits: number | null | undefined,
): number | null {
  if (credits == null || !Number.isFinite(credits)) return null;
  return credits * CREDIT_RETAIL_CNY;
}

/** Whether a recorded call is one service-metered turn rather than one model
 * call: TRAE CN's records are per turn, so a turn is not one call and its
 * tokens are not a context fill. */
export function isTurnAggregate(source: string | null | undefined): boolean {
  const value = (source ?? "").trim().toLowerCase();
  return value === "trae-cn";
}
