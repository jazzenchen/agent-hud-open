import { useCallback, useEffect, useRef, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import type { NativeMethod, Snapshot } from "@agent-hud/protocol";
import { setCustomAgentIcons } from "@agent-hud/hud/HUDArtwork";

export async function nativeRequest(
  method: NativeMethod,
  params: Record<string, unknown> = {},
) {
  if (isTauri()) return invoke("native_request", { method, params });
  const response = await fetch("/__bridge", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ method, params }),
  });
  if (!response.ok) {
    const body = await response.json().catch(() => null);
    throw new Error(
      body?.error?.message ??
        body?.error ??
        "Live data requires the desktop app or the local development bridge.",
    );
  }
  const body = await response.json();
  if (body.error) throw new Error(body.error.message ?? String(body.error));
  return body.result;
}

export function useHUD({ active = true }: { active?: boolean } = {}) {
  // Native collection belongs to the application service, never a window's timer.
  // `--demo` runs the same service on sample sources, so it reads the same way.
  const ownsPolling = !isTauri();
  const [demo, updateDemo] = useState<boolean | null>(null);
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  // In-flight `set_setting` writes are applied to the local snapshot right away
  // so toggles, segments and guide steps respond immediately even while the
  // backend lock is busy with a background collection pass.
  const confirmedSnapshot = useRef<Snapshot | null>(null);
  const confirmedRevision = useRef(0);
  const optimisticSeq = useRef(0);
  const optimisticSettings = useRef(
    new Map<string, { value: unknown; seq: number; done: boolean }>(),
  );
  const applyOptimistic = useCallback((base: Snapshot | null) => {
    if (!base || optimisticSettings.current.size === 0) return base;
    const patch: Record<string, unknown> = {};
    for (const [key, entry] of optimisticSettings.current) {
      patch[key] = entry.value;
    }
    return {
      ...base,
      settings: { ...base.settings, ...patch },
    } as Snapshot;
  }, []);
  const acceptSnapshot = useCallback(
    (value: Snapshot) => {
      setCustomAgentIcons(value.customAgentIcons);
      confirmedSnapshot.current = value;
      confirmedRevision.current += 1;
      for (const [key, entry] of optimisticSettings.current) {
        if (entry.done) optimisticSettings.current.delete(key);
      }
      setSnapshot(applyOptimistic(value));
    },
    [applyOptimistic],
  );
  useEffect(() => {
    const boot = async () => {
      try {
        const mode = isTauri()
          ? await invoke<{ demo: boolean }>("startup_mode")
          : { demo: false };
        updateDemo(mode.demo);
      } catch (failure) {
        setError(String(failure));
        setLoading(false);
      }
    };
    void boot();
  }, []);
  const refresh = useCallback(async () => {
    setLoading(true);
    try {
      const next = (await nativeRequest("refresh")) as Snapshot;
      if (!isTauri()) {
        acceptSnapshot(next);
        setError(null);
      }
    } catch (err) {
      if (!isTauri())
        setError(String(err instanceof Error ? err.message : err));
    } finally {
      setLoading(false);
    }
  }, []);
  useEffect(() => {
    if (demo === null || ownsPolling || !active) return;
    let disposed = false;
    let revision = 0;
    let latestClock: string | null = null;
    const receive = (value: Snapshot) => {
      if (disposed) return;
      revision += 1;
      acceptSnapshot(value);
      setLoading(false);
      setError(null);
    };
    const target = {
      kind: "WebviewWindow" as const,
      label: getCurrentWebviewWindow().label,
    };
    const subscription = listen<string>(
      "hud:snapshot-json",
      ({ payload }) => receive(JSON.parse(payload) as Snapshot),
      { target },
    );
    const failures = listen<string>(
      "hud:snapshot-error",
      ({ payload }) => {
        if (!disposed) {
          revision += 1;
          setError(payload);
          setLoading(false);
        }
      },
      { target },
    );
    const clock = listen<string>(
      "hud:clock",
      ({ payload }) => {
        if (disposed) return;
        latestClock = payload;
        setSnapshot((previous) =>
          previous && previous.generatedAt !== payload
            ? { ...previous, generatedAt: payload }
            : previous,
        );
      },
      { target },
    );
    void Promise.all([subscription, failures, clock])
      .then(async () => {
        if (disposed) return;
        const before = revision;
        const cached = await invoke<{
          snapshot: Snapshot | null;
          error: string | null;
        }>("cached_snapshot");
        if (!disposed && before === revision) {
          if (cached.snapshot) {
            const value = cached.snapshot;
            if (
              latestClock &&
              Date.parse(latestClock) > Date.parse(value.generatedAt)
            )
              value.generatedAt = latestClock;
            receive(value);
          }
          setError(cached.error);
          if (cached.snapshot || cached.error) setLoading(false);
        }
      })
      .catch((failure) => {
        if (!disposed) {
          setError(String(failure));
          setLoading(false);
        }
      });
    return () => {
      disposed = true;
      void subscription.then((unlisten) => unlisten());
      void failures.then((unlisten) => unlisten());
      void clock.then((unlisten) => unlisten());
    };
  }, [demo, ownsPolling, active]);
  useEffect(() => {
    if (demo === null || !ownsPolling || !active) return;
    let disposed = false;
    let timer: ReturnType<typeof setTimeout>;
    const poll = async () => {
      try {
        const next = (await nativeRequest("snapshot")) as Snapshot;
        if (!disposed) {
          acceptSnapshot(next);
          setError(null);
        }
      } catch (err) {
        if (!disposed)
          setError(String(err instanceof Error ? err.message : err));
      } finally {
        if (!disposed) {
          setLoading(false);
          timer = setTimeout(poll, 5000);
        }
      }
    };
    void poll();
    return () => {
      disposed = true;
      clearTimeout(timer);
    };
  }, [demo, ownsPolling, active]);
  const act = useCallback(
    async (method: NativeMethod, params: Record<string, unknown> = {}) => {
      // The previous quota permissions stand until the ongoing read has
      // ended and the new settings have been saved together.
      const settingKey =
        method === "set_setting" &&
        typeof params.key === "string" &&
        params.key !== "quotaSource" &&
        params.key !== "quotaReading"
          ? params.key
          : null;
      const seq = settingKey ? ++optimisticSeq.current : 0;
      const startRev = confirmedRevision.current;
      if (settingKey) {
        optimisticSettings.current.set(settingKey, {
          value: params.value,
          seq,
          done: false,
        });
        setSnapshot((previous) =>
          previous
            ? ({
                ...previous,
                settings: {
                  ...previous.settings,
                  [settingKey]: params.value,
                },
              } as Snapshot)
            : previous,
        );
      }
      try {
        const result = await nativeRequest(method, params);
        if (settingKey) {
          const entry = optimisticSettings.current.get(settingKey);
          if (entry && entry.seq === seq) {
            if (confirmedRevision.current > startRev) {
              optimisticSettings.current.delete(settingKey);
              if (confirmedSnapshot.current) {
                setSnapshot(applyOptimistic(confirmedSnapshot.current));
              }
            } else {
              entry.done = true;
            }
          }
        }
        if (
          !isTauri() &&
          result &&
          typeof result === "object" &&
          "schemaVersion" in result
        )
          acceptSnapshot(result as Snapshot);
        return result;
      } catch (failure) {
        if (settingKey) {
          const entry = optimisticSettings.current.get(settingKey);
          if (entry && entry.seq === seq) {
            optimisticSettings.current.delete(settingKey);
            if (confirmedSnapshot.current) {
              setSnapshot(applyOptimistic(confirmedSnapshot.current));
            }
          }
        }
        throw failure;
      }
    },
    [acceptSnapshot, applyOptimistic],
  );
  useEffect(() => {
    const listener = () => {
      void refresh();
    };
    window.addEventListener("agenthud:refresh", listener);
    return () => window.removeEventListener("agenthud:refresh", listener);
  }, [refresh]);
  return { snapshot, loading, error, demo: demo === true, refresh, act };
}
