import { useEffect, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { currentMonitor, getCurrentWindow } from "@tauri-apps/api/window";
import type { Snapshot } from "@agent-hud/protocol";
import { getScreenHUDConfig, type HUDConfigStore } from "./hud-config-store";
import type { NativeHUDMonitor } from "./use-hud-geometry";

/** The window's look: the Appearance setting, the system's while that says
 * System, or with Match screen on, the look of the screen the window is on.
 * The document is marked with it. A window whose ground follows its screen
 * (Statistics) also takes that screen's transparency: where the host can
 * draw it, the native window becomes the ground and the document is marked
 * see-through ("clear"), so the page draws none of its own. Where the system
 * has Liquid Glass (and Clear glass is on) the mark is "glass": the glass is
 * behind the page, and the page lays the ground's colour over it. Where the
 * native ground takes no partial alpha (Windows) the mark is "painted": the
 * page lays the colour itself, with no glass behind. */
export function useWindowTheme(
  snapshot: Snapshot | null,
  store: HUDConfigStore,
  monitors: NativeHUDMonitor[],
  surface: boolean,
  groundFollowsScreen = false,
) {
  const [initialAppearance] = useState(
    () => document.documentElement.dataset.initialAppearance,
  );
  const [systemLight, setSystemLight] = useState(
    () => matchMedia("(prefers-color-scheme: light)").matches,
  );
  useEffect(() => {
    const media = matchMedia("(prefers-color-scheme: light)");
    const change = () => setSystemLight(media.matches);
    media.addEventListener("change", change);
    return () => media.removeEventListener("change", change);
  }, []);
  const [windowScreen, setWindowScreen] = useState<string | null>(null);
  const lookFollowsScreen = Boolean(snapshot?.settings.appearanceFollowsScreen);
  const watchesScreen = lookFollowsScreen || groundFollowsScreen;
  useEffect(() => {
    if (!isTauri() || surface || !watchesScreen) return;
    let disposed = false;
    const window = getCurrentWindow();
    const read = () =>
      void currentMonitor().then((monitor) => {
        if (disposed || !monitor) return;
        const match = monitors.find(
          (m) =>
            m.bounds.x === monitor.position.x / monitor.scaleFactor &&
            m.bounds.y === monitor.position.y / monitor.scaleFactor,
        );
        setWindowScreen(match?.screenId ?? null);
      });
    read();
    const moved = window.onMoved(read);
    return () => {
      disposed = true;
      void moved.then((unlisten) => unlisten());
    };
  }, [surface, monitors, watchesScreen]);
  const savedAppearance = snapshot?.settings.appearance ?? initialAppearance;
  const fallbackAppearance =
    savedAppearance === "light" || savedAppearance === "dark"
      ? savedAppearance
      : "system";
  const screenLook = windowScreen
    ? getScreenHUDConfig(store, {
        id: windowScreen,
        monitorIndex: 0,
        hasNotch: false,
      })
    : null;
  const appearance =
    lookFollowsScreen && screenLook
      ? screenLook.appearance
      : fallbackAppearance;
  const theme =
    appearance === "system" ? (systemLight ? "light" : "dark") : appearance;
  const transparency =
    groundFollowsScreen && screenLook ? screenLook.solidTransparency : 0;
  const clear = Boolean(groundFollowsScreen && screenLook?.clearGlass);
  const style = screenLook?.glassStyle ?? "clear";
  useEffect(() => {
    const root = document.documentElement;
    root.dataset.theme = theme;
    root.classList.toggle("dark", theme === "dark");
    if (!isTauri() || surface) return;
    let stale = false;
    void invoke<"solid" | "clear" | "glass" | "painted">("window_appearance", {
      theme,
      transparency,
      clear,
      style,
    })
      .then((ground) => {
        if (stale) return;
        if (ground === "solid") {
          delete root.dataset.seeThrough;
          delete root.dataset.glassStyle;
          root.style.removeProperty("--window-ground-solid");
        } else {
          // Over glass, or painted, the page lays the ground's colour back
          // on, this solid.
          root.dataset.seeThrough = ground;
          // Regular glass carries light and dark itself; every other
          // see-through ground leaves it to the page (global.css).
          if (ground === "glass") root.dataset.glassStyle = style;
          else delete root.dataset.glassStyle;
          root.style.setProperty(
            "--window-ground-solid",
            String(1 - transparency),
          );
        }
      })
      .catch((error) => console.error("Agent HUD window appearance:", error));
    return () => {
      stale = true;
    };
  }, [theme, transparency, clear, style, surface]);
  return theme;
}
