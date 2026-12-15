/* Panel surface appearance, transparency, glass and backdrop controls, plus
 * macOS Desktop Widgets saved from HUD panels. */
import { useState } from "react";
import type { DesktopWidget, SurfaceAppearance } from "@agent-hud/protocol";
import { resolveSurfaceGlass } from "@agent-hud/hud/PanelBackdrop";
import { panelTransparency } from "@agent-hud/hud/hud-ground";
import type { NativeHUDMonitor } from "../../lib/use-hud-geometry";
import { useGlassAvailable } from "../../lib/use-glass-available";
import { useGlassTint } from "../../lib/use-glass-tint";
import { Menu, Segments, Slide, SmallButton } from "../SettingsControls";
import { Row, Section } from "../SettingsPrimitives";
import type { DisplayProps } from "./controls";
import { screenName } from "./ScreenPicker";

export interface WidgetActions {
  create: (screen?: string) => Promise<unknown>;
  restore: (id: string, targetScreen: string) => Promise<unknown>;
  remove: (id: string) => Promise<unknown>;
}

function backdropSummary(parts: Array<string | undefined>): string {
  return parts.filter(Boolean).join(" · ");
}

export function PanelSurfaceSection({
  config,
  update,
  t,
  isAll,
  hasOverride,
}: DisplayProps & { isAll: boolean; hasOverride: boolean }) {
  const glass = useGlassAvailable();
  const tint = useGlassTint();
  const surface = config.panelSurface ?? {};
  const appearance = surface.appearance ?? "inherit";
  // On All screens, Follow app clears the default. On one screen it is kept
  // as the screen's own choice: clearing it there would follow All screens,
  // which may name Light or Dark.
  const followApp = isAll ? null : ("inherit" as const);
  const glassChoice =
    surface.clearGlass === true
      ? "on"
      : surface.clearGlass === false
        ? "off"
        : "inherit";
  const effectiveGlass = resolveSurfaceGlass(
    surface.clearGlass,
    config.clearGlass,
  );
  const systemControlsGlass =
    effectiveGlass && config.glassFollowsSystem && tint !== null;
  const see = panelTransparency(config);
  const customDesc = backdropSummary([
    surface.backgroundColor,
    surface.cardColor ? `Card ${surface.cardColor}` : undefined,
    surface.backgroundImage ? t("Custom image") : undefined,
  ]);

  return (
    <Section
      title={t("Panel surface")}
      subtitle={
        isAll
          ? t("Default panel look shared by every screen unless overridden.")
          : hasOverride
            ? t("Custom surface overrides on this screen.")
            : t("Following All screens default.")
      }
    >
      <Row
        title={t("Panel appearance")}
        subtitle={t(
          "Independent from the app and the resting HUD on this screen.",
        )}
      >
        <Segments
          label={t("Panel appearance")}
          value={appearance}
          options={[
            ["inherit", t("Follow app")],
            ["light", t("Light")],
            ["dark", t("Dark")],
          ]}
          change={(value) =>
            update({
              panelSurface: {
                appearance:
                  value === "inherit"
                    ? followApp
                    : (value as SurfaceAppearance),
              },
            })
          }
        />
      </Row>
      {!systemControlsGlass && (
        <Slide
          title={t("Panel transparency")}
          value={see}
          min={0}
          max={1}
          step={0.05}
          format={(value) => `${Math.round(value * 100)}%`}
          change={(value) => update({ panelSurface: { transparency: value } })}
        />
      )}
      {glass && (
        <Row
          title={glass === "liquid" ? t("Liquid glass") : t("Frosted glass")}
          subtitle={t("Override the app glass setting just for the panel.")}
        >
          <Segments
            label={t("Panel glass")}
            value={glassChoice}
            options={[
              ["inherit", t("Follow app")],
              ["on", t("On")],
              ["off", t("Off [glass]")],
            ]}
            change={(value) =>
              update({
                panelSurface: {
                  clearGlass: value === "inherit" ? followApp : value === "on",
                },
              })
            }
          />
        </Row>
      )}
      {customDesc && (
        <Row title={t("Custom backdrop")} subtitle={customDesc}>
          <SmallButton
            onClick={() =>
              update({
                panelSurface: {
                  backgroundColor: null,
                  cardColor: null,
                  backgroundImage: null,
                  backgroundFit: null,
                  backgroundImageOpacity: null,
                  backgroundBlur: null,
                },
              })
            }
          >
            {t("Clear")}
          </SmallButton>
        </Row>
      )}
      {!isAll && hasOverride && (
        <Row
          title={t("Reset surface overrides")}
          subtitle={t("Follow the All screens default surface again.")}
        >
          <SmallButton onClick={() => update({ panelSurface: null })}>
            {t("Follow default")}
          </SmallButton>
        </Row>
      )}
    </Section>
  );
}

export function DesktopWidgetsSection({
  widgets,
  monitors,
  selectedScreenId,
  actions,
  t,
}: {
  widgets: DesktopWidget[];
  monitors: NativeHUDMonitor[];
  selectedScreenId: string;
  actions: WidgetActions;
  t: DisplayProps["t"];
}) {
  const [busy, setBusy] = useState(false);
  const [targets, setTargets] = useState<Record<string, string>>({});
  const targetOptions: [string, string][] = [
    ["all", t("All screens (Default)")],
    ...monitors.map((monitor): [string, string] => [
      monitor.screenId,
      screenName(monitor, t),
    ]),
  ];
  const defaultTarget =
    selectedScreenId === "all"
      ? "all"
      : (monitors.find((m) => m.screenId === selectedScreenId)?.screenId ??
        "all");

  const run = (work: () => Promise<unknown>) => {
    if (busy) return;
    setBusy(true);
    void work().finally(() => setBusy(false));
  };

  return (
    <Section
      title={t("Desktop widgets")}
      subtitle={t(
        "Pin the current HUD panel onto your Mac desktop, or restore any widget back to a screen's HUD.",
      )}
      action={
        <SmallButton
          disabled={busy}
          onClick={() => run(() => actions.create(selectedScreenId))}
        >
          {t("Save panel as widget")}
        </SmallButton>
      }
    >
      {widgets.length === 0 ? (
        <Row
          title={t("No desktop widgets yet")}
          subtitle={t(
            "Save the current panel here or from the pin button in the HUD panel footer.",
          )}
        />
      ) : (
        widgets.map((widget) => {
          const target = targets[widget.id] ?? defaultTarget;
          return (
            <Row
              key={widget.id}
              title={widget.name || t("Desktop widget")}
              tag={widget.layer === "floating" ? t("Floating") : t("Desktop")}
              subtitle={`${Math.round(widget.width ?? widget.layout.style?.width ?? 420)} px`}
            >
              <Menu
                label={t("Target screen")}
                value={target}
                options={targetOptions}
                change={(value) =>
                  setTargets((prev) => ({ ...prev, [widget.id]: value }))
                }
                width={150}
              />
              <SmallButton
                disabled={busy}
                onClick={() => run(() => actions.restore(widget.id, target))}
              >
                {t("Restore to HUD")}
              </SmallButton>
              <SmallButton
                disabled={busy}
                variant="destructive"
                onClick={() => run(() => actions.remove(widget.id))}
              >
                {t("Remove")}
              </SmallButton>
            </Row>
          );
        })
      )}
    </Section>
  );
}
