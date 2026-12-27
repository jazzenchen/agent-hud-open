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
          if (h < 1 || h > 12) return { n, time };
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
      return { n, time };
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
  let age = null;
  const resolved = [],
    unknown = [];
  for (const el of (group.parentElement || group).querySelectorAll(
    "span,p,div,time",
  )) {
    if (!visible(el) || el.contains(one[0]) || el.contains(two[0])) continue;
    // The timestamp may be a nested <time> or a pair of spans. Never
    // overwrite a recognizable but unsupported age with the local clock.
    const s = el.innerText.trim().replace(/\s+/g, " ").normalize("NFKC");
    const m = s.match(
      /^(?:(?:上次更新[：:]?\s*)?(\d{1,3})\s*分钟前(?:更新)?|(?:Last )?Updated\s*[:：]?\s*(\d{1,3})\s+min(?:ute)?s?\s+ago)$/i,
    );
    if (m) {
      age = Math.max(age || 0, Number(m[1] || m[2]));
      resolved.push(el);
    } else if (/^(刚刚更新|(?:Last )?Updated just now)$/i.test(s)) {
      age ??= 0;
      resolved.push(el);
    } else if (/^(?:Last )?Updated\b|前更新$|^(?:上次更新|更新于)/i.test(s)) {
      unknown.push(el);
    }
  }
  // A wrapper may include a Help button, and a label may occupy only
  // one child of a timestamp. Reject only unmatched update indicators.
  if (
    unknown.some(
      (el) => !resolved.some((r) => r.contains(el) || el.contains(r)),
    )
  )
    return null;
  return { current: a.n, week: b.n, reset: a.time, weekReset: b.time, age };
})();
