/* The General page's two extra looks: a picture behind the app's windows, and
 * colours that do not tell levels apart by hue alone.
 *
 * The front end makes the chosen picture smaller and hands it to the app, which
 * keeps it as a file beside settings.json. Settings carry only a short name for
 * it, so the shared snapshot never carries the picture's bytes. */
import { useEffect, useRef, useState } from "react";
import { useT } from "@agent-hud/ui/format-context";
import { Segments, Slide, SmallButton } from "./SettingsControls";
import {
  clearBackgroundOpacityPreview,
  previewBackgroundOpacity,
  useBackgroundImage,
} from "../lib/use-appearance";
import { Notice, Row } from "./SettingsPrimitives";
import type { SettingsPaneProps } from "./SettingsPrimitives";

/** The largest a picture may be, as the data URI that carries it. */
const MAX_URI = 240_000;
/** The longest edge a picture keeps, in pixels, and the smaller edges it
 * falls back to when the first one is still too big to keep. */
const EDGES = [1600, 1280, 1024, 800, 640];
/** The qualities it tries, from the best one down. */
const QUALITIES = [0.86, 0.72, 0.6, 0.5, 0.4];

/** A chosen picture, decoded so that it can be drawn smaller. The file is
 * never handed to the page as a blob URL: the app's content policy lets in
 * pictures from its own pages and from data URIs, but not from blobs. */
type Decoded = {
  width: number;
  height: number;
  source: CanvasImageSource;
  release: () => void;
};

async function decode(file: File): Promise<Decoded> {
  if (typeof createImageBitmap === "function") {
    try {
      const bitmap = await createImageBitmap(file);
      return {
        width: bitmap.width,
        height: bitmap.height,
        source: bitmap,
        release: () => bitmap.close(),
      };
    } catch {
      // Pictures the browser cannot decode on its own are still readable as a
      // data URI, so the way below gets its chance.
    }
  }
  const uri = await new Promise<string>((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result));
    reader.onerror = () => reject(new Error("unreadable"));
    reader.readAsDataURL(file);
  });
  const image = await new Promise<HTMLImageElement>((resolve, reject) => {
    const element = new Image();
    element.onload = () => resolve(element);
    element.onerror = () => reject(new Error("unreadable"));
    element.src = uri;
  });
  return {
    width: image.naturalWidth,
    height: image.naturalHeight,
    source: image,
    release: () => {},
  };
}

/** Draws a chosen file on a canvas and gives back a data URI small enough to
 * keep. A picture too big to keep at full size is drawn smaller, and then
 * more plainly, until it fits. */
async function toDataUri(file: File): Promise<string> {
  const picture = await decode(file);
  try {
    const longest = Math.max(picture.width, picture.height) || 1;
    let smallest = "";
    for (const edge of EDGES) {
      const scale = Math.min(1, edge / longest);
      const canvas = document.createElement("canvas");
      canvas.width = Math.max(1, Math.round(picture.width * scale));
      canvas.height = Math.max(1, Math.round(picture.height * scale));
      const context = canvas.getContext("2d");
      if (!context) throw new Error("no canvas");
      context.drawImage(picture.source, 0, 0, canvas.width, canvas.height);
      for (const quality of QUALITIES) {
        const data = canvas.toDataURL("image/jpeg", quality);
        if (data.length <= MAX_URI) return data;
        smallest = data;
      }
    }
    return smallest;
  } finally {
    picture.release();
  }
}

/** The first picture among the files, in the order they are named. */
function firstPicture(files: FileList | null): File | null {
  if (!files) return null;
  const pictures = [...files]
    .filter((file) => file.type.startsWith("image/"))
    .sort((one, other) => one.name.localeCompare(other.name));
  return pictures[0] ?? null;
}

