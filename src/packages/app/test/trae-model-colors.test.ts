import assert from "node:assert/strict";
import { test } from "node:test";
import type { StatisticsBucket } from "@agent-hud/protocol";
import { modelColors } from "../src/statistics/model-colors.ts";
import { usageBars } from "../src/statistics/usage-bars.ts";

const auto = "trae-cn-model:Auto";
const named = "trae-cn-model:DeepSeek-V4.1-Flash";
const other = "deepseek-model:DeepSeek-V4.1-Flash";
const catalog = [auto, named, other].map((id) => ({ id }));

test("TRAE chart and legend distinguish the original hash collision, even when filtered", () => {
  const color = modelColors(catalog);
  assert.equal(color(auto), "#60a5fa");
  assert.equal(color(named), "#fb923c");
  assert.equal(color(other), modelColors()(other));
  for (const id of [auto, named]) {
    assert.equal(modelColors([...catalog].reverse())(id), color(id));
    assert.equal(modelColors([{ id }])(id), color(id));
  }
  for (const ids of [[auto, named], [named], [named, auto]]) {
    const models = Object.fromEntries(
      ids.map((id) => [id, id === auto ? 70 : 30]),
    );
    const bucket = {
      models,
      selectedTokens: ids.length === 2 ? 100 : 30,
    } as StatisticsBucket;
    const [bar] = usageBars(
      [bucket],
      {
        from: 0,
        to: 1,
        start: 0,
        end: 1,
        columns: [{ start: 0, end: 1, partial: false }],
      },
      100,
      ids.map((id) => ({ id, color: color(id) })),
    );
    assert.deepEqual(
      bar.segments.map((s) => s.color),
      ids.map(color),
    );
    assert.equal(
      bar.segments.reduce((n, s) => n + s.ratio, 0),
      bar.totalRatio,
    );
  }
});

test("the TRAE palette is assigned by identity independently of usage rank", () => {
  const entries = [
    auto,
    named,
    ...Array.from({ length: 8 }, (_, i) => "trae-cn-model:test-" + i),
  ];
  const colors = modelColors(entries.map((id) => ({ id })));
  const reversed = modelColors(entries.toReversed().map((id) => ({ id })));
  assert.deepEqual(entries.map(colors), entries.map(reversed));
  assert.equal(new Set(entries.map(colors)).size, entries.length);
});
