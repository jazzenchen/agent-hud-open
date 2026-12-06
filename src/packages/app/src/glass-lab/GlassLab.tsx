import { useEffect, useState } from "react";
import { COPY } from "./copy";
import { Sample } from "./Sample";
import { invoke } from "@tauri-apps/api/core";

/** The glass lab (AGENT_HUD_GLASS_LAB): try the system's glass behind a page
 * inside Agent HUD, live. The controls change the native glass under the
 * page, the window, and the colour the page lays over the glass. */

import {
  useSettledSize,
  Check,
  PRESETS,
  KINDS,
  MATERIALS,
  Row,
  Slider,
  windows,
  type Options,
} from "./controls";

export default function GlassLab() {
  const [options, setOptions] = useState<Options>({
    kind: windows ? "acrylic" : "glass",
    style: 0,
    material: 21,
    blending: 0,
    dark: true,
    radius: 0,
    tint: null,
    inset: 0,
    opaque: false,
    hideWebBackdrops: false,
    attach: "window",
  });
  // A glass window of its own is made anew at each size the lab settles at.
  const size = useSettledSize();
  const [pageDark, setPageDark] = useState(true);
  const [ground, setGround] = useState(0);
  const [cards, setCards] = useState(0.6);
  const [tint, setTint] = useState({ on: false, color: "#3060ff", alpha: 0.2 });
  const [tree, setTree] = useState("");
  const [error, setError] = useState("");

  const set = <K extends keyof Options>(key: K, value: Options[K]) =>
    setOptions((current) => ({ ...current, [key]: value }));
  const [preset, setPreset] = useState("");
  const choose = (name: string, asked: Partial<Options>, laid: number) => {
    setPreset(name);
    setOptions((current) => ({ ...current, ...asked }));
    setGround(laid);
  };

  useEffect(() => {
    const rgb = tint.color
      .match(/[0-9a-f]{2}/gi)
      ?.map((h) => parseInt(h, 16) / 255) ?? [0, 0, 0];
    const asked: Options = {
      ...options,
      tint: tint.on ? [rgb[0], rgb[1], rgb[2], tint.alpha] : null,
    };
    let stale = false;
    invoke<string>("glass_lab_apply", { options: asked })
      .then((text) => {
        if (stale) return;
        setTree(text);
        setError("");
      })
      .catch((reason) => !stale && setError(String(reason)));
    return () => {
      stale = true;
    };
  }, [options, tint, size]);

  const ink = pageDark ? "#fff" : "#111";
  const base = pageDark ? "0,0,0" : "245,245,247";
  useEffect(() => {
    const root = document.documentElement;
    root.style.background = `rgba(${base},${ground})`;
    document.body.style.background = "transparent";
    root.style.colorScheme = pageDark ? "dark" : "light";
  }, [base, ground, pageDark]);

  return (
    <div
      style={{
        color: ink,
        font: "13px -apple-system, 'Segoe UI', sans-serif",
        display: "grid",
        gridTemplateColumns: "320px 1fr",
        height: "100vh",
        boxSizing: "border-box",
      }}
    >
      <aside
        style={{
          padding: 14,
          overflow: "auto",
          display: "flex",
          flexDirection: "column",
          gap: 10,
          borderRight: `1px solid rgba(${pageDark ? "255,255,255" : "0,0,0"},0.12)`,
        }}
      >
        <strong style={{ fontSize: 15 }}>{COPY.title}</strong>
        <ol style={{ margin: 0, paddingLeft: 18, lineHeight: 1.5 }}>
          <li>{COPY.step1}</li>
          <li>{COPY.step2}</li>
          <li>{COPY.step3}</li>
          <li>{COPY.step4}</li>
        </ol>
        {!windows && (
          <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
            <strong>{COPY.attach}</strong>
            {(
              [
                ["window", COPY.attachWindow],
                ["inside", COPY.attachInside],
              ] as const
            ).map(([value, name]) => (
              <button
                key={value}
                onClick={() => set("attach", value)}
                style={{
                  textAlign: "left",
                  padding: "8px 10px",
                  borderRadius: 8,
                  border: "1px solid rgba(80,140,255,0.6)",
                  background:
                    options.attach === value
                      ? "rgba(80,140,255,0.5)"
                      : "rgba(128,128,128,0.15)",
                  color: "inherit",
                  font: "inherit",
                  fontWeight: options.attach === value ? 600 : 400,
                }}
              >
                {name}
              </button>
            ))}
          </div>
        )}
        <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
          {PRESETS.map(([name, asked, laid]) => (
            <button
              key={name}
              onClick={() => choose(name, asked, laid)}
              style={{
                textAlign: "left",
                padding: "6px 10px",
                borderRadius: 8,
                border: "1px solid rgba(128,128,128,0.4)",
                background:
                  preset === name
                    ? "rgba(80,140,255,0.45)"
                    : "rgba(128,128,128,0.15)",
                color: "inherit",
                font: "inherit",
              }}
            >
              {name}
            </button>
          ))}
        </div>
        {!windows && (
          <Check
            label={COPY.hideWeb}
            value={options.hideWebBackdrops}
            onChange={(v) => set("hideWebBackdrops", v)}
          />
        )}
        <hr style={{ width: "100%", opacity: 0.2 }} />
        <strong>{COPY.tune}</strong>
        <Row label={COPY.glass}>
          <select
            value={options.kind}
            onChange={(e) => set("kind", e.target.value)}
          >
            {KINDS.map(([value, name]) => (
              <option key={value} value={value}>
                {name}
              </option>
            ))}
          </select>
        </Row>
        {options.kind === "glass" && (
          <Row label={COPY.style}>
            <select
              value={options.style}
              onChange={(e) => set("style", Number(e.target.value))}
            >
              <option value={0}>{COPY.regular}</option>
              <option value={1}>{COPY.clear}</option>
            </select>
          </Row>
        )}
        {options.kind === "visual" && (
          <>
            <Row label={COPY.material}>
              <select
                value={options.material}
                onChange={(e) => set("material", Number(e.target.value))}
              >
                {MATERIALS.map(([value, name]) => (
                  <option key={value} value={value}>
                    {name} ({value})
                  </option>
                ))}
              </select>
            </Row>
            <Row label={COPY.blending}>
              <select
                value={options.blending}
                onChange={(e) => set("blending", Number(e.target.value))}
              >
                <option value={0}>{COPY.behind}</option>
                <option value={1}>{COPY.within}</option>
              </select>
            </Row>
          </>
        )}
        <Row label={COPY.look}>
          <select
            value={
              options.dark === null ? "auto" : options.dark ? "dark" : "light"
            }
            onChange={(e) =>
              set(
                "dark",
                e.target.value === "auto" ? null : e.target.value === "dark",
              )
            }
          >
            <option value="dark">{COPY.dark}</option>
            <option value="light">{COPY.light}</option>
            <option value="auto">{COPY.auto}</option>
          </select>
        </Row>
        <Slider
          label={COPY.radius}
          value={options.radius}
          max={40}
          step={1}
          onChange={(v) => set("radius", v)}
        />
        {!windows && (
          <Slider
            label={COPY.inset}
            value={options.inset}
            max={80}
            step={1}
            onChange={(v) => set("inset", v)}
          />
        )}
        <Check
          label={COPY.tint}
          value={tint.on}
          onChange={(on) => setTint({ ...tint, on })}
        />
        {tint.on && (
          <>
            <Row label={COPY.tintColor}>
              <input
                type="color"
                value={tint.color}
                onChange={(e) => setTint({ ...tint, color: e.target.value })}
              />
            </Row>
            <Slider
              label={COPY.tintAlpha}
              value={tint.alpha}
              max={1}
              step={0.05}
              onChange={(alpha) => setTint({ ...tint, alpha })}
            />
          </>
        )}
        <hr style={{ width: "100%", opacity: 0.2 }} />
        <strong>{COPY.page}</strong>
        <Check label={COPY.darkPage} value={pageDark} onChange={setPageDark} />
        <Slider
          label={COPY.ground}
          value={ground}
          max={1}
          step={0.05}
          onChange={setGround}
        />
        <Slider
          label={COPY.cards}
          value={cards}
          max={1}
          step={0.05}
          onChange={setCards}
        />
        <hr style={{ width: "100%", opacity: 0.2 }} />
        <strong>{COPY.window}</strong>
        {!windows && (
          <>
            <Check
              label={COPY.opaque}
              value={options.opaque}
              onChange={(v) => set("opaque", v)}
            />
          </>
        )}
        {error && <div style={{ color: "#f66" }}>{error}</div>}
        {tree && (
          <details>
            <summary>{COPY.tree}</summary>
            <pre
              style={{
                fontSize: 9,
                whiteSpace: "pre",
                overflow: "auto",
                maxHeight: 300,
              }}
            >
              {tree}
            </pre>
          </details>
        )}
      </aside>
      <Sample pageDark={pageDark} cards={cards} />
    </div>
  );
}
