// A snapshot of what Claude is doing → the Discord card. Pure functions.
import type { Snapshot } from "./claude/sessions.ts";
import type { Usage } from "./claude/usage.ts";
import type { Party } from "./celebrate.ts";
import { type Config, DEFAULTS } from "./config.ts";
import { rankOf } from "./rank.ts";
import { isQuiet, type Part, PARTS, partsOf, type StateId } from "./states.ts";
import { fill, tongue } from "./i18n.ts";
import type { DiscordActivity } from "./discord/activity.ts";
import type { Progress } from "./claude/transcript.ts";
import type { Costume } from "./render/clawd.ts";
import { type ArtId, artPath, multiArt, type Scene, teamArt, type Theme } from "./render/scenes.ts";

export interface Card {
  state: StateId;
  art: ArtId;
  details: string;
  lines: string[];
  hover: string;
  start: number | null;
  costume: Costume | null;
  /** Fixed background for this state; null follows the clock. */
  theme?: Theme | null;
  progress?: Progress | null;
}

const EMOJI: Record<Scene, string> = { idle: "💤", thinking: "💭", writing: "✍️", coding: "⌨️", terminal: "🖥️", testing: "🧪", building: "🏗️", installing: "📦", record: "🏆", streak: "🔥", reading: "🔍", web: "🌐", shipping: "🚀", tools: "🧰", waiting: "✋", done: "✨", error: "🌧️" };
const MUSING_EMOJI = ["🍵", "🍳", "🥖", "🪵", "🧭", "🧩"];

/** "claude-opus-5-6" → "Opus 5.6" */
export function modelName(id: string | null): string {
  if (!id) return "Claude";
  const p = id.replace(/\[.*\]$/, "").replace(/^claude-/, "").replace(/-\d{8}$/, "").split("-");
  const words = p.filter((x) => !/^\d+$/.test(x)).map((w) => w[0]!.toUpperCase() + w.slice(1));
  const ver = p.filter((x) => /^\d+$/.test(x)).join(".");
  return [...words, ver].filter(Boolean).join(" ");
}

/** "2× Opus 5.6 · Sonnet 5.6"; the short form has no versions: "2 Sonnet · 1 Haiku" (a card line is narrow). */
function tally(models: Array<string | null>, short = false): string {
  const c = new Map<string, number>();
  for (const m of models) {
    const n = short ? modelName(m).replace(/ [\d.]+$/, "") : modelName(m);
    c.set(n, (c.get(n) ?? 0) + 1);
  }
  return [...c].sort((a, b) => b[1] - a[1]).map(([m, k]) => (short ? `${k} ${m}` : k > 1 ? `${k}× ${m}` : m)).join(" · ");
}

/** 06-11 morning, 22-06 night; snow all day from 20 December to 3 January. */
export function themeAt(now: number): Theme {
  const d = new Date(now);
  const md = (d.getMonth() + 1) * 100 + d.getDate();
  if (md >= 1220 || md <= 103) return "snow";
  const h = d.getHours();
  return h >= 22 || h < 6 ? "night" : h < 11 ? "morning" : "day";
}

export function bar(p: Progress): string {
  const cells = Math.min(8, p.total);
  const full = p.done >= p.total ? cells : Math.min(cells - 1, Math.round((p.done / p.total) * cells));
  return "▰".repeat(full) + "▱".repeat(cells - full);
}

/** The progress line takes every second turn. */
export const isBar = (line: string): boolean => /^[▰▱]/.test(line);
const interleave = (key: string | null, lines: string[]): string[] => (!key ? lines : lines.length ? lines.flatMap((l) => [key, l]) : [key]);

/** Path under art/ of the card's animation. */
export const artOf = (cfg: Config, card: Card, now: number): string => artPath(card.art, themeOf(cfg, card, now), card.costume);
const themeOf = (cfg: Config, card: Card, now: number): Theme => card.theme ?? (cfg.themes ? themeAt(now) : "day");

export const costumeFor = (cfg: Config, model: string | null): Costume | null => (cfg.costumes ? ((model?.match(/opus|sonnet|haiku|fable/)?.[0] as Costume | undefined) ?? null) : null);

/** Which parts stand on the card in this state: the general settings, then what the user changed for it. */
export function partsFor(cfg: Config, id: StateId): Record<Part, boolean> {
  const own = cfg.states[id];
  const general = (p: Part): boolean => {
    if (p === "ownLine") return !!own?.ownLine || (!isQuiet(id) && !!cfg.ownLine.trim());
    if (isQuiet(id) && !(id === "waiting" && (p === "showModel" || p === "showProject"))) return false;
    return cfg[p];
  };
  const allowed = partsOf(id);
  return Object.fromEntries(PARTS.map((p) => [p, allowed.includes(p) && (own?.parts?.[p] ?? general(p))])) as Record<Part, boolean>;
}

