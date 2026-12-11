/* Settings → Overview, the page Settings opens on (owner, 2026-12-12): what
 * needs the person first, then each part in a card that says where it
 * stands and leads to its page: the agents, the HUD. A product adds cards of
 * its own at the page's foot (Remote, in the private app: `joins:
 * "overview"`). */
import type { PanelLayout } from "@agent-hud/protocol";
import { emit } from "@tauri-apps/api/event";
import { useT } from "@agent-hud/ui/format-context";
import { guideEvents } from "../guide/use-hud-guide";
import { AgentLogo } from "./AgentLogo";
import { agentItems } from "./brands/agent-items";
import { useBrandRows } from "./brands/use-brand-rows";
import { useLaunchCheck } from "./brands/use-launch-check";
import { LinkButton, SmallButton } from "./SettingsControls";
import { useOpenSettingsPage } from "./SettingsNavigation";
import {
  Page,
  Row,
  Section,
  type SettingsPaneProps,
} from "./SettingsPrimitives";

/** How many agents the card names; the rest are a link away. */
const SHOWN = 6;

export function OverviewPane({
  snapshot,
  action,
  config,
  layout,
}: SettingsPaneProps & { layout: PanelLayout }) {
  const t = useT();
  const open = useOpenSettingsPage();
  const found = useBrandRows(snapshot, action);
  const launch = useLaunchCheck();
  const items = agentItems(
    t,
    snapshot,
    layout,
    found.rows ?? [],
    launch.check,
  ).filter((item) => !item.absent);
  const problems = items.filter((item) => item.dot === "orange");
  const ready = items.filter((item) => item.dot === "green");
  // Those that need the person first, then the rest as the Agents page lists them.
  const shown = [...problems, ...items.filter((item) => item.dot !== "orange")]
    .filter((item) => item.on !== false)
    .slice(0, SHOWN);
  const go = (page: string) => open && (() => open(page));
  const dot = (tone: string) => (
    <span className={`brand-dot is-${tone}`} aria-hidden />
  );
  return (
    <Page>
      <Section
        title={
          problems.length
            ? t("Needs your attention · {{count}}", { count: problems.length })
            : t("Needs your attention")
        }
      >
        {found.loading ? (
          <Row muted title={t("Checking…")} />
        ) : problems.length ? (
          problems.map((item) => (
            <Row
              key={item.id}
              icon={dot("orange")}
              title={item.name}
              subtitle={item.dotLabel}
            >
              {open && (
                <SmallButton onClick={() => open(`agents/${item.id}`)}>
                  {t("Open")}
                </SmallButton>
              )}
            </Row>
          ))
        ) : (
          <Row icon={dot("green")} title={t("Everything is working.")} />
        )}
      </Section>
      <Section
        title={t("Agents · {{count}} ready", { count: ready.length })}
        action={
          open && (
            <LinkButton onClick={go("agents")!}>{t("Agent settings")}</LinkButton>
          )
        }
      >
        <div className="overview-agents">
          {shown.map((item) => (
            <button
              key={item.id}
              type="button"
              className="overview-agent"
              onClick={() => open?.(`agents/${item.id}`)}
            >
              {dot(item.dot)}
              <AgentLogo source={item.id} size={16} />
              <span className="overview-agent-name">{item.name}</span>
              <span className="overview-agent-value">
                {item.dot === "orange" ? item.dotLabel : (item.value ?? "")}
              </span>
            </button>
          ))}
        </div>
      </Section>
      <Section
        title="HUD"
        action={
          open && (
            <LinkButton onClick={go("display")!}>
              {t("HUD settings")}
            </LinkButton>
          )
        }
      >
        <Row
          title={config.mode === "notch" ? t("Notch") : t("Floating")}
          subtitle={
            config.hidden
              ? t("Hidden on this screen")
              : config.autoHide
                ? t("Hides when idle")
                : undefined
          }
        >
          <SmallButton onClick={() => void emit(guideEvents.open, "tour")}>
            {t("Walk through it again")}
          </SmallButton>
        </Row>
      </Section>
    </Page>
  );
}
