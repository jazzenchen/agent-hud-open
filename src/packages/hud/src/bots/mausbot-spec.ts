import type { BotSpec } from "./bot-spec";

// The shared actor morphs the official cursor silhouette and silver gradient.
export const mausbotSpec: BotSpec = {
  radius: 0.34,
  center: [0.51, 0.54],
  reach: 0.7,
  shape: { kind: "outline", keep: 1.3, smooth: 4 },
  paint: {
    from: [0.18, 0.1],
    to: [0.84, 0.94],
    colors: ["#ffffff", "#e6e8eb", "#b7bbc2", "#848a94", "#5b616b"],
  },
  face: [0.2, -0.11],
  eye: { height: 0.41, width: 0.25, spread: 0.28, round: 1 },
  eyeColor: "#090a0c",
  decor: [
    {
      kind: "soft",
      boxes: [[0.01, 0.2, 0.34, 0.29]],
      color: "#090a0c",
      round: 0.045,
    },
  ],
};