/** Is the card shown in this state? */
export const isOn = (cfg: Config, id: StateId): boolean => !cfg.states[id]?.off && (id !== "idle" || cfg.showIdle) && (cfg.celebrate || (id !== "record" && id !== "streak"));

/** The values behind {model}, {tokens} … in the user's own texts. */
function valuesOf(cfg: Config, model: string | null, usage: Usage | null): Record<string, string | number> {
  const L = tongue(cfg.cardLang);
  const u = usage?.last24;
  return {
    model: modelName(model),
    tokens: L.compact(u?.tokens ?? 0).text,
    month: L.compact(usage?.month ?? 0).text,
    total: L.compact(usage?.total ?? 0).text,
    time: L.duration(u?.minutes ?? 0),
    added: L.number(u?.added ?? 0),
    removed: L.number(u?.removed ?? 0),
    streak: usage?.streak ?? 0,
    rank: L.t.ranks[rankOf(usage?.total ?? 0).level]!,
  };
}

/** The lines about the last 24 hours, the own line and the streak. */
function extras(cfg: Config, parts: Record<Part, boolean>, own: string, usage: Usage | null, values: Record<string, string | number>): string[] {
  const L = tongue(cfg.cardLang);
  const t = L.t;
  // the plain tone is text only
  const mark = (emoji: string) => (cfg.tone === "plain" ? "" : `${emoji} `);
  const out: string[] = [];
  const spent: string[] = [];
  const last = usage?.last24;
  if (last && parts.showTokens && last.tokens > 0) spent.push(`${L.compact(last.tokens).text} ${t.tokens}`);
  if (last && parts.showCost && last.cost >= 0.01) spent.push(`≈${L.usd(last.cost)}`);
  if (spent.length) out.push(`${mark("⚡")}${spent.join(" · ")} · ${t.last24}`);
  if (last && parts.showTime && last.minutes >= 5) out.push(`${mark("⏱️")}${L.duration(last.minutes)} · ${t.last24}`);
  if (last && parts.showLines && last.added + last.removed > 0) out.push(`${mark("✏️")}${t.panel.showLines} +${L.number(last.added)} −${L.number(last.removed)} · ${t.last24}`);
  if (parts.ownLine && own.trim()) out.push(fill(own.trim(), values).slice(0, 128));
  if (parts.showStreak && usage && usage.streak >= 3) out.push(`${mark("🔥")}${L.plural(t.streak, usage.streak)}`);
  return out;
}

/** One state before the user's settings for it are applied. */
interface Raw {
  state: StateId;
  /** Number of agents, tasks or days. */
  n?: number;
  title: string;
  /** First line, given the parts that are on. */
  first: (on: Record<Part, boolean>) => string;
  hover: (name: string, named: boolean) => string;
  model: string | null;
  start: number;
  progress?: Progress | null;
}

function finish(cfg: Config, raw: Raw, usage: Usage | null, lastModel: string | null): Card {
  const { state, model } = raw;
  const t = tongue(cfg.cardLang).t;
  const look = cfg.states[state] ?? {};
  const on = partsFor(cfg, state);
  const values = valuesOf(cfg, model ?? lastModel, usage);
  const lines = extras(cfg, on, look.ownLine ?? cfg.ownLine, usage, values);
  const first = raw.first(on);
  // without the model the first line may only repeat the card's title
  if (first && !(first === "Claude" && lines.length)) lines.unshift(first);
  const steps = on.showProgress && raw.progress ? `${bar(raw.progress)} ${fill(t.steps, { done: raw.progress.done, total: raw.progress.total })}` : null;
  const kind = look.art ?? state;
  const count = kind === state ? (raw.n ?? 1) : 3;
  return {
    state,
    art: kind === "team" ? teamArt(count) : kind === "multi" ? multiArt(count) : kind,
    details: (cfg.texts[state] ? fill(cfg.texts[state], { ...values, n: raw.n ?? 1 }) : raw.title).slice(0, 128),
    lines: interleave(steps, lines),
    hover: raw.hover(on.showModel ? modelName(model) : "Claude", on.showModel),
    start: raw.start,
    costume: look.costume === "none" ? null : (look.costume ?? costumeFor(cfg, model)),
    theme: look.theme ?? null,
    progress: on.showProgress ? raw.progress : null,
  };
}

