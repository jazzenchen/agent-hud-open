// Settings → Agents lists one row for each agent. Its switches are still
// saved under each client's id, so someone who set them before the rows
// were merged keeps what they had: a row is on while any client is, and
// turning it on or off writes every client.
import { test } from "node:test";
import assert from "node:assert/strict";
import type { AgentRow, ClientRow, Quota, Snapshot } from "@agent-hud/protocol";
import { provider, snapshotWith } from "@agent-hud/protocol/test-fixtures";
import {
  agentIssues,
  agentItems,
  enableCalls,
  quotaLine,
} from "../src/settings/agents/agent-rows.ts";

const client = (
  id: string,
  agent: string,
  enabled: boolean,
  detected = true,
): ClientRow => ({
  id,
  agent,
  name: id,
  group: agent,
  groupName: "",
  detected,
  enabled,
  features: ["live", "answer", "talk"],
});
const snapshot = (clients: ClientRow[], extra: Partial<Snapshot> = {}) =>
  snapshotWith({
    clients,
    providers: [...new Set(clients.map((row) => row.agent))].map((id) =>
      provider(id, {
        enabled: clients.some((row) => row.agent === id && row.enabled),
      }),
    ),
    accounts: [],
    ...extra,
  });
const line = (
  id: string,
  kind: "desktop" | "ide" | "cli",
  here: boolean,
): AgentRow["clients"][number] => ({
  id,
  kind,
  name: id,
  here,
  install: null,
  pathSettable: false,
  command: null,
  installPage: null,
  needsVersion: null,
});
const found = (
  id: string,
  clients: AgentRow["clients"],
  talks: boolean,
  wakes = talks,
): AgentRow => ({
  id,
  name: id,
  group: id,
  groupName: "",
  smart: "desktop",
  talks,
  wakes,
  clients,
  abilities: [],
});

test("a row is on while any of its clients was on, and off when all were off", () => {
  const before = snapshot([
    client("claude", "claude", false),
    client("claude-desktop", "claude", true),
    client("codex", "codex", false),
    client("codex-desktop", "codex", false),
    client("cursor", "cursor", true),
  ]);
  const items = agentItems(before, null);
  assert.deepEqual(
    items.map((item) => [item.id, item.enabled]),
    [
      ["claude", true],
      ["codex", false],
      ["cursor", true],
    ],
  );
  // Each client still shows what it had, for its own switch.
  assert.deepEqual(
    items[0].clients.map((one) => [one.id, one.row?.enabled]),
    [
      ["claude", false],
      ["claude-desktop", true],
    ],
  );
});

test("turning a row on or off writes every client of the agent", () => {
  const items = agentItems(
    snapshot([
      client("claude", "claude", false),
      client("claude-desktop", "claude", true),
    ]),
    null,
  );
  assert.deepEqual(enableCalls(items[0], false), [
    { id: "claude", enabled: false },
    { id: "claude-desktop", enabled: false },
  ]);
  assert.deepEqual(enableCalls({ id: "glm", rows: [] }, true), [
    { id: "glm", enabled: true },
  ]);
});

test("an agent stands by what was found of it here", () => {
  const rows = [
    client("claude", "claude", true),
    client("qoder", "qoder", true),
    client("grok-cli", "grok-cli", true),
    client("glm", "glm", true, false),
    client("devin", "devin", true, false),
  ];
  const answer = [
    found("claude", [line("claude", "cli", true)], true),
    // An IDE and a command line under one id share the snapshot's row.
    found(
      "qoder",
      [line("qoder", "ide", true), line("qoder", "cli", false)],
      true,
      false,
    ),
    found("grok-cli", [line("grok-cli", "cli", true)], false),
    found("glm", [], false),
    found("devin", [line("devin", "cli", false)], false),
  ];
  const read = {
    accounts: [
      {
        id: "a",
        provider: "glm",
        label: null,
        plan: null,
        checkedAt: null,
        stale: false,
      },
    ],
  };
  const items = agentItems(snapshot(rows, read), answer);
  assert.deepEqual(
    items.map((item) => [item.id, item.standing, item.turnEndOnly]),
    [
      ["claude", "talks", false],
      ["qoder", "talks", true],
      ["grok-cli", "readOnly", false],
      // No client installed, and its quota is read with a saved key.
      ["glm", "readOnly", false],
      ["devin", "missing", false],
    ],
  );
  assert.equal(items[1].rows.length, 1);
  assert.equal(items[1].clients.length, 2);
});

test("a path the person set is an issue only as a reminder about it", () => {
  const cli = {
    ...line("antigravity-cli", "cli", true),
    install: {
      client: "antigravity-cli",
      surface: "cli" as const,
      found: true,
      path: "/opt/agy",
      written: "/opt/agy",
      problemKind: "noVersion" as const,
    },
  };
  const rows = [client("antigravity-cli", "antigravity", true)];
  const items = agentItems(snapshot(rows), [found("antigravity", [cli], true)]);
  const issues = agentIssues(items, () => null);
  assert.deepEqual(
    issues.map((issue) => issue.kind),
    ["path"],
  );
  // An agent that is off asks for nothing.
  const off = agentItems(
    snapshot([client("antigravity-cli", "antigravity", false)]),
    [found("antigravity", [cli], true)],
  );
  assert.deepEqual(
    agentIssues(off, () => null),
    [],
  );
});

test("a row shows the first account's first two windows before their reset", () => {
  const quota = (
    name: string,
    usedPercent: number | null,
    accountId: string,
    extra: Partial<Quota> = {},
  ): Quota => ({
    id: accountId + ":" + name,
    vendor: "claude",
    status: "normal",
    account: null,
    resetAt: null,
    name,
    usedPercent,
    accountId,
    ...extra,
  });
  assert.equal(
    quotaLine([
      quota("5h", 41.6, "a"),
      quota("Weekly", 18, "a"),
      quota("Opus", 3, "a"),
      quota("5h", 90, "b"),
    ]),
    "5h 42% · Weekly 18%",
  );
  assert.equal(quotaLine([]), null);
  assert.equal(
    quotaLine([
      quota("Expired", 90, "a", { resetAt: "2000-01-01T00:00:00Z" }),
      quota("ExpiredStale", 100, "a", {
        status: "stale",
        resetAt: "2000-01-01T00:00:00Z",
      }),
    ]),
    null,
  );
  assert.equal(
    quotaLine(
      [
        quota("Old", 100, "a", { status: "stale" }),
        quota("Expired", 90, "a", { resetAt: "2000-01-01T00:00:00Z" }),
        quota("Weekly", 18, "a", { status: "normal" }),
      ],
      Date.now(),
    ),
    "Old 100% · Weekly 18%",
  );
});
