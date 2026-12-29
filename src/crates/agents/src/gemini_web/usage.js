// Extract only the two labelled percentages, optional reset times and update age.
// A page outside Usage is not a source. No clicks or requests.
(() => {
  if (
    location.origin !== "https://gemini.google.com" ||
    !/^\/(?:u\/\d+\/)?usage\/?$/.test(location.pathname) ||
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
  const visible = (el) =>
    !el.closest(
      "nav,aside,[role=log],[role=feed],form,textarea,[contenteditable=true],[hidden],[aria-hidden=true]",
    ) &&
    el.getClientRects().length > 0 &&
    getComputedStyle(el).visibility !== "hidden";
  const current = /^(?:当前用量|当前使用量|当前用量限额|Current usage)$/i;
  const weekly = /^(?:每周限额|每周用量限额|每周上限|Weekly limit)$/i;
  const labels = [
    ...document.querySelectorAll(
      "h1,h2,h3,h4,[role=heading],span,div,p,strong,li,label",
    ),
  ].filter(
    (el) =>
      el.childElementCount === 0 &&
      visible(el) &&
      (current.test(el.textContent.trim()) ||
        weekly.test(el.textContent.trim())),
  );
  const one = labels.filter((el) => current.test(el.textContent.trim()));
  const two = labels.filter((el) => weekly.test(el.textContent.trim()));
  if (!one.length && !two.length) return null;
  if (one.length !== 1 || two.length !== 1) return null;
  function read(label, other, week) {
    let el = label;
    for (let i = 0; i < 6; i++) {
      el = el.parentElement;
      if (
        !el ||
        el === document.body ||
        el.contains(other) ||
        el.querySelector("nav,aside,form,textarea,[contenteditable=true]")
      )
        break;
      const str = el.innerText.replace(/\s+/g, " ").normalize("NFKC");
      if (str.length > 450) break;
      const hits = [
        ...str.matchAll(
          /(?:已(?:使用|用)\s*(\d{1,3})\s*%|(\d{1,3})\s*%\s*(?:used|已使用|已用))/gi,
        ),
      ];
      // An unused period may have no scheduled reset. Require an explicit
      // usage percentage for each of the two labelled rows, never infer zero.
      if (hits.length !== 1) continue;
      const n = Number(hits[0][1] ?? hits[0][2]);
      if (n > 100 || /[.,+-]\s*\d+\s*%|\d{4,}\s*%/.test(str)) return null;
      const clocks = [
        ...str.matchAll(/(?:上午|下午)?\s*(\d{1,2}):(\d{2})\s*(AM|PM)?/gi),
      ];
      const clock = clocks.length === 1 ? clocks[0] : null;
      let time = null;
      // Do not treat an unfamiliar day period as a 24-hour time.
      if (
        clock &&
        /重置|resets?/i.test(str) &&
        !/凌晨|清晨|早上|中午|傍晚|晚上|夜间|夜里/.test(str)
      ) {
        let h = Number(clock[1]),
          m = Number(clock[2]);
        if (/AM|PM|上午|下午/i.test(clock[0])) {
          if (h < 1 || h > 12) return { n, time, row: el };
          h = (h % 12) + (/PM|下午/i.test(clock[0]) ? 12 : 0);
        }
        const today = new Date();
        if (h < 24 && m < 60) {
          const d = new Date(
            today.getFullYear(),
            today.getMonth(),
            today.getDate(),
            h,
            m,
          );
          if (!week) {
            if (d <= today) d.setDate(d.getDate() + 1);
            if (
              d.getHours() === h &&
              d.getMinutes() === m &&
              d - today <= 6 * 3600000
            )
              time = +d;
          } else {
            const md = str.match(/(\d{1,2})\s*月\s*(\d{1,2})\s*日/);
            const en = str.match(
              /\b(Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)[a-z]*\s+(\d{1,2})\b/i,
            );
            if (md || en) {
              const mo = md
                ? Number(md[1]) - 1
                : "janfebmaraprmayjunjulaugsepoctnovdec".indexOf(
                    en[1].toLowerCase(),
                  ) / 3;
              const day = Number((md || en)[2]);
              const yr = today.getFullYear() + (mo < today.getMonth() ? 1 : 0);
              const w = new Date(yr, mo, day, h, m);
              if (
                w.getHours() === h &&
                w.getMinutes() === m &&
                w.getMonth() === mo &&
                w.getDate() === day &&
                w > today &&
                w - today <= 8 * 86400000
              )
                time = +w;
            }
          }
        }
      }
      return { n, time, row: el };
    }
    return null;
  }
  const a = read(one[0], two[0], false),
    b = read(two[0], one[0], true);
  if (!a || !b) return null;
  let group = one[0].parentElement;
  while (group && group !== document.body && !group.contains(two[0]))
    group = group.parentElement;
  if (!group || group === document.body) return null;
  // Read each inline run within a block beside the quota rows as a whole so a
  // minutes child never hides hours in its parent or sibling spans, without
  // merging page headings or separate paragraphs into the timestamp line.
  const regions = [];
  const block =
    /^(?:H[1-6]|DIV|P|SECTION|ARTICLE|HEADER|FOOTER|MAIN|UL|OL|LI|DL|DT|DD|BLOCKQUOTE|TABLE|TR|BR)$/;
  const ignore = /^(?:BUTTON|SVG|SCRIPT|STYLE|NOSCRIPT|TEMPLATE)$/i;
  let line = "";
  const flush = () => {
    if (line) regions.push(line);
    line = "";
  };
  function collect(parent) {
    for (const node of parent.childNodes || []) {
      if (node.nodeType === 3) {
        line += node.data;
      } else if (node.nodeType === 1 && !ignore.test(node.tagName || "")) {
        if (node === a.row || node === b.row) {
          flush();
        } else if (node.contains(one[0]) || node.contains(two[0])) {
          flush();
          if (node !== one[0] && node !== two[0]) collect(node);
          flush();
        } else if (visible(node)) {
          const isBlock =
            block.test(node.tagName || "") ||
            node.getAttribute?.("role") === "heading";
          if (isBlock) flush();
          else line += " ";
          if (node.childNodes?.length) collect(node);
          else line += node.innerText ?? "";
          if (isBlock) flush();
          else line += " ";
        }
      }
    }
  }
  collect(group.parentElement || group);
  flush();
  const marker =
    /^(?:上次\s*更\s*新|最后\s*更\s*新|更\s*新\s*于|更\s*新\s*时间|(?:Last\s+)?Updated\b)|(?:秒\s*钟?|分\s*钟|小\s*时|天|周|个?\s*月|年)\s*[前后]|\bago\b|刚\s*刚\s*更\s*新|\bjust\s+now\b|^(?:\d|昨天|昨日|前天).*更\s*新$|^\d+\s*(?:秒\s*钟?|分\s*钟|小\s*时|天|周|个?\s*月|年|sec(?:ond)?s?|min(?:ute)?s?|hours?|hrs?|days?|weeks?|months?|years?)\s*(?:零|前|后|ago)?$/i;
  let age = null;
  for (const raw of regions) {
    const s = raw
      .normalize("NFKC")
      .replace(/\s+/g, " ")
      .trim()
      .replace(/^(?:Help|帮助)\s*|\s*(?:Help|帮助)$/gi, "");
    if (!s || !marker.test(s)) continue;
    // An unsupported or competing timestamp is not an absent timestamp.
    if (age !== null) return null;
    const m = s.match(
      /^(?:(?:(?:上次|最后)\s*更\s*新\s*:?\s*)?(\d{1,3})\s*分\s*钟\s*前(?:\s*更\s*新)?|(?:(?:Last\s+)?Updated\s*:?\s*)?(\d{1,3})\s+min(?:ute)?s?\s+ago)$/i,
    );
    if (m) age = Number(m[1] || m[2]);
    else if (
      /^(?:刚\s*刚\s*更\s*新|(?:(?:Last\s+)?Updated\s*:?\s*)?just\s+now)$/i.test(
        s,
      )
    )
      age = 0;
    else return null;
  }
  return { current: a.n, week: b.n, reset: a.time, weekReset: b.time, age };
})();
