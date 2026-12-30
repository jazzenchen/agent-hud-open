// A host's flight between two agents' marks, or from the person's bubble to
// an agent's: independent flights with bounded concurrency.

/** The person as a flight's sender (the host's `PERSON`): their words from
 * the clipboard window leave from its end of the dock, the bubble, or around
 * the notch from that end's side, the right. */
export const PERSON = "person";
/** The bubble of messages that wait for the person, as an end of a flight
 * (the host's `HELD`): one that was not taken goes there, and one the person
 * sends leaves from there. */
export const HELD = "held";

/** One flight the host asked for (the host's `Flight`). */
export interface HUDFlight {
  /** Flights between the same two ends share a lane. */
  lane: string;
  /** An agent's source, `PERSON` or `HELD`. */
  from: string;
  /** An agent's source or `HELD`. */
  to: string;
  /** Around the notch, the sender stands on the left; otherwise on the right. */
  fromLeft: boolean;
  /** The receiver appears first, then catches it. */
  arrives: boolean;
  /** It falls halfway and the sender is left puzzled. */
  falls: boolean;
  /** The message was not taken and waits for the person under this id: the
   * plane turns round beside the receiver, unless it starts there (`to` is
   * `HELD`), and flies into the bubble. */
  held?: string;
}
/** What the host sends each HUD: a flight, its arrival order and when it
 * came (`performance.now()`): a scene that mounts later does not replay it. */
export interface HUDFlightCommand {
  flight: HUDFlight;
  sequence: number;
  at: number;
}
/** How old a flight may be when its scene first sees it. */
export const FLIGHT_FRESHNESS_MS = 2000;
export const MAX_FLIGHTS = 6;
export const TAKEOFF_GAP_MS = 300;

export interface Ride {
  flight: HUDFlight;
  id: number;
  started: number;
  track: number;
  left: number;
  right: number;
}

const sideOf = (f: HUDFlight, side: "left" | "right") =>
  (side === "left") === f.fromLeft ? f.from : f.to;

function freeSlot(used: number[]) {
  let slot = 0;
  while (used.includes(slot)) slot++;
  return slot;
}

// Share the same mark, but leave different agents their own notch wings.
function wing(
  active: readonly Ride[],
  next: HUDFlight,
  side: "left" | "right",
) {
  const same = active.find(
    (r) => sideOf(r.flight, side) === sideOf(next, side),
  );
  return same?.[side] ?? freeSlot(active.map((r) => r[side]));
}

function readyAt(active: readonly Ride[], flight: HUDFlight) {
  let at = 0;
  for (const ride of active) {
    const f = ride.flight;
    if (
      f.from === flight.from &&
      f.to === flight.to &&
      (f.from !== f.to || f.fromLeft === flight.fromLeft)
    )
      at = Math.max(at, ride.started + TAKEOFF_GAP_MS);
  }
  return at;
}

/** Times start after unfolding. A busy route never blocks an unrelated one. */
export class FlightQueue {
  readonly active: readonly Ride[];
  readonly waiting: readonly HUDFlightCommand[];
  constructor(
    active: readonly Ride[] = [],
    waiting: readonly HUDFlightCommand[] = [],
  ) {
    this.active = active;
    this.waiting = waiting;
  }
  get busy() {
    return this.active.length > 0 || this.waiting.length > 0;
  }
  add(commands: readonly HUDFlightCommand[]) {
    return new FlightQueue(this.active, [...this.waiting, ...commands]);
  }
  nextTime() {
    if (this.active.length >= MAX_FLIGHTS) return Infinity;
    return this.waiting.reduce(
      (time, c) => Math.min(time, readyAt(this.active, c.flight)),
      Infinity,
    );
  }
  launch(now: number) {
    const active = [...this.active];
    const waiting: HUDFlightCommand[] = [];
    for (const command of this.waiting) {
      const flight = command.flight;
      if (active.length >= MAX_FLIGHTS || readyAt(active, flight) > now) {
        waiting.push(command);
        continue;
      }
      active.push({
        id: command.sequence,
        flight,
        started: now,
        track: freeSlot(active.map((r) => r.track)),
        left: wing(active, flight, "left"),
        right: wing(active, flight, "right"),
      });
    }
    return active.length === this.active.length
      ? this
      : new FlightQueue(active, waiting);
  }
  finish(id: number) {
    return new FlightQueue(
      this.active.filter((r) => r.id !== id),
      this.waiting,
    );
  }
}
