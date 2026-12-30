// A host's flight between two agents' marks (or from or to one of the dock's
// ends), told as a short story: an open
// envelope pops up beside the sender and a letter slides in from its mark; the
// flap closes and the envelope folds into a paper plane; it flies a looping
// route, a dashed trail fading behind it; beside the receiver it unfolds and
// opens, and the letter slides into the receiver's mark, which bounces. One
// that was not taken turns round there instead, flies on to the bubble of
// messages that wait for the person, and goes into it.
// Around the notch, where agents have no marks, two robots peek out of small
// wings at its sides and play the marks' part. Every part is a Web Animation
// on elements that exist only while a flight is under way: idle, this draws
// nothing and runs nothing.
import {
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type RefObject,
} from "react";
import type { BotCue } from "../bots/bot-state";
import type { HUDRect } from "../geometry";
import type { HUDEdge, HUDMode } from "../model";
import {
  craftSize,
  dockEnds,
  notchEnds,
  type FlightPlaces,
} from "./flight-ends";
import { isDevice } from "./flight-device";
import { FlightDevice } from "./FlightDevice";
import { HUDArtwork } from "../HUDArtwork";
import { story, type Story } from "./flight-plan";
import { playFlight, type FlightPlan } from "./flight-play";
import {
  FLIGHT_FRESHNESS_MS,
  FlightQueue,
  type HUDFlightCommand,
  type Ride,
} from "./flight-queue";
import { notchStage } from "./flight-route";
import { REST_MS } from "./rest";
import { STORY } from "./flight-steps";
import {
  Envelope,
  Flap,
  Folds,
  Letter,
  Paper,
  Placed,
  Pocket,
  type Tone,
} from "./FlightPaper";
import { NotchWing } from "./NotchWing";

interface FlightInput {
  /** The host's recent flights, oldest first; each is taken once, by its sequence. */
  flights?: readonly HUDFlightCommand[];
  /** These messages reached the bubble: it counts them now. */
  onHeld: (ids: readonly string[]) => void;
}

interface LayerProps {
  mode: HUDMode;
  edge: HUDEdge;
  /** The notch around the notch; the dock's strip otherwise. */
  strip: HUDRect;
  /** Where the dock's ends that flights use sit, shown or not. */
  places: FlightPlaces;
  scene: RefObject<HTMLElement | null>;
  botLogos: boolean;
  reduceMotion: boolean;
  light: boolean;
}

/** Keep the strip awake from the first queued message through the last landing. */
export function useFlightQueue({ flights, onHeld }: FlightInput) {
  const [queue, setQueue] = useState(() => new FlightQueue());
  const seen = useRef(0);
  useEffect(() => {
    const now = performance.now();
    const fresh = (flights ?? []).filter(
      (c) => c.sequence > seen.current && now - c.at < FLIGHT_FRESHNESS_MS,
    );
    seen.current = Math.max(seen.current, flights?.at(-1)?.sequence ?? 0);
    if (fresh.length) setQueue((q) => q.add(fresh));
  }, [flights]);
  return { queue, setQueue, onHeld };
}

export function FlightLayer({
  queue,
  setQueue,
  onHeld,
  folded,
  ...stage
}: LayerProps & ReturnType<typeof useFlightQueue> & { folded: boolean }) {
  // FlightRun measures marks once. Wait for the strip to finish unfolding
  // so both ends use the expanded geometry, even in logos-only mode.
  const [ready, setReady] = useState(!folded);
  useLayoutEffect(() => {
    if (folded) {
      setReady(false);
    } else if (stage.reduceMotion || stage.mode !== "simple") {
      setReady(true);
    } else if (!ready) {
      const timer = setTimeout(() => setReady(true), REST_MS);
      return () => clearTimeout(timer);
    }
  }, [folded, ready, stage.mode, stage.reduceMotion]);
  useLayoutEffect(() => {
    if (folded || !ready) return;
    const time = queue.nextTime();
    if (!Number.isFinite(time)) return;
    const launch = () => {
      const now = Math.max(time, performance.now());
      setQueue((q) => q.launch(now));
    };
    const wait = time - performance.now();
    if (wait <= 0) launch();
    else {
      const timer = setTimeout(launch, Math.ceil(wait));
      return () => clearTimeout(timer);
    }
  }, [queue, setQueue, folded, ready]);
  if (folded || !ready || !queue.active.length) return null;
  return (
    <div
      style={{
        position: "absolute",
        inset: 0,
        pointerEvents: "none",
        zIndex: 6,
      }}
    >
      {queue.active.map((ride) => (
        <FlightRun
          key={ride.id}
          ride={ride}
          {...stage}
          onDone={() => {
            setQueue((q) => q.finish(ride.id));
            if (ride.flight.held) onHeld([ride.flight.held]);
          }}
        />
      ))}
    </div>
  );
}

