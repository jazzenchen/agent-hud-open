// A block's layout over accounts shown as one (`quotaAccounts`). The rows
// are in the account engine's own shape: Claude's windows for two accounts
// as a real reading gives them and as agents `account::together` puts them
// together (the Rust side's `merged_fixture.rs` holds the same rows), with
// the hashes in the ids shortened. Claude's rows have no `windowKey` of
// their own; a layout names them by `legacyWindowId`.
import { test } from "node:test";
import assert from "node:assert/strict";
import type { PanelBlockLayout, Quota } from "@agent-hud/protocol";
import {
  accountRow,
  blockRows,
  quotaRowKey,
  shownRows,
} from "../src/quota-rows.ts";

const CODE = "account:code";
const DESK = "account:desk";
const label = (account: string) =>
  account === CODE ? "me@example.com" : "desk@example.com";

const own = (account: string, hash: string, key: string, used: number): Quota =>
  ({
    id: `claude:${hash}:${key}`,
    vendor: "claude",
    name:
      key === "claude-session"
        ? "Current session"
        : "Weekly limit · All models",
    usedPercent: used,
    resetAt: null,
    status: used >= 90 ? "critical" : "normal",
    account: label(account),
    accountId: account,
    legacyWindowId: `${account}/${key}`,
    windowDurationSeconds: key === "claude-session" ? 18_000 : 604_800,
  }) as Quota;

const apart = [
  own(CODE, "code-hash", "claude-session", 12),
  own(CODE, "code-hash", "claude-weekly", 95),
  own(DESK, "desk-hash", "claude-session", 18),
  own(DESK, "desk-hash", "claude-weekly", 40),
];

const merged: Quota[] = ["claude-session", "claude-weekly"].map((key) => {
  const parts = apart
    .filter((row) => row.legacyWindowId!.endsWith(key))
    .sort((a, b) => b.usedPercent! - a.usedPercent!);
  return {
    ...parts[0],
    id: `claude:merged:${key}:${parts[0].windowDurationSeconds}`,
    accountId: "claude:merged",
    legacyWindowId: `claude:merged/${key}`,
    windowKey: key,
    merged: true,
    tightest: parts[0].accountId!,
    parts: parts.map((part) => ({
      accountId: part.accountId!,
      account: part.account,
      id: part.id,
      windowKey: null,
      legacyWindowId: part.legacyWindowId,
      usedPercent: part.usedPercent,
      resetAt: part.resetAt,
      status: part.status,
    })),
  };
});

const keys = (rows: readonly Quota[], block: PanelBlockLayout) =>
  blockRows(rows, block).map(
    (row) => row.windowKey ?? row.legacyWindowId!.split("/").pop(),
  );

test("a merged row is of a named account when any of its accounts is", () => {
  for (const accounts of [[CODE], [DESK, "account:gone"], ["claude:merged"]]) {
    assert.deepEqual(keys(merged, { accounts }), [
      "claude-session",
      "claude-weekly",
    ]);
  }
  assert.deepEqual(keys(merged, { accounts: ["account:gone"] }), []);
  assert.equal(blockRows(merged, undefined).length, 2);
});

test("an account hidden by itself is left out of the merged row", () => {
  const weekly = merged[1];
  assert.equal(weekly.tightest, CODE);
  const left = accountRow(weekly, { hiddenAccounts: [CODE] })!;
  assert.equal(left.tightest, DESK);
  assert.equal(left.usedPercent, 40);
  assert.equal(left.status, "normal");
  assert.equal(left.account, "desk@example.com");
  assert.equal(left.parts!.length, 1);
  assert.equal(left.accountId, "claude:merged");
  // The looser account hidden: the same figures, one account under them.
  const tight = accountRow(weekly, { hiddenAccounts: [DESK] })!;
  assert.equal(tight.usedPercent, 95);
  assert.equal(tight.parts!.length, 1);
  assert.equal(accountRow(weekly, { hiddenAccounts: [CODE, DESK] }), null);
  // The panel's rows are the ones left, not the rows as they came.
  const shown = shownRows(merged, {
    blocks: { claude: { hiddenAccounts: [CODE] } },
  });
  assert.deepEqual(
    shown.map((row) => row.usedPercent),
    [18, 40],
  );
});

test("hiding the merged row and hiding an account do not touch each other", () => {
  const block = { hiddenAccounts: ["claude:merged", DESK] };
  assert.deepEqual(blockRows(merged, block), []);
  // Apart again: the account hidden before is hidden still, the other shows.
  assert.deepEqual(
    blockRows(apart, block).map((row) => row.accountId),
    [CODE, CODE],
  );
});

test("a hidden window and the order hold across the switch", () => {
  // Written apart: by an account's own key, its id, or the window alone.
  for (const key of [
    quotaRowKey(apart[1]),
    "claude:desk-hash:claude-weekly",
    "claude-weekly",
  ]) {
    assert.deepEqual(keys(merged, { hiddenRows: [key] }), ["claude-session"]);
  }
  assert.equal(quotaRowKey(apart[1]), `${CODE}/claude-weekly`);
  // Written as one: the merged row's key names every account's row.
  assert.equal(quotaRowKey(merged[0]), "claude-session");
  const hidden = { hiddenRows: [quotaRowKey(merged[0])] };
  assert.deepEqual(keys(merged, hidden), ["claude-weekly"]);
  assert.deepEqual(keys(apart, hidden), ["claude-weekly", "claude-weekly"]);
  // The order a layout wrote either way orders the rows the other way.
  const weekFirst = [quotaRowKey(apart[1]), quotaRowKey(apart[0])];
  assert.deepEqual(keys(merged, { rows: weekFirst }), [
    "claude-weekly",
    "claude-session",
  ]);
  const asOne = { rows: [quotaRowKey(merged[1]), quotaRowKey(merged[0])] };
  assert.deepEqual(keys(apart, asOne), [
    "claude-weekly",
    "claude-weekly",
    "claude-session",
    "claude-session",
  ]);
});
