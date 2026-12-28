// Pure sidebar page filtering for Settings: matches page title, description,
// sidebar group heading, and English domain keywords so both localized and
// technical queries jump straight to the right page.

export interface FilterablePage {
  id: string;
  label: string;
  description: string;
  group: string;
}

/** Extra English keywords indexed for each built-in Settings page id. */
export const PAGE_KEYWORDS: Record<string, readonly string[]> = {
  overview: ["status", "health", "issues", "summary", "home"],
  general: [
    "appearance",
    "theme",
    "dark",
    "light",
    "language",
    "locale",
    "startup",
    "autostart",
    "login",
    "silent",
    "wallpaper",
    "background",
    "sound",
    "colorblind",
  ],
  display: [
    "hud",
    "screen",
    "monitor",
    "notch",
    "floating",
    "dock",
    "edge",
    "position",
    "size",
    "glass",
    "acrylic",
    "transparency",
    "opacity",
    "corner",
    "radius",
    "hide",
  ],
  panel: [
    "hover",
    "quota",
    "sessions",
    "agents",
    "order",
    "glass",
    "transparency",
    "surface",
    "layout",
  ],
  agents: [
    "claude",
    "codex",
    "antigravity",
    "gemini",
    "cursor",
    "deepseek",
    "kimi",
    "qoder",
    "trae",
    "opencode",
    "copilot",
    "qwen",
    "glm",
    "minimax",
    "messages",
    "approvals",
    "quota",
    "path",
    "acp",
  ],
  "hooks-settings": ["hooks", "plugins", "mcp", "extensions", "observer"],
  relays: ["api", "relay", "proxy", "endpoint", "key", "balance", "openrouter"],
  prices: [
    "price",
    "pricing",
    "cost",
    "model",
    "plan",
    "subscription",
    "currency",
    "billing",
    "rate",
  ],
  "local-network": ["lan", "phone", "mobile", "pair", "remote", "web", "share"],
  experimental: ["labs", "beta", "preview", "trial", "flags"],
  updates: ["update", "version", "release", "changelog", "beta", "check"],
};

export function filterSidebarPages<T extends FilterablePage>(
  pages: readonly T[],
  query: string,
  groupLabel?: (group: string) => string | null,
): T[] {
  const tokens = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
  if (!tokens.length) return [...pages];
  return pages.filter((page) => {
    const haystack = [
      page.id,
      page.label,
      page.description,
      groupLabel?.(page.group) ?? "",
      ...(PAGE_KEYWORDS[page.id] ?? []),
    ]
      .join(" ")
      .toLowerCase();
    return tokens.every((token) => haystack.includes(token));
  });
}
