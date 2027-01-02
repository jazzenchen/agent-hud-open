import { test } from "node:test";
import assert from "node:assert/strict";
import type { Quota } from "@agent-hud/protocol";
import {
  arcPath,
  simpleLogoSize,
  simpleRingSpec,
  simpleSegmentSpec,
  segmentDots,
  usageArcs,
} from "../src/usage-meter/arcs.ts";
import { markWindows, markItems } from "../src/usage-meter/mark-windows.ts";
import { stripMetrics } from "../src/geometry.ts";
import {
  defaultHUDConfig,
  writesNumbers,
  type HUDConfig,
  type HUDVendor,
} from "../src/model.ts";

const spec = { size: 60, width: 5, hole: 30, gap: 3 };

test("Simple separators share the arcs' centreline without touching their round caps", () => {
  for (let size = 12; size <= 60; size++) {
    for (let width = 1; width <= 4; width += 0.5) {
      const box = simpleSegmentSpec(size, width);
      const center = size / 2;
      for (const n of [1, 2, 3, 4]) {
        const arcs = usageArcs("segments", n, box);
        const dots = segmentDots(arcs, box);
        assert.equal(dots.length, n === 1 ? 0 : n);
        for (const [i, dot] of dots.entries()) {
          const arc = arcs[i];
          const radius = Math.hypot(dot.cx - center, dot.cy - center);
          assert.ok(Math.abs(radius - arc.radius) < 1e-8);
          assert.ok(radius + dot.r <= center + 1e-8);
          assert.ok(arc.end > arc.start);
          for (const degrees of [arc.start, arcs[(i + n - 1) % n].end]) {
            const t = (degrees * Math.PI) / 180;
            const distance = Math.hypot(
              dot.cx - center - radius * Math.sin(t),
              dot.cy - center + radius * Math.cos(t),
            );
            assert.ok(distance > dot.r + arc.width / 2 + 0.3);
          }
        }
        if (n === 3) {
          assert.ok(Math.abs(dots[2].cx - center) < 1e-8);
          assert.equal(dots[2].cy, center + arcs[2].radius);
        }
      }
    }
  }
  assert.equal(simpleSegmentSpec(22, 1.5).dotDiameter, 2.15);
  assert.equal(simpleSegmentSpec(38, 1.5).dotDiameter, 2.65);
  assert.deepEqual(segmentDots(usageArcs("segments", 3, spec), spec), []);
});

test("segments split one ring: halves, thirds with one on top, quarters", () => {
  const centres = (n: number) =>
    usageArcs("segments", n, spec).map((a) => (a.start + a.end) / 2);
  assert.deepEqual(centres(2), [0, 180]);
  assert.deepEqual(centres(3), [0, 120, 240]);
  assert.deepEqual(centres(4), [-45, 45, 135, 225]);
  const [one] = usageArcs("segments", 1, spec);
  assert.deepEqual([one.start, one.end], [0, 360]);
  // Round ends leave `gap` clear between two segments.
  const [top, bottom] = usageArcs("segments", 2, spec);
  const clear = ((bottom.start - top.end) * Math.PI * top.radius) / 180;
  assert.ok(Math.abs(clear - (spec.gap + spec.width)) < 1e-9);
});

test("rings run from the outside in and thin out to fit the band", () => {
  const two = usageArcs("rings", 2, spec);
  assert.deepEqual(
    two.map((a) => [a.radius, a.width]),
    [
      [27.5, 5],
      [20, 5],
    ],
  );
  const four = usageArcs("rings", 4, spec);
  const band =
    four[0].radius + four[0].width / 2 - (four[3].radius - four[3].width / 2);
  assert.ok(four[0].width < 5);
  assert.ok(Math.abs(band - (spec.size - spec.hole) / 2) < 1e-9);
  assert.equal(usageArcs("rings", 9, spec).length, 4);
});

