// The tour's steps in Settings (owner, 2026-12-12): the Overview, how
// approvals go, the agents and how to review automatic setup.
// A product build adds its own after these (`ProductGuide.steps`), before the Star.
import type { SettingsStep } from "./plan";

/** Marks English text as a catalog key; the guide translates it where it
 * shows it. */
const t = (key: string) => key;

export const openSettingsSteps: SettingsStep[] = [
  {
    // What needs the person while something does, else how Agent HUD runs.
    id: "overview-page",
    page: "overview",
    anchor: "overview-problems overview-status",
    title: t("Start here"),
    body: t(
      "Where each part stands. When something needs you, such as an agent whose sign-in ended, it comes first here.",
    ),
  },
  {
    id: "approvals",
    page: "agents",
    anchor: "approvals",
    title: t("How approvals go"),
    body: t(
      "Agents ask before they run a command or change a file. Ask every time and you approve on the HUD; Allow automatically and they go on without you.",
    ),
  },
  {
    id: "agents-page",
    page: "agents",
    anchor: "agents-list",
    title: t("Your agents"),
    body: t(
      "A row each, with its quota and its switch. Open one to choose its app and which accounts the panel shows.",
    ),
  },
  {
    id: "agent-integrations",
    page: "hooks-settings",
    anchor: "agent-integrations",
    title: "Hooks & Plugins",
    body: t(
      "At launch, Agent HUD can add hooks, plugins and MCP tools for live status, approvals and messages. Review them here. Before uninstalling, choose Remove all integrations to clean up and pause setup.",
    ),
  },
];
