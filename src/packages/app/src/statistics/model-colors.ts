const palette = [
  "#c084fc",
  "#60a5fa",
  "#2dd4bf",
  "#fb923c",
  "#f472b6",
  "#a3e635",
];

function slot(id: string): number {
  let hash = 0;
  for (const char of id) hash = ((hash << 5) - hash + char.charCodeAt(0)) | 0;
  return (hash >>> 0) % palette.length;
}

const prefix = "trae-cn-model:";
const auto = slot(prefix + "Auto");

/** Use the complete catalog, never the ranked or currently visible series.
 * Reserve Auto's existing blue even on days when only named models ran.
 * Other agents retain their original provider-qualified hash colours. */
export function modelColors(catalog: readonly { id: string }[] = []) {
  const ids = new Set(
    catalog.filter(({ id }) => id.startsWith(prefix)).map(({ id }) => id),
  );
  const colors = new Map<string, string>();
  const used = new Set([auto]);
  for (const id of [...ids].sort()) {
    if (id.slice(prefix.length).toLowerCase() === "auto") {
      colors.set(id, palette[auto]);
      continue;
    }
    // Prefer a contrasting hue before trying neighbouring swatches.
    const start = slot(id);
    const index = [0, 2, 4, 1, 3, 5]
      .map((step) => (start + step) % palette.length)
      .find((candidate) => !used.has(candidate));
    if (index !== undefined) {
      colors.set(id, palette[index]);
      used.add(index);
    } else {
      // Additional labels use darker shades of the same palette. A literal
      // colour works identically on the canvas, the SVG ring and CSS dots.
      const n = colors.size;
      const base = palette[n % palette.length];
      const scale = 0.8 ** Math.floor((n + 1) / palette.length);
      const rgb = [1, 3, 5].map((i) =>
        Math.round(parseInt(base.slice(i, i + 2), 16) * scale),
      );
      colors.set(id, `rgb(${rgb.join(",")})`);
    }
  }
  return (id: string) => colors.get(id) ?? palette[slot(id)];
}
