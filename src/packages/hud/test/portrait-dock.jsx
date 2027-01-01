import React from "react";
import { createRoot } from "react-dom/client";
import { flushSync } from "react-dom";
import { AgentMark } from "../src/scene/AgentMark";
import { defaultHUDConfig, vendorKey } from "../src/model";
import { stripMetrics } from "../src/geometry";
import { DockMemory } from "../src/bots/mark-director";
import { botState } from "../src/bots/bot-state";
import { portraitStyles } from "../src/bots/bot-spec";

// A hash asks for the opt-in styles, so the dock can be drawn either way
// without a build flag: `#monocle` shows the orange single-lens face.
portraitStyles.monocle = location.hash.includes("monocle");

const root = createRoot(document.body);
const dockMemory = { current: new DockMemory() };
const options = {
  bots: true,
  working: false,
  codexLook: null,
  light: false,
  trae: "TRAE CN",
  size: 38,
};
let point = null;

window.showDock = (changes = {}) => {
  Object.assign(options, changes);
  const config = {
    ...defaultHUDConfig,
    mode: "simple",
    edge: "right",
    simpleSize: options.size,
    simpleGapScale: 0.45,
    showsNumbers: false,
    simpleStyle: "rings",
    ringWidth: 1.5,
    botLogos: options.bots,
    separatesAgents: true,
  };
  const vendors = ["Codex", options.trae, "DeepSeek"].map((name, index) => ({
    name,
    key: vendorKey(name),
    working: Number(options.working),
    waiting: Number(index === 0 && options.codexLook === "question"),
    level: "normal",
    sessions: [],
    quotas:
      index === 2
        ? []
        : [
            {
              id: name,
              vendor: name,
              usedPercent: index ? 54 : 34,
              status: "normal",
            },
          ],
  }));
  const metrics = stripMetrics(config, vendors);
  const { padding, gap, centers } = metrics;
  const hovered =
    point &&
    vendors.find(
      (_, i) =>
        Math.abs(point.y - centers[i]) <= metrics.mark / 2 &&
        Math.abs(point.x - padding.left - metrics.mark / 2) <= metrics.mark / 2,
    )?.key;
  flushSync(() =>
    root.render(
      <main
        style={{
          display: "inline-flex",
          flexDirection: "column",
          gap,
          padding: padding.top + "px " + padding.left + "px",
          background: options.light ? "#fafafa" : "#1c1c1e",
          borderRadius: metrics.radius,
        }}
      >
        {vendors.map((vendor, index) => (
          <AgentMark
            key={vendor.key}
            {...{ vendor, index, config, metrics, hovered, dockMemory }}
            botDirections={
              index === 0 && options.codexLook
                ? {
                    [vendor.key]: {
                      state: botState({ look: options.codexLook }),
                      cue: null,
                    },
                  }
                : undefined
            }
            edge="right"
            strip={{ x: 0, y: 0 }}
            light={options.light}
            open={false}
            pointerInside={!!hovered}
            nativePointer={{ point, inside: !!hovered }}
            dragVisual={false}
            reduceMotion={false}
            pin={() => {}}
            setHovered={() => {}}
          />
        ))}
      </main>,
    ),
  );
};
document.addEventListener("pointermove", (e) => {
  point = { x: e.clientX, y: e.clientY };
  window.showDock();
});
window.showDock();
