/** Usage timeline records returned by an account's own service (e.g. Doubao usage rows). */
export interface UsageDetail {
  records: {
    at: string;
    title: string;
    source: string | null;
    model: string | null;
    percent: number | null;
    amount: number | null;
  }[];
}

/** TeleAgent-style points detail: group totals/remaining/share, recent daily pace, and daily spend history. */
export interface PointsDetail {
  groups: {
    total: number | null;
    remaining: number | null;
    /** Remaining percentage of total points (0–100). */
    percent: number | null;
    grant: {
      name: string;
      points: number | null;
      /** Whole days until expiration; 0 means expiring today. */
      expireDays: number | null;
    } | null;
  }[];
  /** Recent average daily points spend. */
  spent?: { perDay: number | null; days: number } | null;
  /** Recent daily spend records in ascending date order (including zero-spend days). */
  days?: { date: string; points: number }[] | null;
}
