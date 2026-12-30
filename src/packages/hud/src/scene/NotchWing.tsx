import type { RefObject } from "react";
import { ClipboardCopy, Send } from "lucide-react";
import { isDevice } from "./flight-device";
import { FlightDevice } from "./FlightDevice";
import { BotMark } from "../BotMark";
import { botState, type BotCue } from "../bots/bot-state";
import { islandPath } from "../geometry";
import { HELD, PERSON } from "./flight-queue";
import type { NotchStage } from "./flight-route";

// At work, so each is drawn as its robot from the first frame (a calm mark
// would first show its logo and turn into the robot after a second).
const facing = (side: "left" | "right") =>
  botState({ look: "plain", facing: side === "left" ? "right" : "left" });

/** Around the notch, where agents have no marks: a small wing growing out of
 * the notch's side, with the agent's robot peeking out of it, or the
 * icon of the dock's end the flight uses. */
export function NotchWing({
  side,
  stage,
  source,
  sending,
  puzzled,
  botLogos,
  wingRef,
  botRef,
}: {
  side: "left" | "right";
  stage: NotchStage;
  source: string;
  /** This side sends the flight: its robot is left puzzled by a fall. */
  sending: boolean;
  puzzled: BotCue | null;
  botLogos: boolean;
  wingRef: RefObject<SVGSVGElement | null>;
  botRef: RefObject<HTMLDivElement | null>;
}) {
  const wing = stage.wings[side];
  const End = source === PERSON ? ClipboardCopy : source === HELD ? Send : null;
  return (
    <div>
      <svg
        ref={wingRef}
        width={wing.width}
        height={stage.height}
        style={{
          position: "absolute",
          left: wing.x,
          top: stage.top,
          overflow: "visible",
          transformOrigin: side === "left" ? "right center" : "left center",
          scale: "0 1",
        }}
      >
        <path
          d={islandPath(wing.width, stage.height, stage.flare, stage.radius)}
          fill="#000"
        />
      </svg>
      <div
        ref={botRef}
        style={{
          position: "absolute",
          left:
            (side === "left" ? stage.left.x : stage.right.x) - stage.bot / 2,
          top: stage.top + (stage.height - stage.bot) / 2,
          width: stage.bot,
          height: stage.bot,
          zIndex: 1,
          opacity: 0,
        }}
      >
        {isDevice(source) ? (
          <FlightDevice source={source} size={stage.bot} />
        ) : End ? (
          <End
            size={Math.round(stage.bot * 0.62)}
            strokeWidth={2}
            color="rgba(255,255,255,0.86)"
            style={{ display: "block", margin: "auto", height: "100%" }}
          />
        ) : (
          <BotMark
            source={source}
            size={stage.bot}
            state={facing(side)}
            cue={sending ? puzzled : null}
            enabled={botLogos}
            light={false}
            awake
          />
        )}
      </div>
    </div>
  );
}
