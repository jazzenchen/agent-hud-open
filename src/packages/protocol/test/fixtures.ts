import type { Provider, Quota, Session, Snapshot } from "../src/index.ts";

const now = "2026-11-04T10:00:00Z";

// Minimal valid protocol data. Each test supplies the readings it exercises.
export function snapshotWith(fields: Partial<Snapshot>): Snapshot {
  return {
    schemaVersion: 1,
    generatedAt: now,
    mode: "demo",
    language: "en",
    connection: { status: "connected", platform: "macos", message: null },
    settings: {
      appearance: "system",
      language: "en",
      quotaDisplay: "consumed",
      clientHooks: false,
      launchAtLogin: false,
      animations: false,
      hudVisible: true,
    },
    totals: {
      input: 0,
      output: 0,
      cacheRead: 0,
      cacheWrite: 0,
      reasoning: 0,
      total: 0,
      usd: null,
      cny: null,
    },
    quotas: [],
    sessions: [],
    timeline: [],
    providers: [],
    approvals: [],
    capabilities: [],
    billing: [],
    ...fields,
  };
}

export function provider(id: string, fields: Partial<Provider> = {}): Provider {
  return {
    id,
    name: id,
    enabled: true,
    detected: true,
    notice: null,
    sessions: 0,
    ...fields,
  };
}

export function session(id: string, fields: Partial<Session> = {}): Session {
  return {
    id,
    title: id,
    source: "codex",
    model: "test",
    cwd: null,
    updatedAt: now,
    state: "idle",
    tokens: 0,
    cost: null,
    contextPercent: null,
    logPath: null,
    parentId: null,
    ...fields,
  };
}

export function quota(fields: Partial<Quota>): Quota {
  return {
    id: "w",
    vendor: "codex",
    name: "Weekly",
    usedPercent: 40,
    resetAt: null,
    status: "normal",
    account: null,
    ...fields,
  };
}
