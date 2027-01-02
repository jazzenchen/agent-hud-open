/** Components/AgentLogo.swift and Core/Models/Catalog/VendorMark.swift, shared by every UI surface. */
export const ORIGINAL_ARTWORK_FILES = {
  Claude: "claude",
  ChatGPT: "chatgpt",
  Antigravity: "antigravity",
  "Gemini Desktop": "gemini",
  DeepSeek: "deepseek",
  Grok: "grok",
  "Grok Bot": "grok-bot",
  Cursor: "cursor",
  OpenCode: "opencode",
  "OpenCode-dark": "opencode-dark",
  Kimi: "kimi",
  GLM: "glm",
  Pi: "pi",
  "GitHub Copilot": "copilot",
  OpenClaw: "openclaw",
  Hermes: "hermes",
  ZCode: "zcode",
  CodeBuddy: "codebuddy",
  "CodeBuddy CN": "codebuddy",
  WorkBuddy: "workbuddy",
  "WorkBuddy International": "workbuddy",
  Qwen: "qwen",
  Qoder: "qoder",
  "Qoder-dark": "qoder-dark",
  "Qoder CN": "qoder",
  QoderWork: "qoder",
  Devin: "devin",
  MiniMax: "minimax",
  "MiniMax Code": "minimax",
  "Volcengine Ark": "ark",
  "Kilo Code": "kilocode",
  "MiMo Code": "xiaomimimo",
  // Not from the original app: LobeHub's static PNGs 2.6.0 (MIT), `light/`.
  Cline: "cline",
  "Roo Code": "roo-code",
  Goose: "goose",
  TRAE: "trae",
  "TRAE CN": "trae",
  TeleAgent: "teleagent",
} as const;
type OriginalVendor = keyof typeof ORIGINAL_ARTWORK_FILES;
const vendors: Readonly<Record<string, OriginalVendor>> = {
  claude: "Claude",
  openai: "ChatGPT",
  antigravity: "Antigravity",
  gemini: "Gemini Desktop",
  deepseek: "DeepSeek",
  grok: "Grok",
  "grok-bot": "Grok Bot",
  cursor: "Cursor",
  opencode: "OpenCode",
  kimi: "Kimi",
  glm: "GLM",
  pi: "Pi",
  copilot: "GitHub Copilot",
  openclaw: "OpenClaw",
  hermes: "Hermes",
  zcode: "ZCode",
  codebuddy: "CodeBuddy",
  "codebuddy-cn": "CodeBuddy CN",
  workbuddy: "WorkBuddy",
  "workbuddy-intl": "WorkBuddy International",
  qwen: "Qwen",
  qoder: "Qoder",
  "qoder-cn": "Qoder CN",
  "qoder-work": "QoderWork",
  devin: "Devin",
  minimax: "MiniMax",
  "minimax-code": "MiniMax Code",
  ark: "Volcengine Ark",
  kilo: "Kilo Code",
  mimocode: "MiMo Code",
  cline: "Cline",
  "roo-code": "Roo Code",
  goose: "Goose",
  trae: "TRAE",
  "trae-cn": "TRAE CN",
  teleagent: "TeleAgent",
};
const templates: ReadonlySet<OriginalVendor> = new Set([
  "Grok",
  "Cursor",
  "Kimi",
  "Pi",
  "GitHub Copilot",
  "Hermes",
  "ZCode",
  "Kilo Code",
  "MiMo Code",
  "Cline",
  "Roo Code",
  "Goose",
  "TRAE",
  "TRAE CN",
]);
const normalize = (source: string) =>
  source
    .trim()
    .toLowerCase()
    .replace(/[\s_]+/g, "-");
