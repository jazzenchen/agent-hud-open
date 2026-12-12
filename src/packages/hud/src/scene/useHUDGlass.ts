import { useEffect, useRef, useState } from "react";
import { HUD_METRICS } from "../model";
import type { GlassMotion, GlassShape } from "../PanelContext";

/** When a piece's tween has ended, and a glass started a few frames after
 * it (LEAD_FRAMES) has too: the HUD's one tween length, and a margin. */
const SETTLE_MS = HUD_METRICS.duration * 1000 + 100;

/** How many frames the glass starts after the page's tween: the page's
 * frames reach the screen through WebKit's compositor a few frames after
 * AppKit's, and on the tween's steep start a glass that leads shows as a
 * pane of empty glass round the piece. A glass a little behind is hidden by
 * the piece's own ground. */
const LEAD_FRAMES = 3;

/** Runs `then` after `frames` animation frames; answers how to cancel. */
function afterFrames(frames: number, then: () => void): () => void {
  let id = 0;
  const step = (left: number) => {
    id = requestAnimationFrame(() => (left > 1 ? step(left - 1) : then()));
  };
  step(frames);
  return () => cancelAnimationFrame(id);
}

/** Whether the host grows a glass with its piece: unknown until it first
 * answers a glass asked to move (macOS grows one, Acrylic cannot). */
let hostMoves: boolean | null = null;

/** A shape laid ahead of time stands for the one measured at the end when
 * they differ by less than this, in points, so the glass need not be made
 * again for a rounding. */
const SAME_WITHIN = 1;

type Lay = (
  name: string,
  shape: GlassShape | null,
  dark: boolean,
  clear: boolean,
  visible?: boolean,
  motion?: GlassMotion,
) => Promise<boolean>;

function near(a: GlassShape, b: GlassShape): boolean {
  return (
    Math.abs(a.x - b.x) < SAME_WITHIN &&
    Math.abs(a.y - b.y) < SAME_WITHIN &&
    Math.abs(a.width - b.width) < SAME_WITHIN &&
    Math.abs(a.height - b.height) < SAME_WITHIN &&
    Math.abs(a.radius - b.radius) < SAME_WITHIN
  );
}

/** The system's glass behind a piece of the HUD (the open panel, the dock,
 * one of its ends). Answers whether it is shown.
 *
 * Where the piece's tween and its end shape are known (`tween`, `target`),
 * the glass moves with it as the system animates its own views: grown from
 * where the piece is to `target` and faded in, on the tween's own length and
 * curve, from the tween's first frame; and on the way out shrunk to
 * `collapsed` and faded out. One call each way, none per frame.
 *
 * Otherwise (motion reduced, a drag) the glass is hidden the moment the
 * piece moves, resizes or goes, and shown again where `measure` finds it
 * once the tween has ended; laid there hidden ahead of time where `target`
 * is known, so showing it is only a change of its alpha.
 *
 * Either way it is placed where `measure` finds it once still, a hidden
 * glass is kept for the next time, and it is taken away only when the piece
 * unmounts. */