test("a Simple mark keeps 55% for its logo until a third ring comes in", () => {
  const size = 22,
    ring = simpleRingSpec(size, 1.5);
  const logo = (n: number) =>
    simpleLogoSize(size, usageArcs("rings", n, ring)) / size;
  assert.equal(logo(1), 0.55);
  assert.equal(logo(2), 0.55);
  assert.ok(logo(3) > 0.44 && logo(3) < 0.48);
  assert.ok(logo(4) > 0.44 && logo(4) < 0.48);
});

test("an arc path is a whole closed ring or one sweep", () => {
  assert.match(
    arcPath(10, { radius: 8 }, 0, 360),
    /^M10 2A8 8 0 1 1 10 18A8 8 0 1 1 10 2Z$/,
  );
  assert.equal(arcPath(10, { radius: 8 }, 0, 90), "M10 2A8 8 0 0 1 18 10");
  assert.equal(arcPath(10, { radius: 8 }, 30, 30), "");
});

const row = (
  id: string,
  account: string,
  used: number | null,
  status: Quota["status"] = "normal",
): Quota => ({
  id,
  vendor: "claude",
  name: id,
  accountId: account,
  account,
  usedPercent: used,
  resetAt: "2099-01-01T00:00:00Z",
  status,
});

test("a mark draws the windows of the account nearest its limit, in the panel's order", () => {
  const quotas = [
    row("a/5h", "a", 12),
    row("a/week", "a", 38),
    row("b/5h", "b", 93, "critical"),
    row("b/week", "b", 71, "warning"),
    row("b/sonnet", "b", 52),
  ];
  assert.deepEqual(
    markWindows({ quotas }).map((q) => q.id),
    ["b/5h", "b/week", "b/sonnet"],
  );
  const layout = {
    blocks: { claude: { hiddenRows: ["b/sonnet"], rows: ["b/week"] } },
  };
  assert.deepEqual(
    markWindows({ quotas }, layout).map((q) => q.id),
    ["b/week", "b/5h"],
  );
  // While every window waits on a failed read, its last reading picks the account.
  const held = quotas.map((q) => ({ ...q, status: "stale" as const }));
  assert.deepEqual(
    markWindows({ quotas: held }).map((q) => q.id),
    ["b/5h", "b/week", "b/sonnet"],
  );
  assert.deepEqual(markWindows({ quotas: [] }), []);
});

test("hiding exhausted meters changes only live, fully spent rows of the chosen account", () => {
  const now = Date.parse("2026-10-01T00:00:00Z");
  const spent = row("spent", "a", 100, "critical");
  const open = row("open", "a", 44);
  const quotas = [spent, open, row("other", "b", 5)];
  const items = (display: "consumed" | "remaining", hide = false) =>
    markItems({ quotas }, display, undefined, now, hide).map(
      (item) => item.percent,
    );
  assert.deepEqual(items("remaining"), [0, 56]);
  assert.deepEqual(items("remaining", true), [56]);
  assert.deepEqual(items("consumed", true), [44]);
  assert.deepEqual(items("consumed"), [100, 44]);
  const visible = (rows: Quota[]) =>
    markWindows({ quotas: rows }, undefined, now, true);
  // A different account, a hidden sibling or an uncertain reading must
  // never cause the last live limit to disappear.
  assert.deepEqual(visible([spent, quotas[2]]), [spent]);
  const layout = { blocks: { claude: { hiddenRows: ["open"] } } };
  assert.deepEqual(markWindows({ quotas }, layout, now, true), [spent]);
  const uncertain = [
    row("unknown", "a", null),
    row("held", "a", 100, "stale"),
    { ...spent, id: "past", resetAt: "2020-01-01T00:00:00Z" },
  ];
  assert.deepEqual(visible([spent, ...uncertain]), [spent, ...uncertain]);
  assert.deepEqual(visible([spent, ...uncertain, open]), [...uncertain, open]);
  const almost = row("almost", "a", 99.9999, "critical");
  assert.deepEqual(visible([almost, open]), [almost, open]);
  assert.deepEqual(visible([spent, { ...spent, id: "also" }]).length, 2);
  const more = ["a", "b", "c", "d"].map((id) => row(id, "a", 20));
  assert.deepEqual(visible([spent, ...more]), more);
  assert.deepEqual(visible([{ ...spent, usedPercent: 0 }, open]).length, 2);
});

