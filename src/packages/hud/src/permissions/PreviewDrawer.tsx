import { HUD_MONO_FONT } from "../scene/hud-ground";

/** Most a preview drawer grows to before it scrolls, in pixels. */
export const PREVIEW_DRAWER_MAX_HEIGHT = 160;

/** An option's preview (Claude Code's AskUserQuestion `preview`: a mockup, a
 * snippet, a list), opened under the option like a small drawer. The text as
 * sent, in a fixed-width face; past its height it scrolls, both ways. */
export function PreviewDrawer({
  text,
  light,
}: {
  text: string;
  light: boolean;
}) {
  const ink = (alpha: number) =>
    light ? `rgba(0,0,0,${alpha})` : `rgba(255,255,255,${alpha})`;
  return (
    <pre
      style={{
        margin: "0 6px 6px",
        padding: "6px 8px",
        maxHeight: PREVIEW_DRAWER_MAX_HEIGHT,
        overflow: "auto",
        borderRadius: 5,
        background: light ? "rgba(0,0,0,0.04)" : "rgba(0,0,0,0.25)",
        border: `1px solid ${ink(0.08)}`,
        fontFamily: HUD_MONO_FONT,
        fontSize: 9.5,
        lineHeight: 1.4,
        color: ink(0.82),
        whiteSpace: "pre",
        tabSize: 2,
      }}
    >
      {text}
    </pre>
  );
}
