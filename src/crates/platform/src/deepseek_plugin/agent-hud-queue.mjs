// The fourth part of Agent HUD's plugin for DeepSeek Harness: words that
// wait in Harness's own queue behind a turn (Open #145). Like the other
// parts it is joined after agent-hud.mjs (`SCRIPT` in mod.rs), and is not a
// module of its own. The file of such words says `queuedAt`, with Harness's
// `itemId`; it gets `startedAt` once a turn takes them from that queue, or
// `cancelledAt` once a withdrawal the app left beside it (<id>.cancel) took
// them out through Harness's `updateQueue`.

/** What follows the words in Harness's queue for `inbox`. */
function queueFollower({ fs, path, service, write, now, quietly, roots }) {
  /**
   * Harness's id of the words the app left as `requestId`, while they still
   * wait in the session's own queue; null once they are not there, and
   * undefined when this Harness does not say (no live agent, or no inbox).
   */
  const queuedItem = (sessionId, requestId) => {
    let inbox;
    try {
      inbox = roots().find((agent) => agent?.id === sessionId)?.inbox;
    } catch {
      return undefined;
    }
    if (inbox === undefined || inbox === null) return undefined;
    const items = [...(inbox.nextTurn ?? []), ...(inbox.nextStep ?? [])];
    const found = items.find((item) => String(item?.source?.rpcId ?? "") === requestId);
    return found === undefined ? null : String(found.id);
  };
  /**
   * Follows words that wait in Harness's queue: once they leave it, their
   * turn began; while they are there, a withdrawal takes them out. Harness
   * refuses to remove an item a turn has taken, so the two never cross.
   */
  const removing = new Set();
  const followQueued = (sessionId, file, prompt) => {
    if (removing.has(file)) return;
    const item = queuedItem(sessionId, path.basename(file, ".json"));
    if (item === undefined) return;
    if (item === null || item !== prompt.itemId) return write(file, { ...prompt, startedAt: now() });
    if (!fs.existsSync(file.slice(0, -5) + ".cancel")) return;
    const controller = service("sessionController");
    if (typeof controller?.updateQueue !== "function") return;
    removing.add(file);
    Promise.resolve()
      .then(() => controller.updateQueue({ sessionId, itemId: item, action: { kind: "remove" } }))
      .then(
        () => quietly(() => write(file, { ...prompt, cancelledAt: now() })),
        (error) => {
          // Taken by a turn meanwhile: the next look sees it gone.
          const gone = /queue-item-not-found|no longer pending/.test(
            String(error?.code ?? "") + " " + String(error?.message ?? error),
          );
          if (gone) quietly(() => write(file, { ...prompt, startedAt: now() }));
        },
      )
      .finally(() => removing.delete(file));
  };
  const queuedNow = (prompt) =>
    prompt?.queuedAt !== undefined &&
    typeof prompt.itemId === "string" &&
    prompt.startedAt === undefined &&
    prompt.cancelledAt === undefined &&
    prompt.refused === undefined &&
    prompt.expiredAt === undefined;
  return { queuedItem, followQueued, queuedNow };
}
