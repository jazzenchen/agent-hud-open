// Where a control of an agent's own sits in the row, column or grid that
// holds it.
import { test } from "node:test";
import assert from "node:assert/strict";
import { placing } from "../src/panel/custom/placing.ts";

test("a width in a row is the control's fixed share of it", () => {
  for (const shares of [true, false])
    assert.deepEqual(placing(130, "row", shares), {
      flex: "0 0 130px",
      width: 130,
      minWidth: 0,
      maxWidth: "100%",
    });
});

// A column's main axis is vertical: a flex basis of the width drew a row 130
// points wide 130 points tall.
test("a width in a column, a grid or the panel leaves the height alone", () => {
  for (const parent of ["column", "grid", "panel"])
    for (const shares of [true, false])
      assert.deepEqual(placing(130, parent, shares), {
        width: 130,
        minWidth: 0,
        maxWidth: "100%",
      });
});

test("without a width only what shares a row's room is placed", () => {
  assert.deepEqual(placing(undefined, "row", true), {
    flex: "1 1 0",
    minWidth: 0,
  });
  assert.equal(placing(undefined, "row", false), null);
  for (const parent of ["column", "grid", "panel"])
    assert.equal(placing(undefined, parent, true), null);
});
