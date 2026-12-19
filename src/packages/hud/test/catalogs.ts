// Load the same catalogs as the HUD, without Vite or a browser.
import english from "@agent-hud/protocol/locales/en.json" with { type: "json" };
import chinese from "@agent-hud/protocol/locales/zh-Hans.json" with { type: "json" };
import { addCatalog } from "@agent-hud/ui/format";

addCatalog("en", english);
addCatalog("zh-Hans", chinese);

export const en = {
  language: "en" as const,
  calendar: { timeZone: "UTC", firstWeekday: 1 },
};
export const zh = {
  language: "zh-Hans" as const,
  calendar: { timeZone: "UTC", firstWeekday: 2 },
};
