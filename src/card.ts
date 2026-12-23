// A snapshot of what Claude is doing → the Discord card. Pure functions.
import type { LiveSession, Snapshot } from "./claude/sessions.ts";
import type { Usage } from "./claude/usage.ts";
import type { Party } from "./celebrate.ts";
import { type Config, DEFAULTS } from "./config.ts";
import { rankOf } from "./rank.ts";
import { isQuiet, type Part, PARTS, partsOf, type StateId } from "./states.ts";
import { fill, type Tongue, tongue } from "./i18n.ts";
import type { DiscordActivity } from "./discord/activity.ts";
import type { Progress } from "./claude/transcript.ts";
import type { Costume } from "./render/clawd.ts";
import { type ArtId, artPath, crewArt, multiArt, type Scene, teamArt, type Theme } from "./render/scenes.ts";

export interface Card {
  state: StateId;
  art: ArtId;
  details: string;
  lines: string[];
  /** Who works, for the tooltip of the picture. */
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

export const isBar = (line: string): boolean => /^[▰▱]/.test(line);
/** The steps and the other sessions matter most right now, so one of them takes every second turn. */
function interleave(steps: string | null, others: string[], lines: string[]): string[] {
  const pins = steps ? [steps, ...others] : others;
  if (!pins.length) return lines;
  return Array.from({ length: Math.max(pins.length, lines.length) }, (_, i) => {
    const turn = [pins[i % pins.length]!, lines[i]].filter((x) => x !== undefined);
    return steps ? turn : turn.reverse();
  }).flat();
}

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

/** "4× Opus 5.6 · 4× Fable 5.2"; empty when no model is known. */
function counted(models: Array<string | null>): string {
  if (!models.some((m) => m)) return "";
  const c = new Map<string, number>();
  for (const m of models) c.set(modelName(m), (c.get(modelName(m)) ?? 0) + 1);
  return [...c].sort((a, b) => b[1] - a[1]).map(([m, k]) => `${k}× ${m}`).join(" · ");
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
  title: string | ((on: Record<Part, boolean>) => string);
  /** First line, given the parts that are on; empty when there is nothing to say. */
  first: (on: Record<Part, boolean>) => string;
  hover: (name: string, named: boolean) => string;
  model: string | null;
  start: number;
  progress?: Progress | null;
  /** Lines about the sessions that the card is not about. */
  others?: string[];
  /** All sessions and all their agents, when agents work while there are several sessions. */
  crew?: { tasks: number; helpers: number } | undefined;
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
  if (first && !(first === "Claude" && (lines.length || raw.others?.length))) lines.unshift(first);
  const steps = on.showProgress && raw.progress ? `${bar(raw.progress)} ${fill(t.steps, { done: raw.progress.done, total: raw.progress.total })}` : null;
  const hover = raw.hover(on.showModel ? modelName(model) : "Claude", on.showModel);
  const kind = look.art ?? state;
  const count = kind === state ? (raw.n ?? 1) : 3;
  return {
    state,
    art: kind === "team" ? (kind === state && raw.crew ? crewArt(raw.crew.tasks, raw.crew.helpers) : teamArt(count)) : kind === "multi" ? multiArt(count) : kind,
    details: (cfg.texts[state] ? fill(cfg.texts[state], { ...values, n: raw.n ?? 1 }) : typeof raw.title === "string" ? raw.title : raw.title(on)).slice(0, 128),
    lines: interleave(steps, raw.others ?? [], lines),
    hover,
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
  const sessions = (named: boolean) => (named && counted(act.map((s) => s.model))) || L.plural(t.sessions, act.length);
  const project = (on: Record<Part, boolean>, s: LiveSession) => (on.showProject ? ` · ${s.project}` : "");

  // agents at work come before a question in another session; the steps and the timer are those of the session with the most
  const lead = act.filter((s) => s.agents.length && s.scene !== "waiting").sort((a, b) => b.agents.length - a.agents.length || a.since - b.since)[0];
  if (lead) {
    const agents = act.flatMap((s) => s.agents);
    const n = agents.length;
    const rest = act.filter((s) => s !== lead);
    const busy = rest.filter((s) => s.scene !== "waiting");
    const count = L.plural(t.agents, n);
    const who = (named: boolean) => {
      if (named && new Set(act.map((s) => s.model)).size <= 2) return tally(act.map((s) => s.model));
      return act.length > 1 ? L.plural(t.sessions, act.length) : "Claude";
    };
    // what goes on in the other sessions
    const others = busy.length ? [[...new Set(busy.map((s) => t.scene[s.scene]))].slice(0, 2).join(" · ")] : [];
    if (rest.length > busy.length) others.push(L.plural(t.asking, rest.length - busy.length));
    const kinds = agents.some((m) => m) ? tally(agents, true) : "";
    return { state: "team", n, title: (on) => `${mark("🪄")}${who(on.showModel)} → ${count}`, first: (on) => ((on.showModel && kinds) || "Claude") + project(on, lead), hover: (_, named) => (named && counted(act.flatMap((s) => [s.model, ...s.agents.map((m) => m ?? s.model)]))) || `${L.plural(t.sessions, act.length)} · ${count}`, model: lead.model, start: cfg.elapsedFrom === "app" ? start : lead.since, progress: lead.progress, others, crew: rest.length ? { tasks: act.length, helpers: n } : undefined };
  }
  const waiting = act.find((s) => s.scene === "waiting");
  if (waiting) {
    const more = act.length > 1 ? ` · ${L.plural(t.sessions, act.length)}` : "";
    return { state: "waiting", title: title("waiting"), first: (on) => (on.showModel ? modelName(waiting.model) : "Claude") + (act.length === 1 ? project(on, waiting) : "") + more, hover: (name, named) => (act.length > 1 ? sessions(named) : name), model: waiting.model, start: since, progress: waiting.progress };
  }
  if (act.length > 1) {
    return { state: "multi", n: act.length, title: mark("🎪") + L.plural(t.multi, act.length), first: (on) => (on.showModel ? tally(act.map((s) => s.model)) : L.plural(t.sessions, act.length)), hover: (_, named) => (cfg.tone !== "plain" ? fill(t.trenchcoat, { n: act.length }) : sessions(named)), model: act[0]!.model, start: since };
  }
  const s = act[0]!;
  // the thinking text changes every 45 seconds; every third one is the plain "Thinking"
  const beat = Math.floor(now / 45_000);
  const muse = (beat - Math.floor(beat / 3) - 1) % MUSING_EMOJI.length;
  const musing = cfg.tone === "playful" && s.scene === "thinking" && beat % 3;
  return { state: s.scene, title: musing ? `${MUSING_EMOJI[muse]} ${t.musing[muse]}` : title(s.scene), first: (on) => (on.showModel ? modelName(s.model) : "Claude") + project(on, s), hover: (name) => name, model: s.model, start: since, progress: s.progress };
}

/** Real numbers where there are any, so the preview shows every line that is on. */
function sampleUsage(u: Usage | null): Usage {
  const l = u?.last24;
  return {
    month: u?.month || 1.2e9, today: u?.today || 6.4e7, output: u?.output ?? 0, record: u?.record ?? 0, total: u?.total || 1.2e9,
    streak: (u?.streak ?? 0) >= 3 ? u!.streak : 7,
    last24: { tokens: l?.tokens || 6.4e7, cost: (l?.cost ?? 0) >= 0.01 ? l!.cost : 42, minutes: (l?.minutes ?? 0) >= 5 ? l!.minutes : 215, added: l?.added || (l?.removed ? 0 : 1240), removed: l?.removed || (l?.added ? 0 : 310) },
  };
}

/** The live sessions as they would be in this state; what they do not know is invented. */
function momentOf(id: StateId, live: LiveSession[], model: string | null, now: number): Snapshot {
  const act = live.filter((s) => s.active).map((s) => ({ ...s, project: s.project || "my-app", progress: s.progress ?? { done: 3, total: 5 } }));
  const near = act.find((s) => s.scene === id) ?? act.find((s) => s.agents.length) ?? act[0];
  const m = near?.model ?? model ?? "claude-opus-5-6";
  const still = id === "idle" || id === "done" || id === "error";
  const scene: Scene = id === "team" || id === "multi" || id === "record" || id === "streak" || still ? "coding" : id;
  const one: LiveSession = { id: "a", since: now - 12 * 60_000, project: "my-app", progress: { done: 3, total: 5 }, ...near, active: !still, scene, model: m, agents: [] };
  const helped = act.some((s) => s.agents.length && s.scene !== "waiting");
  let sessions = [one];
  if (id === "team") sessions = helped ? act : [{ ...one, agents: Array<string>(3).fill(m) }];
  else if (id === "multi") sessions = act.length > 1 ? act.map((s) => ({ ...s, scene, agents: [] })) : [one, one, one];
  else if (id === "waiting" && !helped && near?.scene === "waiting") sessions = act;
  return { sessions, firstStart: now, outcome: id === "done" || id === "error" ? { kind: id, at: now, model: m } : null, lastModel: m };
}

/** The card of any state, made by the same code as the real one. */
export function sample(cfg: Config, id: StateId, usage: Usage | null, model: string | null, now: number, live: LiveSession[] = []): { card: Card; activity: DiscordActivity } {
  const u = sampleUsage(usage);
  const party = id === "record" || id === "streak" ? id : null;
  const snap = momentOf(id, live, model, now);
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

/** Discord takes no more. */
const MAX_TOOLTIP = 128;

/**
 * The picture's tooltip: who works, then the tokens of the last 24 hours and what they would cost on the API.
 * Discord wraps at about 30 characters and may turn a line break into a space, so no-break spaces hold each line together.
 */
function hoverText(cfg: Config, { hover, state }: Card, usage: Usage | null): string {
  const asked = cfg.states[state]?.parts;
  const L = tongue(cfg.cardLang);
  const last = usage?.last24;
  const spent = [
    last && (asked?.showTokens ?? cfg.showTokens) && last.tokens > 0 ? `${L.compact(last.tokens).text} ${L.t.tokens}` : "",
    last && (asked?.showCost ?? cfg.showCost) && last.cost >= 0.01 ? `≈${L.usd(last.cost)}` : "",
  ].filter(Boolean);
  // a long list of models may wrap, but only between two of them
  const who = hover.replaceAll(" ", "\u00a0").replaceAll("\u00a0·\u00a0", hover.length > 30 ? "\u00a0· " : "\u00a0·\u00a0");
  const rest = spent.length ? [spent.join(" · "), L.t.last24].map((line) => line.replaceAll(" ", "\u00a0")) : [];
  return [who, ...rest].join("\n").slice(0, MAX_TOOLTIP);
}

export function toActivity(cfg: Config, card: Card, usage: Usage | null, now: number): DiscordActivity {
  const L = tongue(cfg.cardLang);
  const t = L.t;
  const i = cfg.rotateSec > 0 ? Math.floor(now / (cfg.rotateSec * 1000)) % card.lines.length : 0;
  const level = usage && cfg.showRank ? rankOf(usage.total).level : null;
  const a: DiscordActivity = {
    name: cfg.appName,
    type: 0,
    status_display_type: ({ name: 0, state: 1, details: 2 } as const)[cfg.statusDisplay],
    details: card.details,
    state: card.lines[i],
    assets: { large_image: artUrl(cfg, card.art, themeOf(cfg, card, now), card.costume), large_text: hoverText(cfg, card, usage) },
  };
  if (level !== null) Object.assign(a.assets!, { small_image: artUrl(cfg, `rank-${level}`), small_text: `${t.ranks[level]} · ${L.compact(usage!.total).text} ${t.tokens}` });
  if (card.start) a.timestamps = { start: card.start };
  if (cfg.buttons.length) a.buttons = cfg.buttons;
  return a;
}
