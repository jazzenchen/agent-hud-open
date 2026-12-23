import { ChevronDown, ChevronUp, GripVertical } from "lucide-react";
import { Button } from "@agent-hud/ui/components/button";
import type { Translate } from "@agent-hud/ui/format";

/** Swaps `id` with its neighbour among `visible`, inside the full `order`
 * (which may keep ids that are not on screen, so their places survive a
 * failed read). Returns `order` unchanged at either end. */
export function moveAmong(
  order: string[],
  visible: string[],
  id: string,
  direction: -1 | 1,
) {
  const at = visible.indexOf(id);
  const neighbour = visible[at + direction];
  if (at < 0 || !neighbour) return order;
  const next = [...order];
  const left = next.indexOf(id),
    right = next.indexOf(neighbour);
  if (left < 0 || right < 0) return order;
  [next[left], next[right]] = [next[right], next[left]];
  return next;
}

/** Up and down icon buttons for one item of a list. `name` finishes the
 * buttons' spoken labels ("Move up Current session"). */
export function ReorderButtons({
  t,
  name,
  first,
  last,
  disabled = false,
  move,
}: {
  t: Translate;
  name: string;
  first: boolean;
  last: boolean;
  disabled?: boolean;
  move: (direction: -1 | 1) => void;
}) {
  return (
    <>
      <Button
        variant="ghost"
        size="icon-xs"
        aria-label={t("Move up {{name}}", { name })}
        disabled={disabled || first}
        onClick={() => move(-1)}
      >
        <ChevronUp size={13} />
      </Button>
      <Button
        variant="ghost"
        size="icon-xs"
        aria-label={t("Move down {{name}}", { name })}
        disabled={disabled || last}
        onClick={() => move(1)}
      >
        <ChevronDown size={13} />
      </Button>
    </>
  );
}

/** `order` with `from` put where `to` is, among `visible`; ids not on
 * screen keep their places. */
export function dropAmong(
  order: string[],
  visible: string[],
  from: string,
  to: string,
) {
  if (from === to || !visible.includes(from) || !visible.includes(to))
    return order;
  const moved = visible.filter((id) => id !== from);
  // Dropped on a later row it goes after it, on an earlier one before it.
  const at =
    moved.indexOf(to) + (visible.indexOf(from) < visible.indexOf(to) ? 1 : 0);
  moved.splice(at, 0, from);
  const places = order.filter((id) => visible.includes(id));
  if (places.length !== visible.length) return order;
  let next = 0;
  return order.map((id) => (visible.includes(id) ? moved[next++] : id));
}

/** The handle a row is dragged by. With the keyboard it takes the focus,
 * and the up and down arrows move the row; a screen reader hears that. */
export function Grip({
  t,
  name,
  disabled = false,
  move,
}: {
  t: Translate;
  name: string;
  disabled?: boolean;
  move: (direction: -1 | 1) => void;
}) {
  return (
    <button
      type="button"
      className="agents-grip-button"
      style={{ touchAction: "none" }}
      aria-label={t("Move {{name}}: drag it, or press the up or down arrow", {
        name,
      })}
      title={t("Drag to reorder")}
      disabled={disabled}
      onKeyDown={(event) => {
        if (event.key !== "ArrowUp" && event.key !== "ArrowDown") return;
        event.preventDefault();
        move(event.key === "ArrowUp" ? -1 : 1);
      }}
    >
      <GripVertical size={13} />
    </button>
  );
}
