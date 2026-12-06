// A new session's permission modes in the send window: which the start
// offers, in the order shown, and which one it starts in.
import type {
  InspectLevel,
  InspectTarget,
  InspectTargets,
} from "@agent-hud/protocol";

/** The modes a new session of `client` may start in, those that never ask
 * last; empty where it takes none. */
export function levelsOf(targets: InspectTargets | null, client: string) {
  const levels =
    targets?.starts.find((start) => start.client === client)?.permissions ?? [];
  return [
    ...levels.filter((level) => !level.neverAsks),
    ...levels.filter((level) => level.neverAsks),
  ];
}

/** The mode `target` starts in: the one chosen while it is offered, else
 * the agent's default. */
export function levelOf(
  target: InspectTarget,
  levels: InspectLevel[],
): InspectLevel | undefined {
  const chosen =
    target.kind === "new"
      ? levels.find((level) => level.id === target.permission)
      : undefined;
  return chosen ?? levels.find((level) => level.default);
}
