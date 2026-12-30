import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Snapshot } from "@agent-hud/protocol";
import { FormatProvider } from "@agent-hud/ui/format-context";
import { snapshotLanguage } from "@agent-hud/ui/format";
import { PanelServicesProvider } from "@agent-hud/hud/PanelContext";
import {
  PanelBackdrop,
  customSurfaceFill,
  surfaceLight,
} from "@agent-hud/hud/PanelBackdrop";
import { panelTransparency } from "@agent-hud/hud/hud-ground";
import { SourceHoverPanel } from "@agent-hud/hud/HoverPanel";
import { HUDScene, HUDLogo } from "@agent-hud/hud/HUDScene";
import {
  HUDColourBlindProvider,
  HUDGroundProvider,
} from "@agent-hud/hud/ground";
import { stripMetrics } from "@agent-hud/hud/geometry";
import {
  vendorKey,
  configuredVendors,
  accountRow,
  drawnConfig,
} from "@agent-hud/hud/model";
import { getScreenHUDConfig, hudScreenContext } from "./lib/hud-config-store";
import type { NativeHUDMonitor } from "./lib/use-hud-geometry";
import { withAppDraft } from "./lib/app-draft";
import {
  presentationStore,
  type PresentationState,
} from "./lib/use-hud-config";
import {
  maskedAnswer,
  PictureQueries,
  QUERY_DEADLINE_MS,
  type PanelQuery,
} from "./lib/picture-queries";
interface Job {
  id: string;
  params: { screen?: string; show?: string; agent?: string };
  metadata: Record<string, unknown>;
  snapshot: Snapshot;
  presentation: PresentationState & {
    screens: NativeHUDMonitor[];
  };
}
/** Mask after filtering by the real account/project keys, before anything enters the DOM. */
export function pictureSnapshot(
  snapshot: Snapshot,
  config: ReturnType<typeof getScreenHUDConfig>,
): Snapshot {
  const blocks = config.panelLayout.blocks ?? {},
    projects = config.panelLayout.sessions?.projects;
  const mask = (text: string) => {
    const at = text.indexOf("@"),
      local = at < 0 ? text : text.slice(0, at);
    const chars = [...local];
    return (
      (chars.length > 2
        ? `${chars[0]}***${chars.at(-1)}`
        : chars.length
          ? "***"
          : "") + (at < 0 ? "" : text.slice(at))
    );
  };
  return {
    ...snapshot,
    approvals: [],
    requestDeliveries: [],
    quotas: snapshot.quotas
      // By the panel's own rule, a merged row's accounts included.
      .flatMap((q) => accountRow(q, blocks[q.vendor]) ?? [])
      .map((q) => ({ ...q, account: q.account ? mask(q.account) : q.account })),
    accounts: snapshot.accounts?.map((a) => ({
      ...a,
      label: a.label ? mask(a.label) : null,
    })),
    sessions: snapshot.sessions
      .filter(
        (s) => !projects?.length || projects.includes(s.cwd ?? "unassigned"),
      )
      .map((s, i) => ({
        ...s,
        title: `Session ${i + 1}`,
        cwd: null,
        logPath: null,
      })),
    billing: snapshot.billing.map((b) => ({
      ...b,
      label: mask(b.label),
      notice: null,
    })),
  };
}
export default function HUDPicture() {
  const [job, setJob] = useState<Job | null>(null);
  const root = useRef<HTMLDivElement>(null),
    started = useRef(false);
  const queries = useRef(new PictureQueries());
  const services = useMemo(
    () => ({
      query: (method: PanelQuery, params: Record<string, unknown>) => {
        const promise = invoke("native_request", { method, params }).then(
          (value) => maskedAnswer(method, value),
        );
        return queries.current.track(method, promise);
      },
      readImage: (src: string) =>
        queries.current.track(
          "image",
          invoke<string>("hud_read_image", { path: src }),
        ),
    }),
    [],
  );
  const id = new URLSearchParams(location.search).get("pictureId") ?? "";
  useEffect(() => {
    void invoke<Job>("picture_payload", { id })
      .then(setJob)
      .catch((error) =>
        invoke("picture_complete", { id, error: String(error) }),
      );
  }, [id]);
  const monitor =
    job?.presentation.screens.find((s) => s.screenId === job.params.screen) ??
    job?.presentation.screens[0];
  const screen = monitor
    ? hudScreenContext(monitor)
    : {
        id: "preview",
        monitorIndex: 0,
        notch: null,
      };
  // As the screen draws it: a Simple dock resting in the notch is the notch.
  const store = job ? presentationStore(job.presentation) : null;
  // The app's one Appearance, as a draft would change it.
  const appearance = job
    ? withAppDraft(job.snapshot, store?.appDraft)?.settings.appearance
    : undefined;
  const config =
    job && store
      ? drawnConfig({
          ...getScreenHUDConfig(store, screen),
          ...(appearance ? { appearance } : {}),
        })
      : null;
  const filtered = job && config ? pictureSnapshot(job.snapshot, config) : null;
  const target = job?.params.show ?? "panel";
  if (config) {
    config.animations = false;
    if (target === "hud") {
      config.edge = "top";
      config.offset = 0.5;
      // Centred for the picture, a Simple dock stays the dock: it would
      // otherwise rest in a notched screen's notch.
      if (config.mode === "simple") config.hasNotch = false;
    } else if (config.panelLayout.blocks) {
      config.panelLayout = {
        ...config.panelLayout,
        blocks: Object.fromEntries(
          Object.entries(config.panelLayout.blocks).map(([key, block]) => [
            key,
            { ...block, accounts: undefined },
          ]),
        ),
      };
    }
  }
  const metrics =
    config && filtered
      ? stripMetrics(
          config,
          configuredVendors(filtered, config),
          filtered.settings.quotaDisplay,
        )
      : null;
  const width =
    target === "hud"
      ? Math.max(180, (metrics?.width ?? 200) + 80)
      : (config?.panelWidth ?? 540);
  useEffect(() => {
    if (!job || !root.current || started.current) return;
    started.current = true;
    void (async () => {
      try {
        if (
          job.params.agent &&
          config &&
          !configuredVendors(job.snapshot, config).some(
            (vendor) =>
              vendor.key === vendorKey(job.params.agent!.replace(/^api:/, "")),
          )
        )
          throw new Error("The requested agent has no mark on this screen");
        await document.fonts.ready;
        await new Promise((resolve) => setTimeout(resolve, 150));
        const loading = await queries.current.settle(
          QUERY_DEADLINE_MS - performance.now(),
        );
        await new Promise((resolve) => setTimeout(resolve, 60));
        const images = [...(root.current?.querySelectorAll("img") ?? [])];
        if (images.length) {
          await Promise.race([
            Promise.allSettled(
              images.map((img) =>
                img.complete
                  ? Promise.resolve()
                  : img.decode().catch(() => undefined),
              ),
            ),
            new Promise((resolve) => setTimeout(resolve, 2000)),
          ]);
        }
        const height = Math.min(
          2400,
          Math.max(80, Math.ceil(root.current!.scrollHeight)),
        );
        await invoke("picture_resize", { id, width, height });
        await new Promise((resolve) => setTimeout(resolve, 100));
        const image = await invoke<{
          mimeType: string;
          pngBase64: string;
          width: number;
          height: number;
        }>("native_capture_webview");
        await invoke("picture_complete", {
          id,
          result: {
            ...job.metadata,
            target,
            width,
            height,
            pixelWidth: image.width,
            pixelHeight: image.height,
            identityMasked: true,
            ...(loading.length ? { loading } : {}),
            images: [{ mimeType: image.mimeType, data: image.pngBase64 }],
          },
        });
      } catch (error) {
        await invoke("picture_complete", { id, error: String(error) });
      }
    })();
  }, [job, id, width]);
  if (!job || !config || !filtered) return null;
  const appLight = config.appearance === "light";
  const panelSurface = config.panelSurface;
  const panelSee = panelTransparency(config);
  const light =
    target === "panel"
      ? surfaceLight(
          panelSurface,
          matchMedia("(prefers-color-scheme: light)").matches,
        )
      : appLight;
  const panelAlpha = Math.max(0.08, 1 - panelSee);
  return (
    <FormatProvider
      setting={snapshotLanguage(filtered)}
      quotaDisplay={filtered.settings.quotaDisplay}
    >
      <PanelServicesProvider value={services}>
        <div
          ref={root}
          style={{
            position: "relative",
            width,
            background:
              target === "panel"
                ? (customSurfaceFill(panelSurface, panelAlpha) ??
                  (light
                    ? `rgba(245,245,247,${panelAlpha})`
                    : `rgba(22,22,24,${panelAlpha})`))
                : light
                  ? "#f5f5f7"
                  : "#161618",
            borderRadius: 24,
            overflow: "hidden",
            colorScheme: light ? "light" : "dark",
          }}
        >
          {target === "hud" ? (
            <HUDScene
              // A picture shows the dock as it is when out, never folded.
              config={{ ...config, autoHide: false }}
              snapshot={{
                ...filtered,
                settings: { ...filtered.settings, animations: false },
              }}
              height={(metrics?.height ?? 24) + 70}
            />
          ) : (
            <>
              <PanelBackdrop style={panelSurface} />
              <div
                style={{
                  position: "relative",
                  zIndex: 1,
                  // As on screen: cards keep less room around them.
                  padding:
                    config.panelLayout.style?.separators !== false ? 10 : 20,
                }}
              >
                <HUDColourBlindProvider
                  colorblind={filtered.settings.colorblindMode === "on"}
                >
                  <HUDGroundProvider look={{ solidTransparency: panelSee }}>
                    <SourceHoverPanel
                      config={config}
                      snapshot={filtered}
                      focusVendor={
                        job.params.agent
                          ? vendorKey(job.params.agent.replace(/^api:/, ""))
                          : undefined
                      }
                      light={light}
                      Logo={HUDLogo}
                      active={true}
                    />
                  </HUDGroundProvider>
                </HUDColourBlindProvider>
              </div>
            </>
          )}
        </div>
      </PanelServicesProvider>
    </FormatProvider>
  );
}
