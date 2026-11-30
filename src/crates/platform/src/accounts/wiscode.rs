//! Read quota values from the signed, already running WisCode Usage view.
use super::AccountContext;
use chrono::{SecondsFormat, Utc};
use serde_json::{json, Value};
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

mod open;
mod renderer;
pub(crate) use open::open_exact_session;
#[cfg(test)]
use renderer::RENDERER;
use renderer::{evaluate, inventory, main_process, target_sockets, Renderer};

const UNAVAILABLE: &str = "The running WisCode Usage view did not provide a readable quota.";

pub(super) fn read(context: &AccountContext) -> Result<Value, String> {
    read_when_running(&context.cancelled)
}

fn read_when_running(cancelled: &AtomicBool) -> Result<Value, String> {
    if cancelled.load(Ordering::Acquire) {
        return Err(UNAVAILABLE.into());
    }
    let Renderer { pid, ports, http } = Renderer::verified().ok_or(UNAVAILABLE)?;
    let deadline = Instant::now() + Duration::from_secs(2);
    for port in ports {
        if cancelled.load(Ordering::Acquire) {
            return Err(UNAVAILABLE.into());
        }
        let Some(targets) =
            inventory(&http, port, deadline).and_then(|pages| target_sockets(pages, port))
        else {
            continue;
        };
        for target in targets {
            let Some(groups) = evaluate(&target, port, deadline, QUOTA_DOM, false).filter(|view| {
                view.as_array()
                    .is_some_and(|rows| !rows.is_empty() && rows.len() <= 4)
            }) else {
                continue;
            };
            if main_process() != Some(pid) {
                return Err(UNAVAILABLE.into());
            }
            return Ok(json!({
                "observedAt": Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true),
                "groups": groups,
            }));
        }
    }
    Err(UNAVAILABLE.into())
}

// The program is a constant, never accepts text from other windows, and reads
// only known quota labels in the official app's own mounted Usage view.
const QUOTA_DOM: &str = r#"
(() => {
  if (location.protocol !== "file:" || location.search ||
      decodeURIComponent(location.pathname)
        !== "/Applications/WisCode.app/Contents/Resources/app.asar/out/renderer/index.html")
    return null;
  const visible = el => el?.checkVisibility({checkOpacity:true, checkVisibilityCSS:true});
  const exact = el => (el?.innerText || "").trim();
  const usageTitle = [...document.querySelectorAll("h1")].filter(el => visible(el) && exact(el) === "用量");
  const usageTab = [...document.querySelectorAll("nav button")].filter(el => visible(el) && exact(el) === "用量");
  if (usageTitle.length !== 1 || usageTab.length !== 1) return null;
  const numeric = /^((?:[0-9]+|[0-9]{1,3}(?:,[0-9]{3})+)(?:\.[0-9]{1,6})?)$/;
  const amount = text => {
    if (!numeric.test(text)) return null;
    const value = Number(text.replace(/,/g, ""));
    return Number.isFinite(value) && value >= 0 && value <= Number.MAX_SAFE_INTEGER
      ? value : null;
  };
  const reset = row => {
    const label = [...row.querySelectorAll('button[aria-label^="重置时间："]')];
    if (label.length !== 1) return null;
    const match = label[0].getAttribute('aria-label').match(
      /^重置时间：(\d{4})年(\d{1,2})月(\d{1,2})日\s*(\d{1,2}):(\d{2})$/
    );
    if (!match) return null;
    const [, y, m, d, h, min] = match;
    const full = `${y}-${m.padStart(2,0)}-${d.padStart(2,0)}T${h.padStart(2,0)}:${min}:00+08:00`;
    const instant = new Date(full);
    if (!Number.isFinite(instant.getTime())) return null;
    const local = new Date(instant.getTime() + 8 * 3600000).toISOString();
    return local.slice(0,19) === full.slice(0,19) ? instant.toISOString() : null;
  };
  const windowsFor = (card, windowLabel, id) => {
    const titles = [...card.querySelectorAll("span")].filter(el =>
      el.children.length === 0 && exact(el) === windowLabel && visible(el));
    if (titles.length !== 1) return null;
    let row = titles[0].parentElement;
    while (row && row !== card) {
      const entries = [...row.querySelectorAll("span")].filter(el =>
        visible(el) && /积分/.test(exact(el)) && /\//.test(exact(el)));
      for (const entry of entries) {
        const match = exact(entry).match(/^([0-9.,]+)\s*\/\s*([0-9.,]+)\s*积分(?:\s*[0-9.]+%)?$/);
        if (!match) continue;
        const [used,total] = match.slice(1).map(amount);
        if (used === null || total === null || total === 0) return null;
        return {id, unit:"credits", used,total, remaining:Math.max(0,total-used), resetsAt:reset(row)};
      }
      row = row.parentElement;
    }
    return null;
  };
  const groups = [];
  for (const [id,label] of [["360-intranet","360内网套餐"],["360-extranet","360外网套餐"]]) {
    const headings = [...document.querySelectorAll("h3")].filter(el => visible(el) && exact(el) === label);
    if (headings.length !== 1) continue;
    const card = headings[0].parentElement?.parentElement?.parentElement;
    if (!card?.querySelector(`button[aria-label="${label}额度说明"]`) || /模拟[：:]/.test(exact(card))) continue;
    const windows = [["每五小时","five-hour"],["每周","weekly"],["每月","monthly"]]
      .map(([label,id]) => windowsFor(card,label,id)).filter(Boolean);
    if (windows.length) groups.push({id,label,windows});
  }
  for (const [id,label] of [["wisgpt","WisGPT"],["thankmodel","ThankModel"]]) {
    const rows = [...document.querySelectorAll(`[role=group][aria-label="${label} 额度汇总"]`)]
      .filter(visible);
    if (rows.length !== 1) continue;
    const row = rows[0];
    const labels = [...row.querySelectorAll('button[aria-label$="查看完整数值"]')]
      .map(el => el.getAttribute("aria-label"));
    for (const [id,unit,sourceUnit,fields] of [
      ["daily","tokens","Token",["今日已用","每日上限","今日剩余"]],
      ["weekly","credits","积分",["本周已用","每周上限","本周剩余"]]]) {
      const numbers = fields.map(field => {
        const matches = labels.filter(text => text.startsWith(field+" ") && text.endsWith(" "+sourceUnit+"，查看完整数值"));
        return matches.length === 1 ? amount(matches[0].slice(field.length+1,-(" "+sourceUnit+"，查看完整数值").length)) : null;
      });
      const [used,total,remaining] = numbers;
      if (numbers.includes(null) || total === 0) continue;
      const existing = groups.find(group => group.label === label);
      const window = {id,unit,used,total,remaining,resetsAt:reset(row)};
      if (existing) existing.windows.push(window);
      else groups.push({id:label.toLowerCase(),label,windows:[window]});
    }
  }
  return groups;
})()
"#;

#[cfg(test)]
mod tests;
