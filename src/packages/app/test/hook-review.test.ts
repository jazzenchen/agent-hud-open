import { test } from "node:test";
import assert from "node:assert/strict";
import { provider, snapshotWith } from "@agent-hud/protocol/test-fixtures";
import type { LaunchCheck, LaunchCheckRow } from "@agent-hud/protocol";
import { pendingHookReview } from "../src/settings/agents/steps.ts";

test("pending hook approval follows the client's report and clears after review", () => {
  const id = "codex";
  const instruction = "Review Agent HUD hooks in Codex";
  const report = {
    status: "ready" as const,
    checkedAt: null,
    notice: null,
    unreviewedHooks: ["permissionRequest"],
  };
  const snapshot = snapshotWith({
    mode: "live",
    providers: [provider(id, { accountStatus: report })],
  });
  snapshot.connection.clientHooks = {
    supported: true,
    enabled: true,
    clients: [{ source: id, installed: true, notice: instruction }],
  };
  const check = (state: LaunchCheckRow["state"]): LaunchCheck => ({
    at: snapshot.generatedAt,
    rows: [
      {
        brand: id,
        name: "Codex",
        fitting: "hooks",
        state,
        note: null,
        fix: null,
        after: null,
      },
    ],
  });
  assert.equal(pendingHookReview(snapshot, check("there"), id), instruction);
  assert.equal(pendingHookReview(snapshot, check("added"), id), instruction);
  for (const state of ["off", "failed", "older"] as const) {
    assert.equal(pendingHookReview(snapshot, check(state), id), undefined);
  }
  assert.equal(
    pendingHookReview(snapshot, { at: snapshot.generatedAt, rows: [] }, id),
    undefined,
  );
  assert.equal(
    pendingHookReview({ ...snapshot, mode: "demo" }, check("there"), id),
    undefined,
  );
  report.unreviewedHooks = [];
  assert.equal(pendingHookReview(snapshot, check("there"), id), undefined);
});