test("ring sizing uses the same visible window count as the mark", () => {
  const quotas = [row("a", "a", 100), row("b", "a", 100), row("c", "a", 25)];
  const metrics = (hideExhaustedMeters: boolean) =>
    stripMetrics(
      {
        ...defaultHUDConfig,
        mode: "simple",
        simpleStyle: "rings",
        simpleSize: 22,
        ringWidth: 1.5,
        showsNumbers: false,
        hideExhaustedMeters,
      },
      [{ quotas }] as HUDVendor[],
    );
  assert.ok(metrics(false).logo < metrics(true).logo);
  assert.equal(metrics(true).logo, Math.round(22 * 0.55));
});

test("stale marks keep their arc in grey while passed resets draw an empty ring", () => {
  const quotas = [
    { ...row("stale", "a", 90, "stale") },
    {
      ...row("expired", "a", 100, "critical"),
      resetAt: "2000-01-01T00:00:00Z",
    },
    {
      ...row("expired-stale", "a", 85, "stale"),
      resetAt: "2000-01-01T00:00:00Z",
    },
    row("live", "a", 40),
  ];
  assert.deepEqual(
    markItems({ quotas }, "consumed", undefined, Date.now()).map(
      (item) => item.percent,
    ),
    [90, null, null, 40],
  );
  assert.deepEqual(
    markItems(
      { quotas: quotas.slice(0, 3) },
      "remaining",
      undefined,
      Date.now(),
    ).map((item) => item.percent),
    [10, null, null],
  );
});

test("a small Simple mark keeps its logo under the thickest ring", () => {
  const logo = (size: number, width: number) =>
    simpleLogoSize(size, usageArcs("segments", 3, simpleRingSpec(size, width)));
  // At 12 pt a 4 pt ring is held to a fifth of the mark, leaving half of it.
  assert.ok(logo(12, 4) >= 6, `${logo(12, 4)}`);
  // From 20 pt up every ring width is drawn as chosen.
  assert.equal(simpleRingSpec(20, 4).width, 4);
  assert.equal(simpleRingSpec(60, 4).width, 4);
});

test("a Simple dock of logos alone draws them as a Notch out of the notch does, off its edge", () => {
  const three = [{}, {}, {}] as HUDVendor[];
  const dock = (config: Partial<HUDConfig>) =>
    stripMetrics(
      { ...defaultHUDConfig, mode: "simple", simpleSize: 30, ...config },
      three,
    );
  for (const edge of ["top", "right"] as const) {
    const logos = dock({ edge, simpleStyle: "logos", showsNumbers: true });
    const bare = dock({ edge, notchDocked: true, notchLogos: true });
    // No ring, bar or number: the logo is the whole mark, at the bare size.
    assert.equal(logos.mark, logos.logo);
    assert.equal(logos.logo, bare.logo);
    assert.equal(logos.bar, 0);
    assert.equal(logos.label, 0);
    assert.deepEqual(logos.padding, bare.padding);
    assert.deepEqual(logos.centers, bare.centers);
    // The dock keeps its 3 pt off the edge; the Notch out of it is flush.
    const across = edge === "top" ? "height" : "width";
    assert.equal(logos[across], bare[across] + 3);
  }
  // Size and spacing still set the logos and the gap between them.
  const small = dock({ simpleStyle: "logos", simpleSize: 20 });
  const roomy = dock({
    simpleStyle: "logos",
    simpleSize: 20,
    simpleGapScale: 0.6,
  });
  assert.ok(small.logo < dock({ simpleStyle: "logos" }).logo);
  assert.ok(roomy.gap > small.gap);
  assert.equal(
    writesNumbers({ simpleStyle: "logos", showsNumbers: true }),
    false,
  );
  assert.equal(
    writesNumbers({ simpleStyle: "numbers", showsNumbers: false }),
    true,
  );
  assert.equal(
    writesNumbers({ simpleStyle: "bars", showsNumbers: true }),
    true,
  );
});
