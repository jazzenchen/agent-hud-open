import { test } from "node:test";
import assert from "node:assert/strict";
import { shownBodyHeight } from "../src/scene/shown-height.ts";

test("the panel on show gives its natural height once it has its final width", () => {
  assert.equal(
    shownBodyHeight(
      { body: { width: 738, height: 212 }, scroll: 150, sections: 150 },
      738,
    ),
    212,
  );
});

test("what the panel's middle hides behind the footer is added back (Open #116)", () => {
  // Held to a frame 40 points short: the sections stand 40 points taller
  // than the middle that shows them.
  assert.equal(
    shownBodyHeight(
      { body: { width: 738, height: 172 }, scroll: 110, sections: 150 },
      738,
    ),
    212,
  );
});

test("while the panel still grows to its width, the copy keeps the height", () => {
  assert.equal(
    shownBodyHeight(
      { body: { width: 420.5, height: 260 }, scroll: 198, sections: 198 },
      738,
    ),
    null,
  );
  assert.equal(
    shownBodyHeight(
      { body: { width: 737.8, height: 212 }, scroll: 150, sections: 150 },
      738,
    ),
    212,
  );
});
