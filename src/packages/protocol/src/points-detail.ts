/** 账号自身服务返回的用量记录明细（如豆包用量流水）。 */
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

/** TeleAgent 风格的积分明细：分组总量/剩余量/占比、近期日均消耗与每日消耗记录。 */
export interface PointsDetail {
  groups: {
    total: number | null;
    remaining: number | null;
    /** 占总量的剩余百分比（0–100）。 */
    percent: number | null;
    grant: {
      name: string;
      points: number | null;
      /** 距离过期的完整天数，0 表示今天过期。 */
      expireDays: number | null;
    } | null;
  }[];
  /** 近期日均消耗。 */
  spent?: { perDay: number | null; days: number } | null;
  /** 近期每日消耗记录（按日期升序，含无消耗日）。 */
  days?: { date: string; points: number }[] | null;
}
