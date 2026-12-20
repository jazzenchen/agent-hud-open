import { test } from "node:test";
import assert from "node:assert/strict";
import type { PanelBlockLayout, Quota } from "@agent-hud/protocol";
import rows from "@agent-hud/protocol/test-fixtures/merged-quotas.json" with { type: "json" };
import {
  accountRow,
  blockRows,
  quotaRowKey,
  shownRows,
} from "../src/quota-rows.ts";

const CODE = "account:code";
const DESK = "account:desk";

// Both HUDs use the same Claude windows. The account engine checks the
// merged rows against its output in together_tests.rs.
function status(value: string): Quota["status"] {
  assert.ok(value === "normal" || value === "critical", value);
  return value;
}

const apart: Quota[] = rows.apart.map((row) => ({
  ...row,
  status: status(row.status),
}));
const merged: Quota[] = rows.merged.map((row) => ({
  ...row,
  status: status(row.status),
  parts: row.parts.map((part) => ({
    ...part,
    status: status(part.status),
    readFrom: part.readFrom ?? undefined,
  })),
}));

const keys = (rows: readonly Quota[], block: PanelBlockLayout) =>
  blockRows(rows, block).map(
    (row) => row.windowKey ?? row.legacyWindowId?.split("/").pop(),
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
  const left = accountRow(weekly, { hiddenAccounts: [CODE] });
  assert.ok(left);
  assert.equal(left.tightest, DESK);
  assert.equal(left.usedPercent, 40);
  assert.equal(left.status, "normal");
  assert.equal(left.account, "desk@example.com");
  assert.equal(left.parts?.length, 1);
  assert.equal(left.accountId, "claude:merged");
  // The looser account hidden: the same figures, one account under them.
  const tight = accountRow(weekly, { hiddenAccounts: [DESK] });
  assert.ok(tight);
  assert.equal(tight.usedPercent, 95);
  assert.equal(tight.parts?.length, 1);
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