/** The card for what is happening now; null when there is nothing to show or the user wants no card in this state. */
export function decide(cfg: Config, snap: Snapshot, usage: Usage | null, appStart: number | null, now: number, party: Party | null = null): Card | null {
  const raw = observe(cfg, snap, usage, appStart, now);
  if (!raw || !isOn(cfg, raw.state)) return null;
  if (party && raw.state !== "waiting" && isOn(cfg, party)) {
    const L = tongue(cfg.cardLang);
    const t = L.t;
    const mark = (emoji: string) => (cfg.tone === "plain" ? "" : `${emoji} `);
    const streak = usage?.streak ?? 0;
    const sub = party === "record" ? `${mark("⚡")}${L.compact(usage?.today ?? 0).text} ${t.tokens} · ${t.today}` : t.streakSub;
    return finish(cfg, { state: party, n: streak, title: party === "record" ? `${mark(EMOJI.record)}${t.scene.record}` : `${mark(EMOJI.streak)}${L.plural(t.streak, streak)}!`, first: (on) => (on.showModel ? `${sub} · ${modelName(raw.model)}` : sub), hover: () => `Claude · ${t.scene[party]}`, model: raw.model, start: raw.start }, usage, snap.lastModel);
  }
  return finish(cfg, raw, usage, snap.lastModel);
}

function observe(cfg: Config, snap: Snapshot, usage: Usage | null, appStart: number | null, now: number): Raw | null {
  const L = tongue(cfg.cardLang);
  const t = L.t;
  const start = appStart ?? snap.firstStart;
  if (start === null) return null;
  const mark = (emoji: string) => (cfg.tone === "plain" ? "" : `${emoji} `);
  const title = (s: Scene) => mark(EMOJI[s]) + ((cfg.tone === "chaotic" && t.chaos[s]) || t.scene[s]);
  const act = snap.sessions.filter((s) => s.active);
  if (act.length === 0) {
    const o = snap.outcome;
    const fresh = o && now - o.at < (o.kind === "done" ? cfg.doneHoldSec : cfg.errorHoldSec) * 1000;
    const state: Scene = fresh ? o.kind : "idle";
    const model = fresh ? o.model : snap.lastModel;
    const open = !fresh && snap.sessions.length > 1 ? L.plural(t.open, snap.sessions.length) : "";
    return { state, title: title(state), first: (on) => open || (on.showModel ? modelName(model) : "Claude"), hover: (name) => `${name} · ${t.scene[state]}`, model, start };
  }

  const since = cfg.elapsedFrom === "app" ? start : Math.min(...act.map((s) => s.since));
  const agents = act.flatMap((s) => s.agents);
  const waiting = act.find((s) => s.scene === "waiting");
  if (waiting) {
    const more = act.length > 1 ? ` · ${L.plural(t.sessions, act.length)}` : "";
    const project = act.length === 1 ? ` · ${waiting.project}` : "";
    return { state: "waiting", title: title("waiting"), first: (on) => (on.showModel ? modelName(waiting.model) : "Claude") + (on.showProject ? project : "") + more, hover: (name) => `${name} · ${t.scene.waiting}`, model: waiting.model, start: since, progress: waiting.progress };
  }
  if (act.length > 1) {
    const line = (named: boolean) => {
      const team = named ? tally(act.map((s) => s.model)) : L.plural(t.sessions, act.length);
      return agents.length ? `${team} + ${L.plural(t.agents, agents.length)}` : team;
    };
    return { state: "multi", n: act.length, title: mark("🎪") + L.plural(t.multi, act.length), first: (on) => line(on.showModel), hover: (_, named) => (cfg.tone !== "plain" ? fill(t.trenchcoat, { n: act.length }) : line(named)), model: act[0]!.model, start: since };
  }
  const s = act[0]!;
  const project = (on: Record<Part, boolean>) => (on.showProject ? ` · ${s.project}` : "");
  if (agents.length) {
    const team = L.plural(t.team, agents.length);
    return { state: "team", n: agents.length, title: mark("🪄") + team, first: (on) => `${on.showModel ? `${modelName(s.model)} → ${tally(agents, true)}` : `Claude → ${L.plural(t.agents, agents.length)}`}${project(on)}`, hover: (name) => `${name} · ${team}`, model: s.model, start: since, progress: s.progress };
  }
  // the thinking text changes every 45 seconds; every third one is the plain "Thinking"
  const beat = Math.floor(now / 45_000);
  const muse = (beat - Math.floor(beat / 3) - 1) % MUSING_EMOJI.length;
  const musing = cfg.tone === "playful" && s.scene === "thinking" && beat % 3;
  return { state: s.scene, title: musing ? `${MUSING_EMOJI[muse]} ${t.musing[muse]}` : title(s.scene), first: (on) => (on.showModel ? modelName(s.model) : "Claude") + project(on), hover: (name) => `${name} · ${t.scene[s.scene]}`, model: s.model, start: since, progress: s.progress };
}

