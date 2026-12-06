// Permission modes in the send window: which a place offers, in the order
// shown, which one it runs in, and what goes with a message.
import type {
  InspectLevel,
  InspectTarget,
  InspectTargets,
} from "@agent-hud/protocol";

type Level = Pick<InspectLevel, "id" | "name" | "default" | "neverAsks">;

/** Modes that never ask go last. */
function neverAskingLast(levels: Level[]) {
  return [
    ...levels.filter((level) => !level.neverAsks),
    ...levels.filter((level) => level.neverAsks),
  ];
}

/** The modes `target` may run in: a new session's, those its start offers;
 * a session's, those a message may change it to now. Empty where there is
 * nothing to choose. */
export function levelsFor(
  targets: InspectTargets | null,
  target: InspectTarget,
): Level[] {
  if (target.kind === "new")
    return neverAskingLast(
      targets?.starts.find((start) => start.client === target.client)
        ?.permissions ?? [],
    );
  const row = targets?.sessions.find(
    (session) =>
      session.client === target.client && session.id === target.sessionId,
  );
  return neverAskingLast(row?.permissions ?? []);
}

/** The mode `target` runs in now: a session's own, as far as it is known;
 * a new session's, the agent's default. */
export function currentLevel(
  targets: InspectTargets | null,
  target: InspectTarget,
): string | null {
  if (target.kind === "new")
    return (
      levelsFor(targets, target).find((level) => level.default)?.id ?? null
    );
  return (
    targets?.sessions.find(
      (session) =>
        session.client === target.client && session.id === target.sessionId,
    )?.permission ?? null
  );
}

/** The mode shown chosen: the one picked while it is offered, else the one
 * it runs in now. Null where that is not known. */
export function chosenLevel(
  targets: InspectTargets | null,
  target: InspectTarget,
): Level | undefined {
  const levels = levelsFor(targets, target);
  const id = target.permission ?? currentLevel(targets, target);
  return levels.find((level) => level.id === id);
}

/** `target` with `id` picked: carried with the message only where it
 * changes the mode; picking the current one leaves it as it is. */
export function pick(
  targets: InspectTargets | null,
  target: InspectTarget,
  id: string,
): InspectTarget {
  const { permission: _old, ...rest } = target;
  return id === currentLevel(targets, target)
    ? rest
    : { ...rest, permission: id };
}

/** `target` without a mode its place no longer offers. */
export function stillOffered(
  target: InspectTarget | null,
  targets: InspectTargets,
): InspectTarget | null {
  if (!target || target.permission === undefined) return target;
  if (
    levelsFor(targets, target).some((level) => level.id === target.permission)
  )
    return target;
  const { permission: _gone, ...rest } = target;
  return rest;
}
