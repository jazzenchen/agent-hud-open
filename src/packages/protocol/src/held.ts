// The messages between agents that wait for the person, as the host sends
// them with each change (`hud:held`).

/** What the person can do with one: put it into its session's turn in
 * progress, queue it, go to its session, withdraw it, or let go of one
 * nobody can tell the fate of. Only what can be done now is offered. */
export type HeldAction = "steer" | "queue" | "open" | "cancel" | "dismiss";

export interface HeldMessage {
  id: string;
  sentAtMs: number;
  from: { client: string; title: string | null };
  to: { client: string; title: string | null; sessionId: string };
  /** The sender's own words; their start, when they are very long. */
  text: string;
  /** Why it waits, as a code the screen words (`heldReason`); the reason its
   * sender was told is never sent here. */
  code: string;
  /** Queued: it still goes in by itself, should its session take it. Parked:
   * nothing has it. Unsure: it may have gone in, and is never sent again.
   * Too late: it went in before it could be withdrawn. */
  stage: "queued" | "withdrawing" | "parked" | "sending" | "unsure" | "tooLate";
  actions: HeldAction[];
}

export interface HeldView {
  /** Newest first. */
  messages: HeldMessage[];
}