export function BackgroundImageRow({
  snapshot,
  action,
}: Pick<SettingsPaneProps, "snapshot" | "action">) {
  const t = useT();
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState("");
  const imageInput = useRef<HTMLInputElement>(null);
  const folderInput = useRef<HTMLInputElement>(null);
  const picture = snapshot.settings.appBackgroundImage ?? "";
  const thumbnail = useBackgroundImage();
  const saved = snapshot.settings.appBackgroundOpacity ?? 0.5;
  // While the slider is dragged it shows what is being dragged, which the
  // page already shows; the saved value catches up when the drag ends.
  const [dragged, setDragged] = useState<number | null>(null);
  const opacity = dragged ?? saved;
  // A folder is chosen with the webkit's own attribute; React does not know
  // it, so it is set on the element itself.
  useEffect(() => {
    const input = folderInput.current;
    if (!input) return;
    input.setAttribute("webkitdirectory", "");
    input.setAttribute("directory", "");
  }, []);
  const take = async (files: FileList | null) => {
    const file = firstPicture(files);
    if (!file) {
      setProblem(t("That folder holds no picture."));
      return;
    }
    setBusy(true);
    setProblem("");
    try {
      const data = await toDataUri(file);
      if (!data || data.length > MAX_URI) {
        setProblem(t("This picture is too large to keep."));
        return;
      }
      await action("set_background_image", {
        image: data,
      }).catch(() => setProblem(t("This picture could not be kept.")));
    } catch {
      setProblem(t("The picture could not be read."));
    } finally {
      setBusy(false);
    }
  };
  return (
    <>
      <Row title={t("Background image")}>
        <div className="settings-picture-row">
          {picture && thumbnail ? (
            <img
              className="settings-picture-thumb"
              src={thumbnail}
              alt=""
              width={44}
              height={30}
            />
          ) : null}
          <SmallButton
            disabled={busy}
            onClick={() => folderInput.current?.click()}
          >
            {t("Choose folder")}
          </SmallButton>
          <SmallButton
            disabled={busy}
            onClick={() => imageInput.current?.click()}
          >
            {t("Choose file")}
          </SmallButton>
          {picture ? (
            <SmallButton
              onClick={() => {
                setProblem("");
                void action("clear_background_image", {}).catch(() =>
                  setProblem(t("This picture could not be kept.")),
                );
              }}
            >
              {t("Remove")}
            </SmallButton>
          ) : null}
        </div>
      </Row>
      {picture ? (
        <Slide
          title={t("Transparency")}
          value={opacity}
          min={0}
          max={1}
          step={0.05}
          format={(value) => `${Math.round(value * 100)}%`}
          change={(value) => {
            setDragged(value);
            previewBackgroundOpacity(value);
          }}
          commit={(value) => {
            void action("set_setting", {
              key: "appBackgroundOpacity",
              value,
            })
              .catch(() => setProblem(t("This setting could not be saved.")))
              .finally(() => {
                setDragged(null);
                clearBackgroundOpacityPreview();
              });
          }}
        />
      ) : null}
      {problem ? <Notice tone="error">{problem}</Notice> : null}
      <input
        ref={imageInput}
        type="file"
        accept="image/*"
        hidden
        onChange={(event) => {
          void take(event.currentTarget.files);
          event.currentTarget.value = "";
        }}
      />
      <input
        ref={folderInput}
        type="file"
        multiple
        hidden
        onChange={(event) => {
          void take(event.currentTarget.files);
          event.currentTarget.value = "";
        }}
      />
    </>
  );
}

export function ColorblindRow({
  snapshot,
  action,
}: Pick<SettingsPaneProps, "snapshot" | "action">) {
  const t = useT();
  const saved = snapshot.settings.colorblindMode ?? "off";
  const [pending, setPending] = useState<string | null>(null);
  const [problem, setProblem] = useState("");
  useEffect(() => {
    if (pending !== null && saved === pending) setPending(null);
  }, [pending, saved]);
  const value = pending ?? saved;
  return (
    <>
      <Row title={t("Colour-blind mode")}>
        <Segments
          label={t("Colour-blind mode")}
          value={value}
          options={[
            ["off", t("Off")],
            ["on", t("On")],
          ]}
          change={(next) => {
            setProblem("");
            setPending(next);
            document.documentElement.dataset.colorblind = next;
            void action("set_setting", {
              key: "colorblindMode",
              value: next,
            }).catch(() => {
              setPending((current) => (current === next ? null : current));
              document.documentElement.dataset.colorblind = saved;
              setProblem(t("This setting could not be saved."));
            });
          }}
        />
      </Row>
      {problem ? <Notice tone="error">{problem}</Notice> : null}
    </>
  );
}
