import assert from "node:assert/strict";
import { test } from "node:test";
import { grabReorder } from "../src/settings/agents/pointer-reorder.ts";

interface FakeRow {
  dataset: { reorderItem?: string };
  closest: (selector: string) => FakeRow | null;
}

function makeRow(id: string): FakeRow {
  const row: FakeRow = {
    dataset: { reorderItem: id },
    closest: (selector: string) =>
      selector === "[data-reorder-item]" ? row : null,
  };
  return row;
}

function makeHost(rowsByY: (y: number) => FakeRow | null, owned: Set<FakeRow>) {
  const listeners = new Map<string, Set<(e: PointerEvent) => void>>();
  let captured: number | null = null;
  const container = {
    contains: (el: unknown) => owned.has(el as FakeRow),
  } as unknown as Element;
  const node = {
    ownerDocument: {
      elementFromPoint: (_x: number, y: number) => rowsByY(y),
    },
    setPointerCapture: (id: number) => {
      captured = id;
    },
    hasPointerCapture: (id: number) => captured === id,
    releasePointerCapture: (id: number) => {
      if (captured === id) captured = null;
    },
    addEventListener: (type: string, fn: (e: PointerEvent) => void) => {
      let set = listeners.get(type);
      if (!set) {
        set = new Set();
        listeners.set(type, set);
      }
      set.add(fn);
    },
    removeEventListener: (type: string, fn: (e: PointerEvent) => void) => {
      listeners.get(type)?.delete(fn);
    },
  } as unknown as HTMLElement;
  const emit = (type: string, pointerId: number, clientY: number) => {
    const event = {
      type,
      pointerId,
      clientX: 20,
      clientY,
    } as unknown as PointerEvent;
    for (const fn of [...(listeners.get(type) ?? [])]) fn(event);
  };
  const listenerCount = () =>
    [...listeners.values()].reduce((sum, set) => sum + set.size, 0);
  return {
    container,
    node,
    emit,
    listenerCount,
    isCaptured: () => captured !== null,
  };
}

function downEvent(
  node: HTMLElement,
  {
    interactive = false,
    button = 0,
    isPrimary = true,
    pointerId = 1,
    clientY = 10,
  } = {},
) {
  let prevented = false;
  return {
    event: {
      currentTarget: node,
      target: {
        closest: () => (interactive ? {} : null),
      } as unknown as EventTarget,
      isPrimary,
      button,
      pointerId,
      clientX: 20,
      clientY,
      preventDefault: () => {
        prevented = true;
      },
    },
    wasPrevented: () => prevented,
  };
}

test("pointer reorder highlights targets, commits on pointerup, and releases capture", () => {
  const rowA = makeRow("a");
  const rowB = makeRow("b");
  const foreign = makeRow("b");
  const { container, node, emit, listenerCount, isCaptured } = makeHost(
    (y) => (y < 30 ? rowA : y < 60 ? rowB : foreign),
    new Set([rowA, rowB]),
  );
  const targets: (string | null)[] = [];
  const drops: string[] = [];
  const { event, wasPrevented } = downEvent(node);

  assert.equal(
    grabReorder(event, {
      items: ["a", "b"],
      source: "a",
      container,
      onTarget: (id) => targets.push(id),
      onDrop: (to) => drops.push(to),
    }),
    true,
  );
  assert.equal(wasPrevented(), true);
  assert.equal(isCaptured(), true);

  // Jitter under 4px and rows outside the same container are ignored.
  emit("pointermove", 1, 12);
  emit("pointermove", 1, 80);
  // Moving onto a sibling row highlights it; unrelated pointers are ignored.
  emit("pointermove", 2, 45);
  emit("pointermove", 1, 45);
  emit("pointerup", 1, 45);

  assert.deepEqual(targets, [null, null, "b", null]);
  assert.deepEqual(drops, ["b"]);
  assert.equal(isCaptured(), false);
  assert.equal(listenerCount(), 0);
});

test("pointer reorder cancels cleanly without dropping on pointercancel or lostpointercapture", () => {
  for (const endType of ["pointercancel", "lostpointercapture"] as const) {
    const rowA = makeRow("a");
    const rowB = makeRow("b");
    const { container, node, emit, listenerCount, isCaptured } = makeHost(
      (y) => (y < 30 ? rowA : rowB),
      new Set([rowA, rowB]),
    );
    const drops: string[] = [];
    const targets: (string | null)[] = [];
    const { event } = downEvent(node);

    assert.equal(
      grabReorder(event, {
        items: ["a", "b"],
        source: "a",
        container,
        onTarget: (id) => targets.push(id),
        onDrop: (to) => drops.push(to),
      }),
      true,
    );
    emit("pointermove", 1, 45);
    emit(endType, 1, 45);

    assert.deepEqual(drops, []);
    assert.equal(targets.at(-1), null);
    assert.equal(isCaptured(), false);
    assert.equal(listenerCount(), 0);
  }
});

test("pointer reorder ignores interactive controls, non-primary buttons, disabled state, and lone items", () => {
  const rowA = makeRow("a");
  const { container, node, listenerCount } = makeHost(
    () => rowA,
    new Set([rowA]),
  );
  const cases = [
    { event: downEvent(node, { interactive: true }).event, items: ["a", "b"] },
    { event: downEvent(node, { button: 2 }).event, items: ["a", "b"] },
    { event: downEvent(node, { isPrimary: false }).event, items: ["a", "b"] },
    { event: downEvent(node).event, items: ["a", "b"], disabled: true },
    { event: downEvent(node).event, items: ["a"] },
  ];
  for (const item of cases) {
    assert.equal(
      grabReorder(item.event, {
        items: item.items,
        source: "a",
        disabled: item.disabled,
        container,
        onTarget: () => {
          throw new Error("should not target");
        },
        onDrop: () => {
          throw new Error("should not drop");
        },
      }),
      false,
    );
  }
  assert.equal(listenerCount(), 0);
});