function FlightRun({
  ride,
  mode,
  edge,
  strip,
  places,
  scene,
  botLogos,
  reduceMotion,
  light,
  onDone,
}: LayerProps & {
  ride: Ride;
  onDone: () => void;
}) {
  const { flight } = ride;
  const notch = mode === "notch";
  const bubbles = {
    from: useRef<HTMLDivElement>(null),
    to: useRef<HTMLDivElement>(null),
  };
  const { reach: grown } = places;
  const stage = notch
    ? notchStage(
        {
          ...strip,
          x: strip.x - grown.head,
          width: strip.width + grown.head + grown.tail,
        },
        ride,
      )
    : null;
  // Around the notch the sender stands left or right for its whole chain.
  const leftSource = flight.fromLeft ? flight.from : flight.to;
  const rightSource = flight.fromLeft ? flight.to : flight.from;
  const [size, setSize] = useState(() => craftSize(notch ? 34 : 44));
  const [dashes, setDashes] = useState<Story["dashes"]>([]);
  const craft = useRef<HTMLDivElement>(null);
  const turn = useRef<HTMLDivElement>(null);
  const mirror = useRef<HTMLDivElement>(null);
  const paper = {
    shade: useRef<HTMLDivElement>(null),
    edge: useRef<HTMLDivElement>(null),
    body: useRef<HTMLDivElement>(null),
  };
  const flap = useRef<SVGSVGElement>(null);
  const pocket = useRef<SVGSVGElement>(null);
  const folds = useRef<SVGSVGElement>(null);
  const sheet = useRef<HTMLDivElement>(null);
  const letter = useRef<HTMLDivElement>(null);
  const second = useRef<HTMLDivElement>(null);
  const trail = useRef<HTMLDivElement>(null);
  const wings = {
    left: useRef<SVGSVGElement>(null),
    right: useRef<SVGSVGElement>(null),
  };
  const bots = {
    left: useRef<HTMLDivElement>(null),
    right: useRef<HTMLDivElement>(null),
  };
  const [puzzled, setPuzzled] = useState<BotCue | null>(null);
  const [plan, setPlan] = useState<FlightPlan | null>(null);

  // First: measure where it happens and plan the story (the trail's dashes
  // and the craft's size are drawn from it).
  useLayoutEffect(() => {
    const measured = stage
      ? notchEnds(stage, flight, places)
      : dockEnds(scene.current!, flight, strip, edge, places, ride);
    setSize(measured.size);
    const hasBubble = Boolean(
      measured.ends.fromBubble || measured.ends.toBubble,
    );
    const delay = notch || hasBubble ? STORY.enter : 0;
    const planned = reduceMotion
      ? null
      : story({
          route: measured.ends.route,
          from: measured.ends.from,
          to: measured.ends.to,
          falls: flight.falls,
          home: measured.ends.home,
          delay,
        });
    setDashes(planned?.dashes ?? []);
    setPlan({ ends: measured.ends, story: planned });
  }, []);

  // Then: hand every part its keyframes.
  useLayoutEffect(() => {
    if (!plan) return;
    return playFlight(
      {
        bubbles,
        craft,
        turn,
        mirror,
        paper,
        flap,
        pocket,
        folds,
        sheet,
        letter,
        second,
        trail,
        wings,
        bots,
      },
      plan,
      { flight, notch, stage, onDone, setPuzzled },
    );
  }, [plan]);

  const ink = light ? "rgba(28,28,36,0.85)" : "rgba(0,0,0,0.6)";
  // The paper's edge and shadow are copies of its outline drawn under it, not
  // CSS filters: the app's compositor drops a filter over animated layers.
  const tone: Tone = {
    ink,
    edge: light ? "rgba(28,28,36,0.8)" : "rgba(0,0,0,0.5)",
    shade: light ? "rgba(0,0,0,0.16)" : "rgba(0,0,0,0.3)",
  };
  // The plane's line, as bold as the reference icon's at this size.
  const line = Math.max(1.3, size.width / 18);
  const dashColor = light ? "rgba(36,36,48,0.75)" : "rgba(255,255,255,0.75)";
  const ends = plan?.ends;
  return (
    <div
      className="hud-flight"
      aria-hidden="true"
      style={{
        position: "absolute",
        inset: 0,
        zIndex: stage ? "auto" : 6,
        pointerEvents: "none",
      }}
    >
      {stage &&
        !reduceMotion &&
        (["left", "right"] as const).map((side) => (
          <NotchWing
            key={side}
            side={side}
            stage={stage}
            source={side === "left" ? leftSource : rightSource}
            sending={(side === "left") === flight.fromLeft}
            puzzled={puzzled}
            botLogos={botLogos}
            wingRef={wings[side]}
            botRef={bots[side]}
          />
        ))}
      {(
        [
          ["from", ends?.fromBubble],
          ["to", ends?.toBubble],
        ] as const
      ).map(
        ([role, bubble]) =>
          bubble && (
            <div
              key={role}
              ref={bubbles[role]}
              data-flight-device={bubble.source}
              style={{
                position: "absolute",
                left: bubble.center.x - bubble.side / 2,
                top: bubble.center.y - bubble.side / 2,
                width: bubble.side,
                height: bubble.side,
                borderRadius: "50%",
                background: light
                  ? "rgba(251,253,255,.96)"
                  : "rgba(9,9,11,.97)",
                boxShadow:
                  "inset 0 0 0 1px rgba(128,154,185,.38), 0 2px 5px rgba(0,0,0,.18)",
                display: "grid",
                placeItems: "center",
                overflow: "hidden",
              }}
            >
              {isDevice(bubble.source) ? (
                <FlightDevice
                  source={bubble.source}
                  light={light}
                  size={Math.round(bubble.side * 0.63)}
                />
              ) : (
                <HUDArtwork
                  source={bubble.source}
                  light={light}
                  size={Math.round(bubble.side * 0.72)}
                />
              )}
            </div>
          ),
      )}
      <div ref={trail}>
        {dashes.map((dash, index) => (
          <span
            key={index}
            data-dash
            style={{
              position: "absolute",
              left: -3,
              top: -0.9,
              width: 6,
              height: 1.8,
              borderRadius: 1,
              background: dashColor,
              translate: dash.translate,
              rotate: dash.rotate,
              opacity: 0,
            }}
          />
        ))}
      </div>
      <div
        ref={letter}
        style={{
          position: "absolute",
          left: -size.width * 0.31,
          top: -size.height * 0.38,
          width: size.width * 0.62,
          height: size.height * 0.76,
          opacity: 0,
        }}
      >
        <Letter tone={tone} />
      </div>
      {reduceMotion && ends ? (
        <>
          <Placed at={ends.start} refTo={craft} size={size}>
            <Envelope open={false} tone={tone} />
          </Placed>
          <Placed at={ends.end} refTo={second} size={size}>
            <Envelope open tone={tone} />
          </Placed>
        </>
      ) : (
        <div ref={craft} style={{ position: "absolute", left: 0, top: 0 }}>
          <div style={{ opacity: 0 }}>
            <div
              ref={turn}
              style={{
                position: "absolute",
                left: -size.width / 2,
                top: -size.height / 2,
                width: size.width,
                height: size.height,
              }}
            >
              <div ref={mirror} style={{ position: "absolute", inset: 0 }}>
                <div style={{ position: "absolute", inset: 0 }}>
                  <div ref={sheet} style={{ position: "absolute", inset: 0 }}>
                    <Paper tone={tone} refs={paper}>
                      <Pocket ink={ink} refTo={pocket} />
                    </Paper>
                  </div>
                  <Flap ink={ink} refTo={flap} open />
                  <Folds
                    tone={tone}
                    line={line}
                    height={size.height}
                    refTo={folds}
                  />
                </div>
              </div>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
