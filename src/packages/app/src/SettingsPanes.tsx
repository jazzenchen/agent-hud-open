import type { PanelLayout, SourcePreferences } from "@agent-hud/protocol";
import type { NativeHUDMonitor } from "./lib/use-hud-geometry";
import { useT } from "@agent-hud/ui/format-context";
import { LoadingState } from "./LoadingState";
import type { AgentPluginItem } from "./settings/agent-plugins/types";
import { DisplayPane } from "./settings/DisplayPane";
import { PanelPane } from "./settings/PanelPane";
import { ExperimentalPane } from "./settings/ExperimentalPane";
import { GeneralPane } from "./settings/GeneralPane";
import { LocalNetworkPane } from "./settings/LocalNetworkPane";
import { PricesPane } from "./settings/PricesPane";
import { MessagesPage } from "./settings/brands/MessagesPage";
import { QuotaPage } from "./settings/brands/QuotaPage";
import { RelaysPane } from "./settings/RelaysPane";
import { UpdatesPane } from "./settings/UpdatesPane";
import type { SettingsPaneProps } from "./settings/SettingsPrimitives";

export default function SettingsPane({
  page,
  settingsProps,
  ready,
  selectedId,
  monitors,
  selectScreen,
  layout,
  onLayout,
  agent,
}: {
  page: string;
  settingsProps: SettingsPaneProps;
  ready: boolean;
  selectedId: string;
  monitors: NativeHUDMonitor[];
  selectScreen: (id: string) => void;
  layout: PanelLayout;
  onLayout: (layout: PanelLayout) => Promise<unknown>;
  preferences: Record<string, SourcePreferences>;
  onPreferences: (source: string, patch: SourcePreferences) => Promise<unknown>;
  agentPlugins?: AgentPluginItem[];
  request: (method: string, params?: unknown) => Promise<unknown>;
  // What the earlier Agents page took, and no page reads now: an agent's
  // own preferences, the sections another product adds to an agent, and
  // its requests. Kept so that callers need no change until that page's
  // parts are placed in the new ones.
  /** On Agents, the client whose page a link opened. */
  agent?: string | null;
}) {
  const t = useT();
  if (page === "general") return <GeneralPane {...settingsProps} />;
  if (page === "prices") return <PricesPane {...settingsProps} />;
  if (page === "relays") return <RelaysPane {...settingsProps} />;
  if (page === "messages")
    return (
      <MessagesPage
        key={agent ?? ""}
        open={agent}
        snapshot={settingsProps.snapshot}
        action={settingsProps.action}
      />
    );
  if (page === "quota")
    return (
      <QuotaPage
        key={agent ?? ""}
        open={agent}
        snapshot={settingsProps.snapshot}
        action={settingsProps.action}
        active={settingsProps.active}
        layout={layout}
        onLayout={onLayout}
      />
    );
  if (page === "local-network") return <LocalNetworkPane {...settingsProps} />;
  if (page === "updates") return <UpdatesPane {...settingsProps} />;
  if (page === "experimental") return <ExperimentalPane {...settingsProps} />;
  if (page === "display" || page === "panel") {
    if (!ready || !selectedId)
      return <LoadingState label={t("Reading displays…")} />;
    const Pane = page === "panel" ? PanelPane : DisplayPane;
    return (
      <Pane
        key={selectedId}
        {...settingsProps}
        layout={layout}
        onLayout={onLayout}
        monitors={monitors}
        selectedScreenId={selectedId}
        onSelectScreen={selectScreen}
      />
    );
  }
  return null;
}
