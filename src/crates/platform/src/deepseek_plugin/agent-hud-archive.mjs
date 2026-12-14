// The last part of Agent HUD's plugin for DeepSeek Harness: the sessions the
// app asks this host to archive or restore (archives/<host>/<id>.json).
// Harness's own registry does it, as its session menu does. A session with a
// turn, a job or a reminder running is refused by Harness and never stopped
// for it; the file then says it is `active`, so the app asks again later.
// Like agent-hud-inbox.mjs it is not a module of its own: everything it uses
// comes from its caller there.

/** Archives or restores each session the app left for this host. */
function archiver({ fs, path, service, read, write, now, quietly, NAME, folder, host }) {
  const act = async (file, request) => {
    const registry = service("workspaceRegistry");
    const call = request.archived ? registry?.archiveSession : registry?.unarchiveSession;
    const takenAt = now();
    write(file, { takenAt });
    const became = (what) => quietly(() => write(file, { takenAt, ...what }));
    if (typeof call !== "function")
      return became({ refused: "This DeepSeek Harness cannot archive a session" });
    try {
      await call.call(registry, request.sessionId);
      became({ doneAt: now() });
    } catch (error) {
      became({
        refused: String(error?.message ?? error),
        ...(error?.name === "WorkspaceActiveSessionError" ? { active: true } : {}),
      });
    }
  };
  return () => {
    const dir = folder("archives", String(host));
    let names;
    try {
      names = fs.readdirSync(dir).filter((entry) => entry.endsWith(".json"));
    } catch {
      return;
    }
    for (const entry of names) {
      const file = path.join(dir, entry);
      const request = read(file);
      if (
        !request ||
        request.takenAt !== undefined ||
        typeof request.archived !== "boolean" ||
        !NAME.test(String(request.sessionId)) ||
        !(request.expiresAt > now())
      )
        continue;
      quietly(() => act(file, request));
    }
  };
}