const aliases: Readonly<Record<string, string>> = {
  "claude-code": "claude",
  anthropic: "claude",
  chatgpt: "openai",
  codex: "openai",
  "codex-cli": "openai",
  "github-copilot": "copilot",
  "grok-cli": "grok",
  "grok-build": "grok",
  "volcengine-ark": "ark",
  "opencode-go": "opencode",
  "opencode-dark": "opencode",
  qoderwork: "qoder-work",
  "qoder-dark": "qoder",
  "workbuddy-international": "workbuddy-intl",
};
/** Migrated sessions keep the Cursor address. Only the mark follows the client. */
export function sessionArtworkSource(session: {
  source: string;
  clientId?: string;
  client?: string | null;
}): string {
  const client = session.clientId ?? normalize(session.client ?? "");
  return session.source === "cursor" && client === "grok-build"
    ? client
    : session.source;
}
export function agentArtworkKey(source: string): string {
  const key = normalize(source);
  return aliases[key] ?? key;
}
/** Vendors with no mark yet, shown with the generic icon: their own names. */
const unmarked: Readonly<Record<string, string>> = {
  droid: "Factory Droid",
};
export function agentVendorName(source: string): string {
  const key = agentArtworkKey(source);
  return key === "openai"
    ? "OpenAI"
    : (vendors[key] ?? unmarked[key] ?? source);
}
const asset = (file: string) =>
  new URL(`./assets/${file}.png`, import.meta.url).href;

const SAFE_CUSTOM_ICON_DATA_URL =
  /^data:image\/(?:png|webp);base64,[A-Za-z0-9+/=]+$/i;
const MAX_CUSTOM_ICON_URL_BYTES = 90_000;

let customIcons: Readonly<Record<string, string>> = {};
let customIconsVersion = 0;
const customIconListeners = new Set<() => void>();

export function isValidCustomAgentIcon(value: unknown): value is string {
  return (
    typeof value === "string" &&
    value.length <= MAX_CUSTOM_ICON_URL_BYTES &&
    SAFE_CUSTOM_ICON_DATA_URL.test(value)
  );
}

export function setCustomAgentIcons(
  icons?: Readonly<Record<string, string>> | null,
): void {
  const next: Record<string, string> = {};
  if (icons) {
    for (const [rawKey, value] of Object.entries(icons)) {
      if (isValidCustomAgentIcon(value)) {
        next[agentArtworkKey(rawKey)] = value;
      }
    }
  }
  const prevKeys = Object.keys(customIcons);
  const nextKeys = Object.keys(next);
  if (
    prevKeys.length === nextKeys.length &&
    nextKeys.every((key) => customIcons[key] === next[key])
  ) {
    return;
  }
  customIcons = next;
  customIconsVersion += 1;
  for (const listener of customIconListeners) listener();
}

export function getCustomAgentIconsVersion(): number {
  return customIconsVersion;
}

export function subscribeCustomAgentIcons(listener: () => void): () => void {
  customIconListeners.add(listener);
  return () => customIconListeners.delete(listener);
}

export interface AgentArtwork {
  key: string;
  vendor: OriginalVendor | string;
  file: string;
  url: string;
  template: boolean;
  /** Template foreground or the source's fixed OpenAI brand tint; null preserves every source pixel. */
  tint: string | null;
}
export function agentArtwork(
  source: string,
  light = false,
): AgentArtwork | null {
  const key = agentArtworkKey(source);
  let vendor = vendors[key];
  if (!vendor) {
    const customUrl = customIcons[key];
    if (!customUrl) return null;
    return {
      key,
      vendor: source,
      file: key,
      url: customUrl,
      template: false,
      tint: null,
    };
  }
  let file: string = ORIGINAL_ARTWORK_FILES[vendor];
  if (!light && (file === "opencode" || file === "qoder")) {
    file = `${file}-dark`;
    if (vendor === "OpenCode" || vendor === "Qoder") vendor = `${vendor}-dark`;
  }
  const template = templates.has(vendor);
  return {
    key,
    vendor,
    file,
    url: asset(file),
    template,
    tint:
      vendor === "ChatGPT"
        ? "#10a37f"
        : template
          ? light
            ? "#1d1d1f"
            : "#ffffff"
          : null,
  };
}
export const originalArtworkVendors = Object.keys(ORIGINAL_ARTWORK_FILES)
  .filter((vendor) => !vendor.endsWith("-dark"))
  .sort();
