// The Settings window's pages: the built-in ones and their sidebar groups,
// and where a product's own pages go among them.
import type { ReactNode } from "react";
import {
  Coins,
  Cable,
  LayoutDashboard,
  Download,
  FlaskConical,
  MessagesSquare,
  Monitor,
  Network,
  PanelTop,
  Puzzle,
  Settings2,
  Waypoints,
} from "lucide-react";
import type { Snapshot } from "@agent-hud/protocol";
import { isChinese, type Language, type Translate } from "@agent-hud/ui/format";

/** Sidebar groups, top to bottom; a gap separates them. */
export const pageGroups = [
  "app",
  "display",
  "agents",
  "devices",
  "about",
] as const;
export type PageGroup = (typeof pageGroups)[number];
/** The heading over a sidebar group that has one. */
export function groupTitle(group: PageGroup, t: Translate): string | null {
  return group === "agents"
    ? t("Agents")
    : group === "display"
      ? t("HUD display")
      : group === "devices"
        ? t("Remote")
        : null;
}
const builtInPages = (
  t: Translate,
): {
  id: string;
  label: string;
  icon: typeof Settings2;
  color: string;
  description: string;
  group: PageGroup;
}[] => [
  {
    // Where Settings opens (owner, 2026-12-12): what needs the person, and
    // where each part stands.
    id: "overview",
    label: t("Overview"),
    icon: LayoutDashboard,
    color: "#5856d6",
    description: t("Where Agent HUD stands, and what needs you."),
    group: "app",
  },
  {
    id: "general",
    label: t("General"),
    icon: Settings2,
    color: "#8e8e93",
    description: t("Appearance, language and startup."),
    group: "app",
  },
  {
    // The resting HUD; its id stays "display" for links and the guide.
    id: "display",
    label: "HUD",
    icon: Monitor,
    color: "#7c65e8",
    description: t("How the HUD looks on each screen, and what it shows."),
    group: "display",
  },
  {
    id: "panel",
    label: t("Panel"),
    icon: PanelTop,
    color: "#5856d6",
    description: t("What the panel shows when it opens."),
    group: "display",
  },
  {
    // Messages and Quota, one page since 2026-12-12: each agent's row and
    // its own page hold both.
    id: "agents",
    label: t("Agents"),
    icon: MessagesSquare,
    color: "#30b0c7",
    description: t(
      "What Agent HUD does with each agent: messages, approvals and quota.",
    ),
    group: "agents",
  },
  {
    id: "hooks-settings",
    label: "Hooks & Plugins",
    icon: Cable,
    color: "#5856D6",
    description: t("Manage hooks and plugins for installed agents."),
    group: "agents",
  },
  {
    // The APIs and relays the person added, one per address.
    id: "relays",
    label: "API",
    icon: Waypoints,
    color: "#ff9500",
    description: t(
      "The APIs and relays your agents go through, and their balances.",
    ),
    group: "agents",
  },
  {
    // A sub-menu of Agents (owner, 2026-12-05).
    id: "prices",
    label: t("Prices"),
    icon: Coins,
    color: "#8e8e93",
    description: t("What each model costs. Set your own when it is wrong."),
    group: "agents",
  },
  {
    // What paired phones read: quota and token usage, never sessions.
    id: "local-network",
    label: t("Local Network"),
    icon: Network,
    color: "#5e5ce6",
    description: t("Share quota and token usage with paired phones."),
    group: "devices",
  },
  {
    // Features still being tried out, with their switches.
    id: "experimental",
    label: t("Experimental"),
    icon: FlaskConical,
    color: "#af52de",
    description: t(
      "Features still being tried out. They may change or go away.",
    ),
    group: "about",
  },
  {
    id: "updates",
    label: t("Updates"),
    icon: Download,
    color: "#007aff",
    description: t("Agent HUD updates and beta releases."),
    group: "about",
  },
];

export interface AppExtensionPage {
  id: string;
  title: string;
  icon?: ReactNode;
  color?: string;
  description?: string;
  /** The title and description in Chinese (transitional, until products
   * use catalogs). Without it, `title` and `description` are catalog keys. */
  zh?: [string, string];
  /** Built-in page id this page takes the place of, in its slot. */
  replaces?: string;
  /** Built-in page id whose foot this page's sections join (a feature still
   * being tried out, under Experimental). On "overview" it gives rows of the
   * Overview's running card instead. It gets no sidebar row of its own. */
  joins?: string;
  /** Sidebar group of a page that replaces none; the last group if unset. */
  group?: PageGroup;
  /** Page id this page goes right before, within its group. */
  before?: string;
  render(context: {
    snapshot: Snapshot | null;
    request: (method: string, params?: unknown) => Promise<unknown>;
    /** The part of the page a link named ("remote/browser" gives
     * "browser"), for the page to bring into view; null for the page's top. */
    section?: string | null;
  }): ReactNode;
}
type SidebarPage = {
  id: string;
  label: string;
  icon: typeof Settings2;
  color: string;
  description: string;
  group: PageGroup;
  customIcon?: ReactNode;
};
/** The sidebar's pages in order, in the interface language: a product page
 * that replaces a built-in one takes its slot; the others join their group,
 * before the page they name or at the group's end. */
export function sidebarPages(
  extensionPages: AppExtensionPage[],
  t: Translate,
  language: Language,
): SidebarPage[] {
  const chinese = (page: AppExtensionPage) =>
    isChinese(language) ? page.zh : undefined;
  const list: SidebarPage[] = builtInPages(t).map((page) => {
    const replacement = extensionPages.find(
      (item) => item.replaces === page.id,
    );
    return replacement
      ? {
          id: replacement.id,
          label: chinese(replacement)?.[0] ?? t(replacement.title),
          icon: page.icon,
          color: replacement.color ?? page.color,
          description:
            chinese(replacement)?.[1] ??
            (replacement.description
              ? t(replacement.description)
              : page.description),
          group: page.group,
          customIcon: replacement.icon,
        }
      : { ...page };
  });
  for (const page of extensionPages) {
    if (page.replaces || page.joins) continue;
    const entry: SidebarPage = {
      id: page.id,
      label: chinese(page)?.[0] ?? t(page.title),
      icon: Puzzle,
      color: page.color ?? "#7474d4",
      description:
        chinese(page)?.[1] ?? (page.description ? t(page.description) : ""),
      group: page.group ?? pageGroups[pageGroups.length - 1],
      customIcon: page.icon,
    };
    const before = page.before
      ? list.findIndex((item) => item.id === page.before)
      : -1;
    if (before >= 0) {
      list.splice(before, 0, { ...entry, group: list[before].group });
      continue;
    }
    let last = -1;
    list.forEach((item, index) => {
      if (pageGroups.indexOf(item.group) <= pageGroups.indexOf(entry.group))
        last = index;
    });
    list.splice(last + 1, 0, entry);
  }
  return list;
}
