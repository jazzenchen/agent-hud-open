import { useEffect, useRef, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useT } from "@agent-hud/ui/format-context";
import "./window-caption.css";

/** Whether this window draws its own caption buttons: on Windows, where
 * Settings, Statistics and the markup window have no system title bar
 * (shell/windows.rs, toolbar_chrome). Their top strip is the title bar: its
 * empty parts drag the window and a double click maximizes it. */
export const ownCaption = isTauri() && navigator.userAgent.includes("Windows");

/** How wide the buttons are, for a toolbar to keep its own controls clear. */
export const CAPTION_WIDTH = 3 * 46;

/** How long the pointer rests on maximize before the system's snap layouts
 * open, as over the system's own button. */
const SNAP_MS = 550;

type Action = "minimize" | "maximize" | "close" | "snap";

function act(action: Action) {
  void invoke("window_caption", { action }).catch((error) =>
    console.error("Agent HUD window caption:", error),
  );
}

/** Minimize, maximize or restore, and close, in the window's top right
 * corner, drawn as Windows 11 draws them; nothing elsewhere. */
export function WindowCaption() {
  const t = useT();
  const [maximized, setMaximized] = useState(false);
  const [active, setActive] = useState(true);
  const snap = useRef<number | undefined>(undefined);
  useEffect(() => {
    if (!ownCaption) return;
    const current = getCurrentWindow();
    const read = () =>
      void current
        .isMaximized()
        .then(setMaximized)
        .catch(() => undefined);
    read();
    const resized = current.onResized(read);
    const focused = current.onFocusChanged(({ payload }) => setActive(payload));
    return () => {
      void resized.then((unlisten) => unlisten());
      void focused.then((unlisten) => unlisten());
      window.clearTimeout(snap.current);
    };
  }, []);
  if (!ownCaption) return null;
  const rest = () => window.clearTimeout(snap.current);
  return (
    <div className="window-caption" data-active={active || undefined}>
      <button
        type="button"
        aria-label={t("Minimize")}
        onClick={() => act("minimize")}
      >
        {""}
      </button>
      <button
        type="button"
        aria-label={maximized ? t("Restore") : t("Maximize")}
        onPointerEnter={() => {
          rest();
          snap.current = window.setTimeout(() => act("snap"), SNAP_MS);
        }}
        onPointerLeave={rest}
        onPointerDown={rest}
        onClick={() => act("maximize")}
      >
        {maximized ? "" : ""}
      </button>
      <button
        type="button"
        className="window-caption-close"
        aria-label={t("Close")}
        onClick={() => act("close")}
      >
        {""}
      </button>
    </div>
  );
}
