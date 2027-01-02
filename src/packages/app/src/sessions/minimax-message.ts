// One answer about driving a MiniMax Code session's command line now.
export interface SendReadiness {
  ready: boolean;
  /** Why it is not drivable, in the app's language; null when it is. */
  note: string | null;
}
/** Whether the message card for one of MiniMax Code's sessions may show:
 * only where its command line is drivable now. An answer still on its way
 * hides the card, and so does a missing one. */
export function minimaxMessageShown(readiness: SendReadiness | null): boolean {
  return readiness?.ready === true;
}
