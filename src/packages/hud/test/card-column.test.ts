import { test } from "node:test";
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { parseSync, Visitor } from "vite";
import { cardColumn } from "../src/card-column.ts";

const hud = fileURLToPath(new URL("../src/", import.meta.url));

test("a card's column starts at zero, so no line in it widens the card", () => {
  assert.deepEqual(cardColumn(9), {
    display: "grid",
    gridTemplateColumns: "minmax(0, 1fr)",
    gap: 9,
  });
});

// A HUD card has a fixed width and clips what sticks out. A grid that sizes its own column makes it as wide as its
// widest uncut line, which pushed the count, the times and the buttons past the card's edge, so every grid in a
// request or alert card says how wide its columns are.
test("every grid in the request and alert cards sets its columns", () => {
  const files = [
    "RequestActions.tsx",
    ...readdirSync(`${hud}permissions`).map((name) => `permissions/${name}`),
    ...readdirSync(`${hud}alerts`).map((name) => `alerts/${name}`),
  ].filter((name) => name.endsWith(".tsx"));
  const loose: string[] = [];
  for (const name of files) {
    const source = readFileSync(`${hud}${name}`, "utf8");
    const { program, errors } = parseSync(name, source);
    assert.deepEqual(errors, [], name);
    new Visitor({
      ObjectExpression(node) {
        // Check sibling properties only. Another style or a comment cannot give this grid its columns.
        let grid = false;
        for (const property of node.properties) {
          if (property.type !== "Property" || property.computed) continue;
          const { key, value } = property;
          const field =
            key.type === "Identifier"
              ? key.name
              : key.type === "Literal"
                ? key.value
                : null;
          if (field === "gridTemplateColumns") return;
          if (value.type !== "Literal") continue;
          // The fixed-size box centering a single icon holds no line.
          if (field === "placeItems" && value.value === "center") return;
          if (field === "display" && value.value === "grid") grid = true;
        }
        if (grid)
          loose.push(
            name + ":" + source.slice(0, node.start).split("\n").length,
          );
      },
    }).visit(program);
  }
  assert.deepEqual(loose, []);
});
