// Only executed on a hidden HUD-owned top-level Muse page. No network,
// account, transcript or navigation API. Never remove an inert/disabled flag.
(() => {
  if (
    location.origin !== "https://muse.ai" ||
    location.pathname !== "/" ||
    window !== window.top ||
    document.readyState !== "complete"
  )
    return null;
  if (
    document.querySelector(
      "input[type=password],input[autocomplete=one-time-code]",
    )
  )
    return { phase: "signed-out" };
  function readMuseUsage() {
    const state = (globalThis.agentHudMuseState ??= {
      trigger: false,
      menu: false,
    });
    const heading =
      /^(?:使用情况|用量|使用狀況|使用量|用量情况|Usage|利用状況|使用状況)$/i;
    const named = /^(?:设置|設定|Settings)(?:…|\.\.\.)?$/i;
    const menuName =
      /^(?:设置|設定|Settings)(?:…|\.\.\.)?\s*(?:(?:Ctrl|Control|⌘)\s*\+?\s*)?[,，]$/i;
    const label = (el) =>
      (el.getAttribute("aria-label") || el.innerText || "").trim();
    const skip =
      "[contenteditable=true],article,form,[role=log],[role=feed],[role=textbox]";
    function blocked(el) {
      if (el.closest("[inert]")) return "inert";
      if (el.closest("[hidden],[aria-hidden=true]")) return "hidden";
      if (el.matches?.(":disabled") || el.closest("[aria-disabled=true]"))
        return "disabled";
      if (
        el.checkVisibility
          ? !el.checkVisibility({ visibilityProperty: true })
          : !el.getClientRects().length
      )
        return "layout";
      return null;
    }
    const visible = (el) => !el.closest(skip) && !blocked(el);
    const dialogs = [
      ...document.querySelectorAll("[role=dialog],dialog,[aria-modal=true]"),
    ].filter(
      (el) => visible(el) && !el.matches?.("[role=menu],[role=listbox]"),
    );
    if (dialogs.length > 1) return { phase: "ambiguous" };
    const root = dialogs[0] || document;
    // Some menu buttons open on pointerdown. Never click an expanded trigger:
    // a second activation can close the very menu we are waiting for.
    function openMenu(button) {
      if (button.getAttribute("aria-expanded") === "true") return;
      if (
        button.getAttribute("aria-haspopup") === "menu" &&
        typeof PointerEvent === "function"
      ) {
        button.dispatchEvent(
          new PointerEvent("pointerdown", {
            pointerType: "mouse",
            button: 0,
            buttons: 1,
            isPrimary: true,
            bubbles: true,
            cancelable: true,
          }),
        );
        state.pointerAt = Date.now();
        return;
      }
      button.click();
    }
    const heads = [
      ...root.querySelectorAll(
        "h1,h2,h3,h4,h5,h6,[role=heading]" +
          (dialogs.length ? ",strong,span,p,div" : ""),
      ),
    ].filter(
      (el) =>
        visible(el) &&
        (el.children.length === 0 ||
          el.matches?.("h1,h2,h3,h4,h5,h6,[role=heading]")) &&
        (dialogs.length ||
          state.trigger ||
          el.closest("aside,[role=region]")) &&
        heading.test(el.innerText.trim()),
    );
    let scope = null;
    for (const h of heads) {
      let p = h.parentElement;
      while (
        p &&
        p !== document.body &&
        p !== document.documentElement &&
        root.contains(p)
      ) {
        if (
          p.querySelector("[role=progressbar]") &&
          !p.querySelector(
            "[role=log],article,[role=feed],[contenteditable=true]",
          ) &&
          /周限额|周额度|週限額|weekly limit/i.test(p.innerText)
        ) {
          scope = p;
          break;
        }
        p = p.parentElement;
      }
      if (scope) break;
    }
    if (!scope) {
      if (heads.length) return { phase: "heading" };
      if (dialogs.length) {
        if (state.menu && !state.general) {
          const general = [
            ...root.querySelectorAll("[role=tab],nav button"),
          ].filter(
            (el) =>
              visible(el) &&
              /^(?:General|通用|一般)$/i.test(label(el)) &&
              el.getAttribute("aria-selected") === "false",
          );
          if (general.length === 1) {
            state.general = true;
            general[0].click();
          }
        }
        return { phase: state.trigger ? "dialog" : "overlay" };
      }
      const all = [
        ...document.querySelectorAll("button,a,[role=button],[role=menuitem]"),
      ].filter((el) => !el.closest(skip + ",main,[role=main]"));
      // Muse can render the second Settings as a plain link, or as a nested
      // menu item with several icons. Never follow an external or new-tab link.
      const exact = all.filter((el) => {
        if (el.tagName === "A") {
          if (
            !state.trigger ||
            el.hasAttribute("download") ||
            (el.target && el.target !== "_self") ||
            (el.href && el.origin !== location.origin)
          )
            return false;
        }
        const name =
          el.getAttribute("aria-label") ||
          el.innerText ||
          el.getAttribute("title") ||
          el.getAttribute("data-tooltip");
        if (!name) return false;
        const title = name.replace(/\s+/g, " ").trim();
        if (named.test(title)) return true;
        const inMenu =
          el.getAttribute("role") === "menuitem" || el.closest("[role=menu]");
        return state.trigger && inMenu && menuName.test(title);
      });
      const ready = exact.filter(visible);
      if (!ready.length && !state.trigger) {
        if (
          all.some(
            (el) =>
              visible(el) &&
              /^(Sign in|Log in|登录|登入|使用 Meta 账号登录|继续使用 Meta 帐户)$/i.test(
                label(el),
              ),
          )
        )
          return { phase: "signed-out" };
        if (exact.length) return { phase: blocked(exact[0]) || "start" };
        if (document.readyState !== "complete") return { phase: "not-ready" };
        return {
          phase: all.length
            ? "start"
            : document.querySelector("noscript")
              ? "noscript"
              : "not-rendered",
        };
      }
      if (!state.trigger) {
        const open = ready.filter((el) => el.hasAttribute("aria-haspopup"));
        const trigger =
          open.length === 1 ? open[0] : ready.length === 1 ? ready[0] : null;
        if (!trigger) return { phase: "ambiguous" };
        state.trigger = trigger;
        state.clicked = Date.now();
        openMenu(trigger);
      } else if (!state.menu) {
        const items = ready.filter(
          (el) => el.getAttribute("role") === "menuitem",
        );
        const menu = items.length
          ? items
          : ready.filter(
              (el) =>
                el !== state.trigger &&
                (el.closest("[role=menu]") ||
                  !el.hasAttribute("aria-haspopup")),
            );
        if (menu.length > 1) return { phase: "ambiguous" };
        if (menu.length === 1) {
          state.menu = menu[0];
          if (
            menu[0].getAttribute("role") === "menuitem" &&
            typeof menu[0].click === "function"
          ) {
            state.itemClicked = Date.now();
            menu[0].click();
            return { phase: "menu" };
          }
          menu[0].focus({ preventScroll: true });
          for (const type of ["keydown", "keyup"])
            menu[0].dispatchEvent(
              new KeyboardEvent(type, {
                key: "Enter",
                code: "Enter",
                bubbles: true,
                cancelable: true,
              }),
            );
        } else {
          const waiting = exact.find(
            (el) => el !== state.trigger && blocked(el),
          );

          // Page hydration may replace a button or leave it unbound at load.
          // Retry once, only if the menu is explicitly closed.
          const trigger = ready.length === 1 ? ready[0] : null;
          if (
            trigger &&
            state.pointerAt !== undefined &&
            Date.now() - state.pointerAt >= 900 &&
            trigger === state.trigger &&
            trigger.getAttribute("aria-expanded") !== "true" &&
            ![...document.querySelectorAll("[role=menu]")].some(visible)
          ) {
            delete state.pointerAt;
            state.retried = true;
            trigger.click();
          } else if (
            trigger &&
            !state.retried &&
            Date.now() - state.clicked >= 2400 &&
            trigger.hasAttribute("aria-haspopup") &&
            trigger.getAttribute("aria-expanded") === "false" &&
            !document.querySelector("[role=menu]")
          ) {
            state.retried = true;
            state.trigger = trigger;
            openMenu(trigger);
          }
          if (waiting) return { phase: blocked(waiting) };
          if (!ready.length && !exact.length) return { phase: "not-rendered" };
        }
      }
      if (
        state.itemClicked !== undefined &&
        Date.now() - state.itemClicked >= 1500 &&
        ready.includes(state.menu) &&
        state.menu.closest("[role=menu]")
      ) {
        delete state.itemClicked;
        state.menu.focus({ preventScroll: true });
        for (const type of ["keydown", "keyup"])
          state.menu.dispatchEvent(
            new KeyboardEvent(type, {
              key: "Enter",
              code: "Enter",
              bubbles: true,
              cancelable: true,
            }),
          );
      }
      return { phase: state.menu ? "menu" : "trigger" };
    }
    const bars = [...scope.querySelectorAll("[role=progressbar]")].filter(
      visible,
    );
    function value(bar) {
      const raw = bar.getAttribute("aria-valuenow");
      if (raw === null || !/^\d{1,3}(?:\.\d+)?$/.test(raw)) return null;
      const min = Number(bar.getAttribute("aria-valuemin") || 0),
        max = Number(bar.getAttribute("aria-valuemax") || 100);
      return min === 0 && max === 100 && Number(raw) <= 100
        ? Number(raw)
        : null;
    }
    const weekly = bars.filter((el) =>
      /^(?:免费版|免费方案|免費版|Free plan|Free|Pro|Plus|Max|Premium|Pro plan|Plus plan)$/i.test(
        label(el),
      ),
    );
    // During hydration the extra bar can be the only one in the DOM.
    // Never assign it to the weekly window based on its position.
    const first = weekly.length === 1 ? weekly[0] : null;
    if (!first) return { phase: "progress" };
    const s = scope.innerText.normalize("NFKC").replace(/\s+/g, " ");
    const pct = [
      ...s.matchAll(
        /(?:已(?:使用|用)\s*(\d{1,3}(?:\.\d+)?)\s*%|(\d{1,3}(?:\.\d+)?)\s*%\s*(?:used|已使用|已用))/gi,
      ),
    ].map((m) => Number(m[1] || m[2]));
    const week = value(first);
    if (
      week == null ||
      (pct.length && Math.abs(week - pct[0]) > 0.51) ||
      !/重置|reset/i.test(s)
    )
      return { phase: "percent" };
    const result = { week };
    const reset = museReset(s);
    if (reset) result.weekReset = reset;
    else {
      // A compact date sometimes has a full label for assistive technology.
      // Trust only a weekly reset label in the same usage section.
      const times = new Set();
      for (const el of scope.querySelectorAll("[aria-label],[title]")) {
        if (!visible(el)) continue;
        for (const attr of ["aria-label", "title"]) {
          const label = el.getAttribute(attr);
          if (!label || label.length > 100 || !/重置/.test(label)) continue;
          const t = museReset(label);
          if (t) times.add(t);
        }
      }
      if (times.size === 1) result.weekReset = [...times][0];
    }
    if (bars.length === 2 && /额外|額外|additional|extra/i.test(s)) {
      const extra = value(bars.find((el) => el !== first));
      if (
        extra != null &&
        (pct.length < 2 || Math.abs(extra - pct[1]) <= 0.51)
      ) {
        result.extra = extra;
        const coarse = s.match(
          /剩余\s*(\d+(?:\.\d+)?)\s*(亿|万)\s*(?:个)?词元|(\d+(?:\.\d+)?)\s*([BMK])\s*tokens?\s*left/i,
        );
        if (coarse) {
          result.amount = coarse[1] || coarse[3];
          result.unit = (coarse[2] || coarse[4]).toUpperCase();
        }
      }
    }
    return result;
  }

  // Keep the reset in the local timezone of the visible settings page.
  // A partial, past or ambiguous date is not a countdown.
  function museReset(text, today) {
    const s = text
      .normalize("NFKC")
      .replace(/\s+/g, " ")
      .split(/额外|額外|additional|extra/i)[0];
    if (!/周限额|周额度|週限額/.test(s) || !/重置/.test(s)) return;
    const dates = [
      ...s.matchAll(
        /(?:(\d{4})\s*年\s*)?(\d{1,2})\s*月\s*(\d{1,2})\s*日(?:\s*[(（]?(?:周|星期|週)[一二三四五六日天][)）]?)?[\s,、]*(上午|下午|晚上|凌晨|中午)?\s*(\d{1,2}):(\d{2})(?![:\d])/g,
      ),
    ];
    if (dates.length !== 1) return;
    today ??= new Date();
    const [, yr, mo, dy, ap, hr, mm] = dates[0];
    const month = +mo - 1,
      day = +dy,
      m = +mm;
    let h = +hr;
    if (ap) {
      if (h < 1 || h > 12 || (ap === "中午" && h !== 12)) return;
      h = (h % 12) + (/下午|晚上|中午/.test(ap) ? 12 : 0);
    }
    const year = yr
      ? +yr
      : today.getFullYear() + (month < today.getMonth() ? 1 : 0);
    const d = new Date(year, month, day, h, m);
    if (
      month === d.getMonth() &&
      day === d.getDate() &&
      h === d.getHours() &&
      m === d.getMinutes() &&
      d > today &&
      d - today <= 8 * 86400000
    )
      return +d;
  }

  const r = readMuseUsage();
  if (r && ["signed-out", "ambiguous", "percent", "disabled"].includes(r.phase))
    return { phase: r.phase };
  if (!r || r.phase) return null;
  return {
    week: r.week,
    extra: r.extra,
    amount: r.amount,
    unit: r.unit,
    weekReset: r.weekReset,
  };
})();
