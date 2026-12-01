// What the extension knows of Gemini's page, in one place: when Gemini changes its page, this is the file to update.
// Checked on gemini.google.com on 2026-11-28 (Chinese and English interfaces read alike: buttons are told by their icon,
// never by their label). The prompt is a Quill editor in `rich-textarea`; the button beside it shows `arrow_upward` to
// send and `stop` while Gemini answers; each answer is a `model-response` whose `message-actions` appear once it is
// complete; code is `code-block … pre > code`; a conversation's id is the last part of its address.
(() => {
  const $ = (selector, root = document) => root.querySelector(selector);
  const $$ = (selector, root = document) => [
    ...root.querySelectorAll(selector),
  ];
  const icon = (button) =>
    button.querySelector("mat-icon")?.getAttribute("fonticon") ?? "";
  const buttons = () => $$("button", $("input-area-v2") ?? document);
  const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

  const page = {
    /** The conversation's id, from `/app/<id>` (or a Gem's `/gem/<gem>/<id>`); null for a chat not sent yet. */
    conversation() {
      const match =
        /^\/(?:u\/\d+\/)?(?:app|gem\/[^/]+)\/([A-Za-z0-9_-]{6,116})\/?$/.exec(
          location.pathname,
        );
      return match?.[1] ?? null;
    },
    title() {
      const title = document.title
        .replace(/\s*[-–—|]\s*Google Gemini\s*$/i, "")
        .trim();
      return title && !/^(Google )?Gemini$/i.test(title) ? title : "Gemini";
    },
    /** The mode the picker shows ("Fast", "Pro", …), as Gemini names it. */
    model() {
      const picker = $('[data-test-id="bard-mode-menu-button"]');
      const label = picker?.innerText?.trim().split("\n")[0];
      return label ? "Gemini " + label : null;
    },
    composer: () => $('rich-textarea .ql-editor[contenteditable="true"]'),
    blank() {
      const composer = page.composer();
      return (
        !composer ||
        composer.classList.contains("ql-blank") ||
        !composer.innerText.trim()
      );
    },
    generating: () => buttons().some((button) => icon(button) === "stop"),
    sendButton() {
      const all = buttons();
      return (
        all.find((button) => icon(button) === "arrow_upward") ??
        all.find((button) =>
          /^(send|send message|发送|傳送)$/i.test(
            button.getAttribute("aria-label") ?? "",
          ),
        )
      );
    },
    responses: () => $$("model-response"),
    queries: () => $$("user-query"),
    done: (response) =>
      Boolean(
        response?.querySelector("message-actions, .response-footer.complete"),
      ),
    text(response) {
      const markdown = response?.querySelector(".markdown");
      return (markdown ?? response)?.innerText?.trim() ?? "";
    },
    codes: (response) =>
      (response ? $$("code-block pre code, pre code", response) : []).map(
        (code) => code.textContent ?? "",
      ),
    /** Writes `text` into the prompt as typing would, after what is there. */
    async write(text) {
      const composer = page.composer();
      if (!composer) throw new Error("Gemini's prompt box was not found");
      composer.focus();
      const selection = getSelection();
      const range = document.createRange();
      range.selectNodeContents(composer);
      range.collapse(false);
      selection.removeAllRanges();
      selection.addRange(range);
      document.execCommand("insertText", false, text);
      for (let i = 0; i < 10 && page.blank(); i++) await sleep(100);
      if (page.blank())
        throw new Error("Gemini's prompt box did not take the words");
    },
    /** Empties the prompt, as selecting everything in it and deleting would. */
    clear() {
      const composer = page.composer();
      if (!composer) return;
      composer.focus();
      const selection = getSelection();
      const range = document.createRange();
      range.selectNodeContents(composer);
      selection.removeAllRanges();
      selection.addRange(range);
      document.execCommand("delete");
    },
    /** What the prompt box holds now, as text. */
    draft() {
      return page.composer()?.innerText ?? "";
    },
    /** Presses send once the button shows and is enabled, if `still()` says the words may go at that moment. */
    async submit(still = () => true) {
      const enabled = (button) =>
        button &&
        !button.disabled &&
        button.getAttribute("aria-disabled") !== "true";
      let send = page.sendButton();
      for (let i = 0; i < 25 && !enabled(send); i++) {
        await sleep(150);
        send = page.sendButton();
      }
      if (!enabled(send)) {
        throw new Error("Gemini's send button was not found");
      }
      // Asked again at the click: while the button was awaited the page may have moved on, or the bridge given up.
      if (!still()) throw new Error("The message may no longer go in");
      send.click();
    },
  };
  globalThis.AgentHudGeminiPage = page;
})();
