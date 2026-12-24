import type { ReactNode } from "react";
import type {
  PanelLayout,
  PanelSurface,
  SourcePreferences,
} from "@agent-hud/protocol";
import type { NativeHUDMonitor } from "./lib/use-hud-geometry";
import { useT } from "@agent-hud/ui/format-context";
import { LoadingState } from "./LoadingState";
import type { AgentPluginItem } from "./settings/agent-plugins/types";
import { DisplayPane } from "./settings/DisplayPane";
import { PanelPane } from "./settings/PanelPane";
import { ExperimentalPane } from "./settings/ExperimentalPane";
import { GeneralPane } from "./settings/GeneralPane";
import { OverviewPane } from "./settings/OverviewPane";
import { LocalNetworkPane } from "./settings/LocalNetworkPane";
import { PricesPane } from "./settings/PricesPane";
import { HooksSettings } from "./settings/HooksSettings";
import { AgentsPage } from "./settings/brands/AgentsPage";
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
  hasHudOverrides,
  hasPanelSurfaceOverrides,
  ownPanelSurface,
  agent,
  statusRows,
}: {
  page: string;
  settingsProps: SettingsPaneProps;
  ready: boolean;
  selectedId: string;
  monitors: NativeHUDMonitor[];
  selectScreen: (id: string) => void;
  layout: PanelLayout;
  onLayout: (layout: PanelLayout) => Promise<unknown>;
  hasHudOverrides?: boolean;
  hasPanelSurfaceOverrides?: boolean;
  ownPanelSurface?: PanelSurface;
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
  /** On the Overview, the product's rows of its running card. */
  statusRows?: ReactNode;
}) {
  const t = useT();
  if (page === "overview")
    return (
      <OverviewPane
        {...settingsProps}
        layout={layout}
        statusRows={statusRows}
      />
    );
  if (page === "general") return <GeneralPane {...settingsProps} />;
  if (page === "prices") return <PricesPane {...settingsProps} />;
  if (page === "relays") return <RelaysPane {...settingsProps} />;
  if (page === "hooks-settings") return <HooksSettings {...settingsProps} />;
  if (page === "agents")
    return (
      <AgentsPage
        key={agent ?? ""}
        open={agent}
        snapshot={settingsProps.snapshot}
        action={settingsProps.action}
        layout={layout}
        onLayout={onLayout}
      />
    );
  if (page === "local-network") return <LocalNetworkPane {...settingsProps} />;
  if (page === "updates") return <UpdatesPane {...settingsProps} />;
  if (page === "experimental")
    return <ExperimentalPane {...settingsProps} section={agent} />;
  if (page === "display" || page === "panel") {
    if (!ready || !selectedId)
      return <LoadingState label={t("Reading displays…")} />;
    if (page === "panel") {
      return (
        <PanelPane
          key={selectedId}
          {...settingsProps}
          layout={layout}
          onLayout={onLayout}
          monitors={monitors}
          selectedScreenId={selectedId}
          onSelectScreen={selectScreen}
          hasPanelSurfaceOverrides={hasPanelSurfaceOverrides}
          ownPanelSurface={ownPanelSurface}
        />
      );
    }
    return (
      <DisplayPane
        key={selectedId}
        {...settingsProps}
        layout={layout}
        onLayout={onLayout}
        monitors={monitors}
        selectedScreenId={selectedId}
        onSelectScreen={selectScreen}
        hasHudOverrides={hasHudOverrides}
      />
    );
  }
  return null;
}
