import assert from "node:assert/strict";
import test from "node:test";
import {
  filterSidebarPages,
  type FilterablePage,
} from "../src/settings/pages-filter.ts";

const PAGES: FilterablePage[] = [
  {
    id: "overview",
    label: "Overview",
    description: "Where Agent HUD stands, and what needs you.",
    group: "app",
  },
  {
    id: "general",
    label: "General",
    description: "Appearance, language and startup.",
    group: "app",
  },
  {
    id: "display",
    label: "HUD",
    description: "How the HUD looks on each screen, and what it shows.",
    group: "display",
  },
  {
    id: "agents",
    label: "Agents",
    description:
      "What Agent HUD does with each agent: messages, approvals and quota.",
    group: "agents",
  },
  {
    id: "prices",
    label: "Prices",
    description: "What each model costs. Set your own when it is wrong.",
    group: "agents",
  },
];

test("empty or whitespace query returns all pages unchanged", () => {
  assert.deepEqual(
    filterSidebarPages(PAGES, "   ").map((p) => p.id),
    PAGES.map((p) => p.id),
  );
});

test("matches page labels, descriptions, group headings, and domain keywords", () => {
  assert.deepEqual(
    filterSidebarPages(PAGES, "wallpaper").map((p) => p.id),
    ["general"],
  );
  assert.deepEqual(
    filterSidebarPages(PAGES, "gemini").map((p) => p.id),
    ["agents"],
  );
  assert.deepEqual(
    filterSidebarPages(PAGES, "subscription currency").map((p) => p.id),
    ["prices"],
  );
  assert.deepEqual(
    filterSidebarPages(PAGES, "HUD display", (group) =>
      group === "display" ? "HUD display" : null,
    ).map((p) => p.id),
    ["display"],
  );
});

test("matches localized labels and returns empty list on unmatched query", () => {
  const localized: FilterablePage[] = [
    {
      id: "general",
      label: "通用",
      description: "外观、语言和启动。",
      group: "app",
    },
    {
      id: "prices",
      label: "价格",
      description: "每个模型的费用。",
      group: "agents",
    },
  ];
  assert.deepEqual(
    filterSidebarPages(localized, "启动").map((p) => p.id),
    ["general"],
  );
  assert.deepEqual(
    filterSidebarPages(localized, "nonexistent-setting-xyz").map((p) => p.id),
    [],
  );
});
