import { useEffect, useState, type ReactNode } from "react";
import { COPY } from "./copy";

/** The glass lab's choices and its small controls. */

export const windows = navigator.userAgent.includes("Windows");

export type Options = {
  kind: string;
  style: number;
  material: number;
  blending: number;
  dark: boolean | null;
  radius: number;
  tint: [number, number, number, number] | null;
  inset: number;
  opaque: boolean;
  hideWebBackdrops: boolean;
  /** A Mac's: the glass "inside" the window, or a "window" of its own. */
  attach: "inside" | "window";
};

export const KINDS = windows
  ? [
      ["none", COPY.none],
      ["acrylic", "Acrylic"],
      ["mica", "Mica"],
      ["tabbed", "Tabbed (Mica Alt)"],
      ["blur", "Blur"],
    ]
  : [
      ["none", COPY.none],
      ["glass", COPY.liquid],
      ["visual", COPY.visual],
    ];

/** NSVisualEffectView.Material values. */
export const MATERIALS: [number, string][] = [
  [3, "titlebar"],
  [4, "selection"],
  [5, "menu"],
  [6, "popover"],
  [7, "sidebar"],
  [10, "headerView"],
  [11, "sheet"],
  [12, "windowBackground"],
  [13, "hudWindow"],
  [15, "fullScreenUI"],
  [17, "toolTip"],
  [18, "contentBackground"],
  [21, "underWindowBackground"],
  [22, "underPageBackground"],
];

export function Row({
  label,
  children,
}: {
  label: string;
  children: ReactNode;
}) {
  return (
    <label
      style={{
        display: "flex",
        justifyContent: "space-between",
        alignItems: "center",
        gap: 8,
      }}
    >
      <span>{label}</span>
      {children}
    </label>
  );
}

export function Slider({
  label,
  value,
  max,
  step,
  onChange,
}: {
  label: string;
  value: number;
  max: number;
  step: number;
  onChange: (value: number) => void;
}) {
  return (
    <label style={{ display: "flex", flexDirection: "column", gap: 2 }}>
      <span>
        {label}: {Math.round(value * 100) / 100}
      </span>
      <input
        type="range"
        min={0}
        max={max}
        step={step}
        value={value}
        onChange={(e) => onChange(Number(e.target.value))}
      />
    </label>
  );
}

export function Check({
  label,
  value,
  onChange,
}: {
  label: string;
  value: boolean;
  onChange: (value: boolean) => void;
}) {
  return (
    <label style={{ display: "flex", gap: 6, alignItems: "center" }}>
      <input
        type="checkbox"
        checked={value}
        onChange={(e) => onChange(e.target.checked)}
      />
      {label}
    </label>
  );
}

/** One-click starting points: a name, what to lay, and how solid the page's
 * own ground is over it. */
export const PRESETS: [string, Partial<Options>, number][] = windows
  ? [
      ["① Acrylic", { kind: "acrylic", dark: true }, 0],
      ["② Mica", { kind: "mica", dark: true }, 0],
      ["③ Tabbed", { kind: "tabbed", dark: true }, 0],
      ["④ Blur", { kind: "blur", dark: true }, 0],
      [COPY.presetNone, { kind: "none" }, 0.3],
    ]
  : [
      [
        COPY.presetNow,
        { kind: "glass", style: 1, dark: true, opaque: false },
        0.5,
      ],
      [
        COPY.presetRegular,
        { kind: "glass", style: 0, dark: true, opaque: false },
        0,
      ],
      [
        COPY.presetClear,
        { kind: "glass", style: 1, dark: true, opaque: false },
        0,
      ],
      [
        COPY.presetVisual,
        {
          kind: "visual",
          material: 21,
          blending: 0,
          dark: true,
          opaque: false,
        },
        0,
      ],
      [COPY.presetNone, { kind: "none", opaque: false }, 0.3],
    ];

/** The window's size, once it has stayed put for a quarter of a second. */
export function useSettledSize() {
  const [size, setSize] = useState("");
  useEffect(() => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    const settled = () => {
      clearTimeout(timer);
      timer = setTimeout(
        () => setSize(`${window.innerWidth}x${window.innerHeight}`),
        250,
      );
    };
    window.addEventListener("resize", settled);
    return () => {
      clearTimeout(timer);
      window.removeEventListener("resize", settled);
    };
  }, []);
  return size;
}
