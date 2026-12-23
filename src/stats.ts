// Statistics page: one local HTML file with no scripts and no network access.
import { renameSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { modelName } from "./card.ts";
import { dayKey, type History } from "./claude/usage.ts";
import { type Config, rpcHome } from "./config.ts";
import { tongue } from "./i18n.ts";
import { rankOf } from "./rank.ts";
import { rankSvg } from "./render/ranks.ts";

const WEEKS = 26;
const esc = (s: string): string => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;");
const at = (key: string): Date => new Date(`${key}T12:00:00`);

/** Everything the statistics page and the desktop app show, already worded in the user's language. */
export interface StatsView {
  lang: string;
  title: string;
  rank: { level: number; name: string; text: string; progress: number };
  tiles: Array<{ label: string; value: string; note: string }>;
  /** The day chart. Days run from the first recorded day (at least 90 days back) to today, without gaps. */
  daily: {
    title: string;
    /** Most used first; a day's `split` follows this order. The last one may be "other". */
    models: string[];
    days: Array<{ date: string; short: string; tokens: number; text: string; time: string; lines: string; cost: string; split: Array<{ tokens: number; text: string }> }>;
    /** Ranges count back from the last day. `change` is empty when there is nothing to compare with. */
    ranges: Array<{ id: string; label: string; count: number; total: string; cost: string; average: string; averageTokens: number; change: string; rising: boolean; active: string; ticks: Array<{ tokens: number; text: string }>; split: Array<{ tokens: number; text: string }> }>;
    labels: { average: string; change: string; active: string; time: string; lines: string; cost: string; less: string; more: string };
  };
  /** Column by column from Monday; shade 0 (none) to 4. */
  days: { title: string; cells: Array<{ date: string; text: string; shade: number }>; months: Array<{ column: number; label: string }> };
  /** height is 0 to 1 of the busiest hour. */
  hours: { title: string; busiest: number; bars: Array<{ label: string; text: string; height: number }> };
  models: { title: string; rows: Array<{ name: string; text: string; share: number }> };
  week: { title: string; columns: string[]; rows: string[][] };
}

/** Three or four round axis values; the last one is at or above the highest bar. */
export function ticks(max: number): number[] {
  if (max <= 0) return [0, 1];
  const unit = 10 ** Math.floor(Math.log10(max / 3));
  const step = [1, 2, 2.5, 5, 10].map((m) => m * unit).find((x) => x * 4 >= max)!;
  return Array.from({ length: Math.ceil(max / step) + 1 }, (_, i) => i * step);
}

export function statsView(cfg: Config, h: History, now: number): StatsView {
  const L = tongue(cfg.lang);
  const { t } = L;
  const s = t.stats;
  const today = new Date(new Date(now).setHours(12, 0, 0, 0));
  const back = (n: number): string => dayKey(new Date(today.getFullYear(), today.getMonth(), today.getDate() - n, 12).getTime());
  const day = (k: string): number => h.days[k] ?? 0;
  const total = Object.values(h.days).reduce((a, b) => a + b, 0);
  const best = Object.entries(h.days).reduce((a, b) => (b[1] > a[1] ? b : a), [dayKey(now), 0] as [string, number]);
  const rank = rankOf(total);

  const hours = new Array<number>(24).fill(0);
  for (const row of Object.values(h.hours)) row.forEach((v, i) => (hours[i]! += v));
  const busiest = hours.indexOf(Math.max(...hours));
  const hour = (i: number): string => L.clock(new Date(2026, 0, 1, i).getTime());

  const models = new Map<string, number>();
  for (const row of Object.values(h.models)) for (const [m, v] of Object.entries(row)) if (m.startsWith("claude")) models.set(modelName(m), (models.get(modelName(m)) ?? 0) + v);
  const top = [...models].sort((a, b) => b[1] - a[1]).slice(0, 5);

  // heatmap: columns are weeks starting on Monday, shade by quartile of the active days
  const lead = (today.getDay() + 6) % 7;
  const cells = Array.from({ length: (WEEKS - 1) * 7 + lead + 1 }, (_, i) => back((WEEKS - 1) * 7 + lead - i));
  const active = cells.map(day).filter(Boolean).sort((a, b) => a - b);
  const shade = (v: number): number => (v ? 1 + [0.25, 0.5, 0.75].filter((q) => v > active[Math.floor(q * (active.length - 1))]!).length : 0);
  // the four busiest models by name, everything else together
  const names = [...models].sort((a, b) => b[1] - a[1]).map(([n]) => n);
  const shown = names.length > 5 ? [...names.slice(0, 4), s.other] : names;
  const first = Object.keys(h.days).sort()[0] ?? dayKey(now);
  const recorded = Math.round((today.getTime() - at(first).getTime()) / 86_400_000) + 1;
  const span = Math.max(90, recorded);
  const keys = Array.from({ length: span }, (_, i) => back(span - 1 - i));
  const lines = (k: string): string => {
    const [add, del] = h.lines[k] ?? [0, 0];
    return add || del ? `+${L.number(add)} −${L.number(del)}` : "–";
  };
  const time = (k: string): string => (h.worked[k] ? L.duration(h.worked[k]!) : "–");
  const days = keys.map((k) => {
    const split = shown.map(() => 0);
    for (const [m, v] of Object.entries(h.models[k] ?? {})) {
      const i = shown.indexOf(modelName(m));
      split[i < 0 ? shown.length - 1 : i]! += v;
    }
    return {
      date: L.date(at(k), { weekday: "long", day: "numeric", month: "long" }),
      short: L.date(at(k), { day: "numeric", month: "short" }),
      tokens: day(k),
      text: L.compact(day(k)).text,
      time: time(k),
      lines: lines(k),
      cost: h.costs[k] ? L.usd(h.costs[k]!) : "–",
      split: split.map((v) => ({ tokens: v, text: L.compact(v).text })),
    };
  });
  const sumOf = (list: string[]): number => list.reduce((n, k) => n + day(k), 0);
  const range = (id: string, label: string, count: number) => {
    const list = keys.slice(-count);
    const sum = sumOf(list);
    const busy = list.filter((k) => day(k) > 0).length;
    // a previous period that starts before the first record would make every change look like growth
    const before = id === "all" || recorded < count * 2 ? 0 : sumOf(Array.from({ length: count }, (_, i) => back(count + i)));
    const mean = busy ? sum / busy : 0;
    return {
      id,
      label,
      count,
      total: L.compact(sum).text,
      cost: L.usd(list.reduce((n, k) => n + (h.costs[k] ?? 0), 0)),
      average: L.compact(Math.round(mean)).text,
      averageTokens: Math.round(mean),
      change: before ? L.signedPercent(sum / before - 1) : "",
      rising: sum >= before,
      active: `${busy}/${count}`,
      split: shown.map((_, i) => days.slice(-count).reduce((n, d) => n + d.split[i]!.tokens, 0)).map((v) => ({ tokens: v, text: L.compact(v).text })),
      ticks: ticks(Math.max(...list.map(day))).map((v) => ({ tokens: v, text: L.compact(v).text })),
    };
  };
  const peak = Math.max(1, ...hours);
  const short = (n: number): string => L.compact(n).text;
  return {
    lang: L.lang,
    title: s.title,
    rank: { level: rank.level, name: t.ranks[rank.level]!, text: `${short(total)}${rank.next ? ` / ${short(rank.next)}` : ""} ${t.tokens}`, progress: rank.progress },
    tiles: [
      { label: s.bestDay, value: short(best[1]), note: L.date(at(best[0]), { day: "numeric", month: "long" }) },
      { label: s.busiest, value: hour(busiest), note: "" },
      { label: s.week, value: short(Array.from({ length: 7 }, (_, i) => day(back(i))).reduce((a, b) => a + b, 0)), note: "" },
    ],
    daily: {
      title: s.byDay,
      models: shown,
      days,
      ranges: [...[7, 30, 90].map((n) => range(String(n), L.days(n), n)), range("all", s.allTime, span)],
      labels: { average: s.average, change: s.change, active: s.activeDays, time: t.panel.showTime, lines: t.panel.showLines, cost: t.panel.showCost, less: s.less, more: s.more },
    },
    days: {
      title: s.byDay,
      cells: cells.map((k) => ({ date: L.date(at(k), { dateStyle: "medium" }), text: short(day(k)), shade: shade(day(k)) })),
      months: cells.flatMap((k, i) => (i % 7 === 0 && Number(k.slice(8)) <= 7 ? [{ column: i / 7, label: L.date(at(k), { month: "short" }) }] : [])),
    },
    hours: { title: s.byHour, busiest, bars: hours.map((v, i) => ({ label: hour(i), text: short(v), height: v / peak })) },
    models: { title: s.models, rows: top.map(([name, v]) => ({ name, text: short(v), share: v / top[0]![1] })) },
    week: {
      title: s.week,
      columns: ["", t.panel.showTokens, t.panel.showTime, t.panel.showLines],
      rows: Array.from({ length: 7 }, (_, i) => back(i)).map((k) => {
        return [L.date(at(k), { weekday: "short", day: "numeric" }), day(k) ? short(day(k)) : "–", time(k), lines(k)];
      }),
    },
  };
}

export function statsHtml(cfg: Config, h: History, now: number): string {
  const v = statsView(cfg, h, now);
  const map = v.days.cells.map((c, i) => `<rect class="c${c.shade}" x="${Math.floor(i / 7) * 16}" y="${(i % 7) * 16}" width="13" height="13" rx="3"><title>${esc(c.date)}: ${esc(c.text)}</title></rect>`).join("");
  const months = v.days.months.map((m) => `<text x="${m.column * 16}" y="126">${esc(m.label)}</text>`).join("");
  const bars = v.hours.bars
    .map((b, i) => `<rect class="${i === v.hours.busiest ? "c4" : "c2"}" x="${i * 17.4}" y="${100 - b.height * 96}" width="13" height="${Math.max(1, b.height * 96)}" rx="3"><title>${esc(b.label)}: ${esc(b.text)}</title></rect>${i % 6 === 0 ? `<text x="${i * 17.4}" y="118">${esc(b.label)}</text>` : ""}`)
    .join("");
  return `<!doctype html><html lang="${v.lang}"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>${esc(v.title)}</title><style>
:root{color-scheme:light dark;--bg:#faf9f5;--ink:#1f1e1d;--mute:#6b675e;--line:#e3dfd3;--c0:#ece8dc;--c1:#f3cdbd;--c2:#e6a086;--c3:#d97757;--c4:#a8472a}
@media(prefers-color-scheme:dark){:root{--bg:#1f1e1d;--ink:#faf9f5;--mute:#a8a59b;--line:#363530;--c0:#2d2c29;--c1:#5b3426;--c2:#95513a;--c3:#d97757;--c4:#ffb296}}
*{box-sizing:border-box}body{margin:0;background:var(--bg);color:var(--ink);font:15px/1.5 "Segoe UI Variable Text","Segoe UI",system-ui,sans-serif}
main{max-width:760px;margin:auto;padding:48px 24px 64px}
header{display:flex;gap:18px;align-items:center;margin-bottom:40px}header svg{width:64px;height:64px;flex:none}h1{font-size:26px;line-height:1.2;margin:0;font-weight:650}
header div{flex:1;min-width:0}header p{margin:2px 0 8px;color:var(--mute)}.go{height:4px;border-radius:2px;background:var(--c0);overflow:hidden}.go i{display:block;height:100%;background:var(--c3)}
dl{display:grid;grid-template-columns:repeat(auto-fit,minmax(150px,1fr));gap:24px;margin:0 0 44px}dt,small{color:var(--mute);font-size:13px}dd{margin:0;font-size:26px;font-weight:650;line-height:1.3;white-space:nowrap}
h2{font-size:15px;font-weight:650;margin:0 0 12px}section{margin-bottom:44px}.scroll{overflow-x:auto}svg.w{display:block;min-width:420px;width:100%;height:auto}svg text{fill:var(--mute);font-size:10px}
.c0{fill:var(--c0)}.c1{fill:var(--c1)}.c2{fill:var(--c2)}.c3{fill:var(--c3)}.c4{fill:var(--c4)}
table{border-collapse:collapse;width:100%;font-variant-numeric:tabular-nums}th,td{padding:7px 0 7px 12px;border-top:1px solid var(--line);text-align:right;font-weight:400}th:first-child{text-align:left;padding-left:0}thead th{border:0;color:var(--mute);font-size:13px}
.m{display:grid;grid-template-columns:minmax(90px,auto) 1fr auto;gap:8px 14px;align-items:center}.m i{display:block;height:8px;border-radius:4px;background:var(--c3);min-width:2px}
</style><main>
<header>${rankSvg(v.rank.level)}<div><h1>${esc(v.rank.name)}</h1><p>${esc(v.rank.text)}</p><div class="go"><i style="width:${(v.rank.progress * 100).toFixed(1)}%"></i></div></div></header>
<dl>${v.tiles.map((t) => `<div><dt>${esc(t.label)}</dt><dd>${esc(t.value)}</dd>${t.note ? `<small>${esc(t.note)}</small>` : ""}</div>`).join("")}</dl>
<section><h2>${esc(v.days.title)}</h2><div class="scroll"><svg class="w" viewBox="0 0 416 130" role="img" aria-label="${esc(v.days.title)}">${map}${months}</svg></div></section>
<section><h2>${esc(v.hours.title)}</h2><div class="scroll"><svg class="w" viewBox="0 0 416 122" role="img" aria-label="${esc(v.hours.title)}">${bars}</svg></div></section>
<section><h2>${esc(v.models.title)}</h2><div class="m">${v.models.rows.map((m) => `<span>${esc(m.name)}</span><i style="width:${(m.share * 100).toFixed(1)}%"></i><span>${esc(m.text)}</span>`).join("")}</div></section>
<section><h2>${esc(v.week.title)}</h2><table><thead><tr>${v.week.columns.map((c) => `<th>${esc(c)}</th>`).join("")}</tr></thead><tbody>${v.week.rows.map(([d, ...rest]) => `<tr><th>${esc(d!)}</th>${rest.map((c) => `<td>${esc(c)}</td>`).join("")}</tr>`).join("")}</tbody></table></section>
</main></html>`;
}

export function writeStats(cfg: Config, h: History, now = Date.now()): string {
  const file = join(rpcHome(), "stats.html");
  writeFileSync(file, statsHtml(cfg, h, now));
  return file;
}

/** ~/.busycrab/stats.json, read by the desktop app. */
export function writeStatsJson(cfg: Config, h: History, now = Date.now()): void {
  const file = join(rpcHome(), "stats.json");
  writeFileSync(`${file}.tmp`, JSON.stringify(statsView(cfg, h, now)));
  renameSync(`${file}.tmp`, file);
}