/** Real numbers where there are any, so the preview shows every line that is on. */
function sampleUsage(u: Usage | null): Usage {
  const l = u?.last24;
  return {
    month: u?.month || 1.2e9, today: u?.today || 6.4e7, output: u?.output ?? 0, cachedPct: u?.cachedPct || 96, record: u?.record ?? 0, total: u?.total || 1.2e9,
    streak: (u?.streak ?? 0) >= 3 ? u!.streak : 7,
    last24: { tokens: l?.tokens || 6.4e7, cost: (l?.cost ?? 0) >= 0.01 ? l!.cost : 42, minutes: (l?.minutes ?? 0) >= 5 ? l!.minutes : 215, added: l?.added || (l?.removed ? 0 : 1240), removed: l?.removed || (l?.added ? 0 : 310) },
  };
}

/** The card of any state, made by the same code as the real one from an invented moment. */
export function sample(cfg: Config, id: StateId, usage: Usage | null, model: string | null, now: number): { card: Card; activity: DiscordActivity } {
  const u = sampleUsage(usage);
  const m = model ?? "claude-opus-5-6";
  const party = id === "record" || id === "streak" ? id : null;
  const still = id === "idle" || id === "done" || id === "error";
  const one = { id: "a", active: !still, scene: party || id === "team" || id === "multi" || still ? ("coding" as const) : id, model: m, since: now, agents: id === "team" ? Array<string>(3).fill("claude-sonnet-5-6") : [], project: "my-app", progress: { done: 3, total: 5 } };
  const snap: Snapshot = { sessions: id === "multi" ? [one, { ...one, id: "b" }, { ...one, id: "c", model: "claude-sonnet-5-6" }] : [one], firstStart: now, outcome: id === "done" || id === "error" ? { kind: id, at: now, model: m } : null, lastModel: m };
  const { off: _, ...look } = cfg.states[id] ?? {};
  const shown: Config = { ...cfg, showIdle: true, celebrate: true, states: { [id]: look } };
  const card = decide(shown, snap, u, now, now, party)!;
  return { card, activity: toActivity(shown, card, u, now) };
}

/** The status without emoji, for the tray tooltip and the panel. */
export const plain = (details: string): string => details.replace(/^\P{L}+(?=[\p{L}\d])/u, (m) => (/\d/.test(m) ? m.replace(/^[^\d]+/, "") : ""));

export function artUrl(cfg: Config, id: ArtId | "badge" | `rank-${number}`, theme: Theme = "day", costume: Costume | null = null): string {
  const path = id === "badge" || id.startsWith("rank") ? `${id}.png` : artPath(id as ArtId, theme, costume);
  return `${(cfg.artBaseUrl || DEFAULTS.artBaseUrl).replace(/\/+$/, "")}/${path}?v=${encodeURIComponent(cfg.artVersion)}`;
}

/**
 * The picture's tooltip continues with the tokens of the last 24 hours and what they would cost on the API.
 * Discord wraps at about 30 characters and may turn a line break into a space, so no-break spaces hold each line together.
 */
function hoverText(cfg: Config, { hover, state }: Card, usage: Usage | null): string {
  const asked = cfg.states[state]?.parts;
  const L = tongue(cfg.cardLang);
  const last = usage?.last24;
  const spent = [
    last && (asked?.showTokens ?? cfg.showTokens) && last.tokens > 0 ? `${L.compact(last.tokens).text} ${L.t.tokens}` : "",
    last && (asked?.showCost ?? cfg.showCost) && last.cost >= 0.01 ? `≈${L.usd(last.cost)} API` : "",
  ].filter(Boolean);
  const glue = (s: string): string => s.replaceAll(" ", "\u00a0");
  if (!spent.length) return hover;
  return [hover, spent.join(" · "), L.t.last24].map(glue).join("\n").slice(0, 128);
}

export function toActivity(cfg: Config, card: Card, usage: Usage | null, now: number): DiscordActivity {
  const L = tongue(cfg.cardLang);
  const t = L.t;
  const i = cfg.rotateSec > 0 ? Math.floor(now / (cfg.rotateSec * 1000)) % card.lines.length : 0;
  const level = usage && cfg.showRank ? rankOf(usage.total).level : null;
  const badge = level !== null ? `${t.ranks[level]} · ${L.compact(usage!.total).text} ${t.tokens}` : usage && cfg.showTokens ? `${L.compact(usage.month).text} ${t.tokens} · ${t.month} · ${fill(t.cached, { p: L.percent(usage.cachedPct) })}` : cfg.appName;
  const a: DiscordActivity = {
    name: cfg.appName,
    type: 0,
    status_display_type: ({ name: 0, state: 1, details: 2 } as const)[cfg.statusDisplay],
    details: card.details,
    state: card.lines[i],
    assets: { large_image: artUrl(cfg, card.art, themeOf(cfg, card, now), card.costume), large_text: hoverText(cfg, card, usage), small_image: artUrl(cfg, level === null ? "badge" : `rank-${level}`), small_text: badge },
  };
  if (card.start) a.timestamps = { start: card.start };
  if (cfg.buttons.length) a.buttons = cfg.buttons;
  return a;
}
