/* The app's own look: a picture kept as a file beside settings, and colours
 * that do not tell levels apart by hue. Both are put on the document, so every
 * window that opens reads them. The picture's bytes stay out of settings and
 * snapshots: only a short name travels in them, and each window reads the file
 * back through its own request. */
import { useEffect, useState } from "react";
import type { Snapshot } from "@agent-hud/protocol";
import { nativeRequest } from "./use-hud";

/** What a slider is showing while it is being dragged, before the setting it
 * changes has been saved. The settings file is written whole on every change,
 * so a drag that saved each step would write it again and again; the page shows
 * the dragged value at once and saves once the drag ends. */
let preview: number | null = null;
const listeners = new Set<() => void>();

/** Shows `opacity` at once, until `clearPreview` or the next saved value. */
export function previewBackgroundOpacity(opacity: number) {
  preview = opacity;
  for (const listener of listeners) listener();
}

export function clearBackgroundOpacityPreview() {
  if (preview === null) return;
  preview = null;
  for (const listener of listeners) listener();
}

/** The picture read back for the open window, for rows that show a thumbnail. */
let loadedImage: string | null = null;
const imageListeners = new Set<(image: string | null) => void>();

function setLoadedImage(image: string | null) {
  if (loadedImage === image) return;
  loadedImage = image;
  for (const listener of listeners) listener();
  for (const listener of imageListeners) listener(image);
}

export function useBackgroundImage(): string | null {
  const [image, setImage] = useState(loadedImage);
  useEffect(() => {
    imageListeners.add(setImage);
    return () => void imageListeners.delete(setImage);
  }, []);
  return image;
}

export function useAppearance(snapshot: Snapshot | null) {
  const reference = snapshot?.settings.appBackgroundImage ?? null;
  // A picture the person has not tuned yet shows at half strength, the same
  // as the slider the General page shows beside it.
  const saved = snapshot?.settings.appBackgroundOpacity ?? 0.5;
  const colorblind = snapshot?.settings.colorblindMode === "on";
  useEffect(() => {
    document.documentElement.dataset.colorblind = colorblind ? "on" : "off";
  }, [colorblind]);
  // A changed short name is the only thing that travels in the snapshot; read
  // the file back into this window's memory when it changes, and drop it when
  // the picture is taken away.
  useEffect(() => {
    let cancelled = false;
    const apply = (image: string | null) => {
      document.documentElement.style.setProperty(
        "--app-background-image",
        image ? `url("${image}")` : "none",
      );
      if (image) document.documentElement.dataset.appBackground = "on";
      else delete document.documentElement.dataset.appBackground;
      setLoadedImage(image);
    };
    if (!reference) {
      apply(null);
      return;
    }
    void nativeRequest("background_image", {})
      .then((result) => {
        if (cancelled) return;
        const image =
          (result as { image?: string | null } | null)?.image ?? null;
        apply(image);
      })
      .catch(() => {
        if (!cancelled) apply(null);
      });
    return () => {
      cancelled = true;
    };
  }, [reference]);
  // Keep the original window colours until a picture is available.
  useEffect(() => {
    const listener = () => {
      document.documentElement.style.setProperty(
        "--app-background-opacity",
        String(loadedImage ? (preview ?? saved) : 0),
      );
    };
    listener();
    listeners.add(listener);
    return () => void listeners.delete(listener);
  }, [saved]);
}
