import { useEffect, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import type { Snapshot } from "@agent-hud/protocol";
import {
  LIGHT_INK_TURNS_AT,
  glassTransparencyFromTint,
} from "@agent-hud/hud/hud-ground";
import type { HUDConfigStore } from "./hud-config-store";
import { useGlassTint } from "./use-glass-tint";

/** The window's look: the Appearance setting, or the system's while that
 * says System; the HUD and its panel have looks of their own. The document
 * is marked with it. A window whose ground can be see-through (Statistics)
 * takes General's glass and window transparency: where the host can
 * draw it, the native window becomes the ground and the document is marked
 * see-through ("clear"), so the page draws none of its own. Where the system
 * has Liquid Glass (and Clear glass is on) the mark is "glass": the glass is
 * behind the page, and the page lays the ground's colour over it. Windows
 * has marks of its own, with rules of their own in global.css: "acrylic"
 * where its frosted glass is behind the page, "painted" where the native
 * ground takes no partial alpha and the page lays the colour itself, with
 * no glass behind.
 *
 * `ink` is the look the page's own colours take: the theme, except that on
 * a Mac a light see-through ground with nothing of its own to tell light
 * from dark (anything but regular glass) turns to the dark look's colours
 * past LIGHT_INK_TURNS_AT, as the HUD does; the document stays marked light,
 * and its ground and cards run towards dark smoothly (global.css). On
 * Windows the look stays the look: Acrylic carries its tint, and the cards
 * keep enough of their own colour to read over a bare desktop. */
type Ground = "solid" | "clear" | "glass" | "painted" | "acrylic";

export function useWindowTheme(
  snapshot: Snapshot | null,
  store: HUDConfigStore,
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
  const savedAppearance = snapshot?.settings.appearance ?? initialAppearance;
  const appearance: "light" | "dark" | "system" =
    savedAppearance === "light" || savedAppearance === "dark"
      ? savedAppearance
      : "system";
  const glassTint = useGlassTint();
  const theme =
    appearance === "system" ? (systemLight ? "light" : "dark") : appearance;
  // The windows' own glass and transparency, General's: the HUD and the
  // panel have theirs.
  const clear = Boolean(groundFollowsScreen && store.global.clearGlass);
  const followsSystem =
    clear && Boolean(store.global.glassFollowsSystem) && glassTint !== null;
  const transparency = !groundFollowsScreen
    ? 0
    : followsSystem
      ? glassTransparencyFromTint(glassTint)
      : (store.global.windowTransparency ?? 0);
  const style = followsSystem ? "clear" : (store.global.glassStyle ?? "clear");
  const [ground, setGround] = useState<Ground>("solid");
  useEffect(() => {
    const root = document.documentElement;
    root.dataset.theme = theme;
    root.classList.toggle("dark", theme === "dark");
    if (!isTauri() || surface) return;
    let stale = false;
    void invoke<Ground>("window_appearance", {
      theme,
      transparency,
      clear,
      style,
    })
      .then((ground) => {
        if (stale) return;
        setGround(ground);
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
          if (ground === "glass" || ground === "acrylic")
            root.dataset.glassStyle = style;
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
  const turns =
    theme === "light" &&
    (ground === "clear" || (ground === "glass" && style !== "regular")) &&
    transparency > LIGHT_INK_TURNS_AT;
  return { theme, ink: turns ? ("dark" as const) : theme };
}
