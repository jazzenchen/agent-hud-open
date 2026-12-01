// The extension's panel in Gemini's page: what Gemini asked of Agent HUD, waiting for the person's word; messages held
// back; and whether the bridge answers. It lives in a closed shadow root, so neither Gemini's styles nor its page's
// changes touch it, and every word in it is set as text, never as markup: what Gemini or an agent wrote stays words.
(() => {
  // A page cut off from the extension (`content.js`) still shows cards, though `chrome` throws there.
  const t = (key, ...subs) => {
    try {
      return chrome.i18n.getMessage(key, subs.map(String)) || key;
    } catch {
      return key;
    }
  };
  const STYLE = `
:host { all: initial; }
.panel { position: fixed; top: 64px; right: 16px; z-index: 2147483000; width: 340px; max-height: 60vh;
  display: flex; flex-direction: column; overflow: hidden; color: #1f1f1f; background: #fffffff2;
  font: 13px/1.45 -apple-system, BlinkMacSystemFont, "PingFang SC", "Segoe UI", sans-serif;
  border: 1px solid #d6d6d6; border-radius: 12px; box-shadow: 0 6px 24px rgba(0, 0, 0, .14); }
.panel.silent { display: none; }
.panel.folded .cards { display: none; }
header { display: flex; align-items: center; gap: 8px; padding: 8px 10px; border-bottom: 1px solid #e6e6e6; }
.panel.folded header { border-bottom: 0; }
.title { font-weight: 600; }
.status { flex: 1; min-width: 0; color: #666; font-size: 12px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.dot { flex: none; width: 8px; height: 8px; border-radius: 50%; background: #9e9e9e; }
.dot.ok { background: #1e8e3e; } .dot.warn { background: #f29900; } .dot.offline { background: #d93025; }
.cards { overflow-y: auto; padding: 8px; display: flex; flex-direction: column; gap: 8px; }
.cards:empty { display: none; }
.card { border: 1px solid #e3e3e3; border-radius: 10px; padding: 8px 10px; background: #fafafa; }
.card.warn { border-color: #f29900; background: #fff8e6; }
.card.bad { border-color: #d93025; background: #fdecea; }
.card.good { border-color: #1e8e3e; }
.head { display: flex; gap: 6px; align-items: flex-start; font-weight: 600; }
.label { flex: 1; word-break: break-word; }
.body { margin: 6px 0 0; max-height: 180px; overflow: auto; white-space: pre-wrap; word-break: break-word; padding: 6px;
  font: 12px/1.5 ui-monospace, SFMono-Regular, Menlo, monospace; background: #fff; border: 1px solid #eee; border-radius: 6px; }
.note { margin-top: 6px; color: #555; font-size: 12px; white-space: pre-wrap; word-break: break-word; }
.row { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 8px; }
button { font: inherit; color: inherit; cursor: pointer; padding: 4px 10px; border-radius: 8px; border: 1px solid #c9c9c9; background: #fff; }
button.primary { color: #fff; background: #0b57d0; border-color: #0b57d0; }
button.ghost { padding: 2px 6px; border: 0; background: transparent; color: #555; }
[hidden] { display: none !important; }
@media (prefers-color-scheme: dark) {
  .panel { color: #e8e8e8; background: #1f1f1ff2; border-color: #3c3c3c; }
  header { border-color: #333; }
  .card { background: #262626; border-color: #3a3a3a; } .card.warn { background: #3a2f12; } .card.bad { background: #3b1d1b; }
  .body { background: #181818; border-color: #333; }
  .note, .status, button.ghost { color: #aaa; }
  button { background: #2b2b2b; border-color: #444; }
}`;

  function element(tag, className, text) {
    const node = document.createElement(tag);
    if (className) node.className = className;
    if (text !== undefined) node.textContent = text;
    return node;
  }

  function create({ onRoster }) {
    const dismiss = t("dismiss"); // read while the extension is there
    const host = document.createElement("agent-hud-gemini-web");
    const root = host.attachShadow({ mode: "closed" });
    const style = element("style");
    style.textContent = STYLE;
    const panel = element("section", "panel folded silent");
    const header = element("header");
    const dot = element("span", "dot");
    const status = element("span", "status");
    const roster = element("button", "ghost", t("roster"));
    const fold = element("button", "ghost", "+");
    const cards = element("div", "cards");
    header.append(dot, element("b", "title", t("title")), status, roster, fold);
    panel.append(header, cards);
    root.append(style, panel);
    (document.body ?? document.documentElement).append(host);
    const folded = (value) => {
      panel.classList.toggle("folded", value);
      fold.textContent = value ? "+" : "–";
    };
    const toggle = () => {
      const hidden = panel.classList.toggle("silent");
      if (!hidden) folded(false);
    };
    roster.addEventListener("click", () => onRoster());
    fold.addEventListener("click", () => {
      if (!panel.classList.contains("folded")) {
        folded(true);
        panel.classList.add("silent");
      } else {
        folded(false);
      }
    });

    function card({
      title,
      body = "",
      note = "",
      tone = "plain",
      actions = [],
      hidden = false,
    }) {
      const box = element("article", "card " + tone);
      const label = element("span", "label");
      const close = element("button", "ghost", "×");
      close.title = dismiss;
      close.addEventListener("click", () => box.remove());
      const head = element("div", "head");
      head.append(label, close);
      const text = element("pre", "body");
      const foot = element("div", "note");
      const row = element("div", "row");
      box.append(head, text, foot, row);
      cards.prepend(box);
      while (cards.children.length > 12) cards.lastElementChild.remove();
      // Keep the page completely silent: only reveal if the user toggled the panel open via the toolbar icon.
      if (!panel.classList.contains("silent")) folded(false);
      const handle = {
        update(next) {
          if (next.title !== undefined) label.textContent = next.title;
          if (next.body !== undefined) text.textContent = next.body;
          text.hidden =
            Boolean(next.hidden ?? text.dataset.hidden === "1") ||
            !text.textContent;
          if (next.hidden !== undefined)
            text.dataset.hidden = next.hidden ? "1" : "";
          if (next.note !== undefined) foot.textContent = next.note;
          foot.hidden = !foot.textContent;
          if (next.tone) box.className = "card " + next.tone;
          if (next.actions) {
            row.replaceChildren(
              ...next.actions.map(({ label: words, primary, run }) => {
                const button = element(
                  "button",
                  primary ? "primary" : "",
                  words,
                );
                button.addEventListener("click", () => run(handle));
                return button;
              }),
            );
          }
          row.hidden = !row.children.length;
          return handle;
        },
        remove: () => box.remove(),
      };
      return handle.update({ title, body, note, tone, actions, hidden });
    }

    return {
      status(kind, words) {
        dot.className = "dot " + kind;
        status.textContent = words ?? "";
        status.title = words ?? "";
      },
      card,
      toggle,
    };
  }

  globalThis.AgentHudGeminiPanel = { create };
})();
