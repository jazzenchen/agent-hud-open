// The envelope and the paper plane it folds into.

/** The paper plane, nose to the right, in percent of the craft's box: the
 * classic one seen from three quarters, as a line drawing. Its outline, from
 * the fold where the wings meet: the upper wing's tail, the nose, the lower
 * wing's tail, and the keel's two corners. */
const PLANE_OUTLINE = [
  [22.5, 37.8],
  [0, 0],
  [100, 50],
  [23.8, 100],
  // On the straight line from the fold to the lower wing's tail.
  [23.3, 77.1],
  [4, 76.3],
] as const;
/** The envelope and the plane as clip paths with the same six points, so one
 * can fold into the other; each envelope corner goes to the plane's point
 * nearest it, so the outline never crosses itself on the way. */
export const ENVELOPE =
  "polygon(0% 0%, 50% 0%, 100% 0%, 100% 100%, 50% 100%, 0% 100%)";
export const PLANE = `polygon(${PLANE_OUTLINE.map(([x, y]) => `${x}% ${y}%`).join(", ")})`;
/** The plane as an SVG drawing (in a 100 by 100 box): its outline, and the
 * creases from the fold to the nose and down to the keel. */
export const PLANE_POINTS = PLANE_OUTLINE.map(([x, y]) => `${x},${y}`).join(
  " ",
);
export const PLANE_CREASES = "M22.5 37.8L100 50M22.5 37.8L23.3 77.1";
