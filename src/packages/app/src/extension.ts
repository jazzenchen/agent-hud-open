/** What a product built on Agent HUD uses to add its own Settings pages and
 * agent plugin rows to the app. */
export type { AppProps } from "./App";
export type { FooterAction } from "@agent-hud/hud/PanelContext";
export type { AppExtensionPage } from "./settings/pages";
export type {
  NewsEntry,
  NewsItem,
  ProductGuide,
  SettingsStep,
} from "./guide/plan";
export type {
  AgentPluginContext,
  AgentPluginItem,
} from "./settings/agent-plugins/types";
export { PluginControl, ToolSwitchRow } from "./settings/agent-plugins/rows";
export { useOpenSettingsPage } from "./settings/SettingsNavigation";
/** The Settings building blocks, so a product's pages look like the rest. */
export {
  Card,
  Collapsible,
  Column,
  Columns,
  Footnote,
  MoreRows,
  Notice,
  Page,
  Pill,
  Row,
  RowValue,
  Section,
  useText,
  type PillTone,
  type Text,
} from "./settings/SettingsPrimitives";
export { CodeLine, Details, Steps } from "./settings/SettingsSteps";
export {
  LinkButton,
  Menu,
  OpenButton,
  Segments,
  Slide,
  SmallButton,
  ToggleRow,
  Unavailable,
} from "./settings/SettingsControls";