export function useHUDGlass({
  name,
  lay,
  active,
  settleKey,
  measure,
  target,
  collapsed,
  from: growsFrom,
  exitDelay = 0,
  tween = 0,
  settled,
  reshape,
  veiled = false,
  dark,
  clear,
}: {
  /** Which glass this is, one per piece. */
  name: string;
  lay?: Lay;
  /** The piece is shown and nothing (a drag, a peek, a fold) moves it. */
  active: boolean;
  /** Changes whenever the piece's place or size does. */
  settleKey: string;
  measure: () => GlassShape | null;
  /** The shape the piece will have once its tween ends, if known before. */
  target?: () => GlassShape | null;
  /** The shape the piece shrinks to as it goes, if known. */
  collapsed?: () => GlassShape | null;
  /** Where its glass grows from as it comes, where not where the piece is
   * (a piece that shows in place while its glass morphs out of the dock). */
  from?: () => GlassShape | null;
  /** How long the glass waits as the piece goes before it moves, in seconds:
   * the piece's content fading out first. */
  exitDelay?: number;
  /** The piece's tween in seconds; 0 or absent where it does not move
   * with one (motion reduced, a drag). */
  tween?: number;
  /** Told where the glass lies once the piece is still. */
  settled?: (shape: GlassShape) => void;
  /** How long a shown glass takes to follow the piece to a new place or
   * size, in seconds: the tween's own by default, 0 where the piece takes
   * its new place at once. */
  reshape?: number;
  /** Hidden but kept, the piece's ground still see-through (a dock inside
   * the open panel, or dragged): shown again at once where it was, laid
   * anew once still elsewhere; never solid between. */
  veiled?: boolean;
  dark: boolean;
  /** The clear glass rather than the frosted one (Clear glass). */
  clear: boolean;
}): boolean {
  const [glassed, setGlassed] = useState(false);
  const shown = useRef(false);
  shown.current = glassed;
  // The shape last laid, shown or hidden; null when none is laid.
  const laid = useRef<GlassShape | null>(null);
  // The host's calls for one glass go out one after the other, so a hide
  // never lands after the show that follows it.
  const queue = useRef<Promise<unknown>>(Promise.resolve());
  // The place it was veiled at: shown again at once only there.
  const veiledAt = useRef<string | null>(null);
  // The place the glass was last asked for: a shown glass that cannot go
  // ahead of its piece to a new one is hidden till laid there.
  const placeKey = useRef(settleKey);
  const measured = useRef({ measure, target, collapsed, settled, growsFrom });
  measured.current = { measure, target, collapsed, settled, growsFrom };
  useEffect(() => {
    if (!lay) return;
    const send = (
      shape: GlassShape | null,
      visible: boolean,
      motion?: GlassMotion,
    ) => {
      const next = queue.current.then(() =>
        lay(name, shape, dark, clear, visible, motion).catch(() => false),
      );
      queue.current = next;
      return next;
    };
    const moves = tween > 0 && Boolean(measured.current.target);
    const motion = (from: GlassShape | null, seconds = tween): GlassMotion => ({
      from,
      seconds,
      ease: HUD_METRICS.ease,
    });
    let stale = false;
    const timers: ReturnType<typeof setTimeout>[] = [];
    const cancels: (() => void)[] = [];
    const cleanup = () => {
      stale = true;
      timers.forEach(clearTimeout);
      cancels.forEach((cancel) => cancel());
    };
    if (veiled && active) {
      if (laid.current) void send(laid.current, false);
      veiledAt.current ??= settleKey;
      return cleanup;
    }
    if (veiledAt.current !== null) {
      const same = veiledAt.current === settleKey;
      veiledAt.current = null;
      // Back where it was: shown at once. Elsewhere (a drag dropped) it
      // stays hidden, the ground still see-through, till it is laid there.
      if (same && active && shown.current && laid.current)
        void send(laid.current, true, motion(laid.current, 0));
    }
    const moved = placeKey.current !== settleKey;
    placeKey.current = settleKey;
    // A move starts with the page's tween as the screen shows it.
    const inStep = (then: () => void) =>
      cancels.push(afterFrames(LEAD_FRAMES, () => !stale && then()));
    if (!active) {
      const last = laid.current;
      if (last && moves && shown.current) {
        // Out with the piece: the ground keeps its transparency while the
        // glass shrinks and fades under it.
        const to = measured.current.collapsed?.() ?? last;
        const go = () =>
          inStep(() => {
            void send(to, false, motion(null)).then((moved) => {
              if (!stale && !moved) setGlassed(false);
            });
          });
        if (exitDelay > 0) timers.push(setTimeout(go, exitDelay * 1000));
        else go();
        timers.push(
          setTimeout(() => setGlassed(false), (exitDelay + tween) * 1000),
        );
        return cleanup;
      }
      setGlassed(false);
      if (last) void send(last, false);
      return cleanup;
    }
    // A glass already shown never goes, as the system's own never does: it
    // moves with its piece, takes a new look in place, and a new place once
    // its piece is still. Where the host cannot move one, it is laid again.
    const canMove = hostMoves !== false;
    const kept = canMove && shown.current ? laid.current : null;
    const answered = (moved: boolean) => {
      hostMoves = moved;
      if (!stale && !moved) setGlassed(false);
    };
    // Where the glass ends: known ahead, or measured once the piece is still.
    let ahead: GlassShape | null = null;
    if (moves && canMove) {
      ahead = measured.current.target?.() ?? null;
      // A shown glass moves on from where it is; a new one grows from where
      // the piece comes from.
      const from =
        (kept ? null : measured.current.growsFrom?.()) ??
        measured.current.measure() ??
        measured.current.collapsed?.() ??
        null;
      if (ahead) {
        const to = ahead;
        laid.current = to;
        // A shown glass follows a piece that moves on; a new one comes in
        // with it, the ground see-through over it from the first frame.
        const seconds = kept ? (reshape ?? tween) : tween;
        setGlassed(true);
        inStep(() => {
          void send(to, true, from ? motion(from, seconds) : undefined).then(
            answered,
          );
        });
      } else if (!kept) setGlassed(false);
      // Left where it was, it would show as a second box through the
      // piece's see-through ground (a Size being dragged).
      else if (moved) void send(kept, false);
    } else if (kept) {
      // Its look, in place, at once; its place once its piece is still,
      // hidden till then.
      if (moved) void send(kept, false);
      else void send(kept, true, motion(kept, 0)).then(answered);
    } else {
      setGlassed(false);
      if (laid.current) void send(laid.current, false);
      ahead = measured.current.target?.() ?? null;
      if (ahead) {
        laid.current = ahead;
        void send(ahead, false);
      }
    }
    timers.push(
      setTimeout(() => {
        const found = measured.current.measure();
        if (stale || !found) return;
        const shape = ahead && near(ahead, found) ? ahead : found;
        const was = laid.current;
        laid.current = shape;
        measured.current.settled?.(shape);
        // Shown where it is: nothing to do where it moved there; else taken
        // there at once from where it lies, or laid there where the host
        // cannot move one (Acrylic) or none lay yet.
        setGlassed(true);
        const step =
          hostMoves !== false && was && shown.current
            ? motion(was, 0)
            : undefined;
        void send(shape, true, step).then((there) => {
          if (step) answered(there);
          else if (!stale && !there) setGlassed(false);
        });
      }, SETTLE_MS),
    );
    return cleanup;
  }, [
    name,
    lay,
    active,
    veiled,
    settleKey,
    dark,
    clear,
    tween,
    reshape,
    exitDelay,
  ]);
  useEffect(
    () => () => {
      if (laid.current && lay) {
        laid.current = null;
        const last = queue.current;
        void last.then(() =>
          lay(name, null, false, false).catch(() => undefined),
        );
      }
    },
    [name, lay],
  );
  return glassed;
}
