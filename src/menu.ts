// Content and commands of the tray panel and the desktop app. tray/Panel.cs and app/ draw it.
import { writeFileSync, existsSync, unlinkSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { type ArtId, artPath, COSTUMES, hasCostume, type Scene, THEMES } from "./render/scenes.ts";
import { artOf, type Card, isBar, isOn, modelName, partsFor, plain, sample, themeAt, toActivity } from "./card.ts";
import type { LiveSession } from "./claude/sessions.ts";
import type { Usage } from "./claude/usage.ts";
import type { DiscordActivity } from "./discord/activity.ts";
import { type Config, DEFAULTS, MAX_TEXT } from "./config.ts";
import { type BlockId, isCustom, kindOf, layoutOf, type PageId, type Place } from "./layout.ts";
import { isState, type Part, partsOf, type StateId, type StateLook, STATES, statesOf } from "./states.ts";
import { fill, type Lang, LANGS, type Locale, LOCALES, systemLang, tongue } from "./i18n.ts";

const HOUR = 3_600_000;
const root = fileURLToPath(new URL("../", import.meta.url));

export interface Toggle {
  id: string;
  label: string;
  checked: boolean;
  /** What it puts on the card, or what it does. */
  note?: string;
  /** Which of the lines of its state holds that; -1 while it is off. */
  at?: number;
}

export interface Panel {
  /** Tooltip of the tray icon. */
  summary: string;
  /** Is the card on Discord right now? */
  visible: boolean;
  icon: boolean;
  /** The language shown, with "auto" resolved. */
  lang: Lang;
  languages: { label: string; title: string; card: Toggle[]; panel: Toggle[] };
  status: string;
  /** The note under the status. */
  note: string;
  state: "live" | "waiting" | "hidden" | "closed";
  title: string;
  details: string;
  line: string;
  start: number;
  /** The card with Discord's own words around it, as friends see it. Without a card the texts are empty. */
  discord: { heading: string; name: string; details: string; state: string; hover: string; badge: string; badgeHover: string };
  /** File under art/. */
  art: string;
  progress: { done: number; total: number; label: string } | null;
  show: Toggle;
  snooze: Toggle;
  /** Today, time and streak; a click opens the statistics page. */
  stats: Array<{ label: string; value: string }>;
  chips: { title: string; items: Toggle[] };
  look: { title: string; items: Toggle[] };
  tone: { title: string; items: Toggle[] };
  switches: Toggle[];
  editor: { title: string; reset: string; groups: Array<{ title: string; fields: Field[] }> };
  /** The arrangement of the desktop app. Blocks of one place stand in this order. */
  layout: {
    custom: boolean;
    pages: Array<{ id: PageId; label: string; shown: boolean; fixed: boolean }>;
    blocks: Array<{ id: BlockId; label: string; place: Place; half: boolean; fixed: boolean; small: boolean; halves: boolean }>;
    text: Locale["layout"];
  };
  preview: Preview;
  text: { settings: string; quit: string; stats: string; general: string } & Locale["app"];
}

/** Every state of the card as Discord would show it, with the settings of that state. */
export interface Preview {
  /** The state on the card right now. */
  current: StateId | null;
  /** Seconds each line stays; 0: only the first is shown. */
  rotateSec: number;
  /** The card without the settings of single states; its `parts` are the general switches. */
  general: PreviewState;
  states: PreviewState[];
  pictures: Array<{ id: StateId; label: string; art: string }>;
  costumes: Array<{ id: string; label: string }>;
  backgrounds: Array<{ id: string; label: string }>;
  text: Locale["states"] & { picture: string; costume: string; ownLine: string; parts: string };
}

export interface PreviewState {
  id: StateId | "general";
  label: string;
  /** Differs from the general settings. */
  custom: boolean;
  shown: Toggle;
  art: string;
  details: string;
  lines: string[];
  hover: string;
  badge: string;
  badgeHover: string;
  text: Field;
  ownLine: Field;
  parts: Toggle[];
  /** Chosen ids from the lists below. */
  picture: StateId;
  costume: string;
  background: string;
  /** Has the chosen picture costumes at all? */
  dressed: boolean;
}

/** One editable text. An empty value means the built-in text, shown as the placeholder. */
export interface Field {
  id: string;
  label: string;
  value: string;
  hint: string;
  /** Path under art/ of the animation this text goes with. */
  art?: string;
}

export const isHidden = (cfg: Config, now: number): boolean => cfg.hidden || now < cfg.hiddenUntil;

export function panelFor(cfg: Config, s: { now: number; connected: boolean; user: string | null; card: Card | null; usage: Usage | null; autostart: boolean; open?: boolean; activity?: DiscordActivity | null; /** What Discord has already: updates wait for its limits. */ sent?: DiscordActivity | null; /** The model in use, for the previews. */ model?: string | null; /** Likewise the sessions. */ sessions?: LiveSession[] }): Panel {
  const L = tongue(cfg.lang);
  const p = L.t.panel;
  const hidden = isHidden(cfg, s.now);
  const napping = !cfg.hidden && s.now < cfg.hiddenUntil;
  const closed = !s.card && !s.open;
  // the live card shows what Discord has, not what it gets next
  const shown = (s.card && s.sent) || s.activity;
  const details = s.card ? plain(shown?.details ?? s.card.details) : "";
  // Claude is open but idle, and the settings file says not to show that
  const quiet = !s.card && !closed;
  const status = napping ? p.snoozed : hidden || quiet ? p.hidden : closed ? p.closed : s.connected ? p.live : p.waiting;
  const visible = !hidden && s.connected && s.card !== null;
  const left = Math.max(1, Math.ceil((cfg.hiddenUntil - s.now) / 60_000));
  const note = napping
    ? fill(p.left, { m: L.duration(left), t: L.clock(cfg.hiddenUntil) })
    : hidden
      ? p.clickToShow
      : quiet
        ? L.t.states.off
        : closed
          ? p.onceOpen.replace("Discorda", "Claude'a").replace("Discord", "Claude")
          : s.connected
            ? s.user ? fill(p.account, { user: s.user }) : p.cardLive
            : p.onceOpen;
  const on = (id: string, label: string, checked: boolean, note?: string): Toggle => ({ id, label, checked, note });
  const looks = L.t.looks;
  const u = s.usage;
  const act = s.sessions?.filter((x) => x.active) ?? [];
  const many = { team: act.reduce((n, x) => n + x.agents.length, 0) || 3, multi: act.length > 1 ? act.length : 3 };
  const nameOf = (id: StateId): string => (id === "team" || id === "multi" ? L.plural(L.t[id], many[id]) : id === "streak" ? `${L.plural(L.t.streak, 50)}!` : L.t.scene[id]);
  const sceneArt = (id: StateId): string => {
    const art: ArtId = id === "team" ? "team-3" : id === "multi" ? "multi-3" : id;
    return artPath(art, cfg.themes ? themeAt(s.now) : "day", cfg.costumes && hasCostume(art) ? (s.card?.costume ?? "opus") : null);
  };
  // "Heute", "Aujourd'hui": a lower-case text of the card becomes a heading here
  const upper = (x: string): string => x.charAt(0).toLocaleUpperCase(L.lang) + x.slice(1);
  const layout = layoutOf(cfg.layout);
  const { app, stats: st, layout: words } = L.t;
  const pageName: Record<PageId, string> = { card: app.card, animations: app.animations, stats: st.title, settings: p.settings };
  const blockName: Record<BlockId, string> = { preview: L.t.states.preview, status: words.status, numbers: upper(L.t.last24), rank: words.rank, look: p.groupLook, title: p.cardTitle, own: p.ownLine, scenes: p.statusTexts, daily: st.byDay, calendar: words.calendar, models: st.models, highlights: words.highlights, hours: st.byHour, week: st.week, general: p.groupGeneral, language: p.language, doctor: app.doctor };
  const choices = (target: "card" | "lang", current: Lang | "auto"): Toggle[] => [
    on(`${target}:auto`, `${p.system} · ${LOCALES[systemLang()].name}`, current === "auto"),
    ...LANGS.map((l) => on(`${target}:${l}`, LOCALES[l].name, current === l)),
  ];
  return {
    summary: visible ? details : status,
    visible,
    icon: cfg.tray,
    lang: L.lang,
    languages: {
      label: L.t.name,
      title: p.language,
      card: choices("card", cfg.cardLang),
      panel: choices("lang", cfg.lang),
    },
    status,
    note,
    state: hidden || quiet ? "hidden" : closed ? "closed" : s.connected ? "live" : "waiting",
    title: cfg.appName,
    details,
    line: plain(s.card?.lines.find((l) => !isBar(l)) ?? ""),
    start: s.card ? (shown?.timestamps?.start ?? s.card.start ?? 0) : 0,
    discord: {
      heading: tongue(cfg.cardLang).t.playing,
      name: cfg.appName,
      details: shown?.details ?? "",
      state: shown?.state ?? "",
      hover: shown?.assets?.large_text ?? "",
      badge: shown?.assets?.small_image?.match(/rank-\d\.png/)?.[0] ?? "",
      badgeHover: shown?.assets?.small_text ?? "",
    },
    art: s.card ? (shown?.assets?.large_image?.match(/[^/]+\/[^/?]+\.gif(?=\?|$)/)?.[0] ?? artOf(cfg, s.card, s.now)) : "",
    progress: s.card?.progress ? { ...s.card.progress, label: `${s.card.progress.done}/${s.card.progress.total}` } : null,
    show: on("show", p.showCard, !hidden),
    snooze: on("snooze", napping ? p.showNow : p.hideHour, napping),
    stats: u
      ? [
          { label: L.hours(24), value: L.compact(u.last24.tokens).text },
          { label: p.statTime, value: `${Math.floor(u.last24.minutes / 60)}:${String(u.last24.minutes % 60).padStart(2, "0")}` },
          { label: p.statStreak, value: `${u.streak} ${L.plural(L.t.days, u.streak)}` },
        ]
      : [],
    chips: {
      title: p.groupCard,
      items: [
        on("showModel", p.showModel, cfg.showModel),
        on("showProgress", p.showProgress, cfg.showProgress),
        on("showTokens", p.showTokens, cfg.showTokens),
        on("showCost", p.showCost, cfg.showCost),
        on("showTime", p.showTime, cfg.showTime),
        on("showLines", p.showLines, cfg.showLines),
        on("showStreak", p.statStreak, cfg.showStreak),
        on("showProject", p.showProject, cfg.showProject),
      ],
    },
    look: { title: p.groupLook, items: [on("costumes", p.costumes, cfg.costumes, looks.costumes), on("themes", p.themes, cfg.themes, looks.themes), on("celebrate", p.celebrate, cfg.celebrate, looks.celebrate), on("showRank", L.t.layout.rank, cfg.showRank, looks.showRank)] },
    tone: { title: p.tone, items: (["plain", "playful", "chaotic"] as const).map((x) => on(`tone:${x}`, p[x], cfg.tone === x, sample({ ...cfg, tone: x, texts: {}, states: {} }, "coding", u, null, s.now).card.details)) },
    switches: [on("friends", p.friends, cfg.statusDisplay === "details"), on("autostart", p.autostart, s.autostart)],
    editor: {
      title: p.edit,
      reset: p.reset,
      groups: [
        {
          title: "",
          fields: [
            { id: "appName", label: p.cardTitle, value: cfg.appName === DEFAULTS.appName ? "" : cfg.appName, hint: DEFAULTS.appName },
            { id: "ownLine", label: p.ownLine, value: cfg.ownLine, hint: "{tokens} · {rank} · {streak}" },
          ],
        },
        {
          title: p.statusTexts,
          fields: STATES.map((id) => ({ id, label: nameOf(id), value: cfg.texts[id] ?? "", hint: builtIn(cfg, id), art: sceneArt(id) })),
        },
      ],
    },
    layout: { custom: isCustom(layout), pages: layout.pages.map((x) => ({ ...x, label: pageName[x.id], fixed: x.id === "settings" })), blocks: layout.blocks.map((b) => ({ ...b, label: blockName[b.id], fixed: !!kindOf(b.id).fixed, small: !!kindOf(b.id).small, halves: !!kindOf(b.id).halves })), text: L.t.layout },
    preview: { ...previewOnce(cfg, s, nameOf, sceneArt), current: s.card?.state ?? null },
    text: { settings: p.settings, quit: p.quit, stats: L.t.stats.title, general: p.groupGeneral, ...L.t.app },
  };
}

/** What each part puts on the card in this state, and where that stands among the lines of the card. */
function notesOf(cfg: Config, id: StateId, usage: Usage | null, model: string | null, now: number, lines: string[], live: LiveSession[]): Record<string, { note: string; at: number }> {
  const look = cfg.states[id];
  const linesWith = (...on: Part[]): string[] => {
    const parts = Object.fromEntries(partsOf(id).map((x) => [x, on.includes(x)]));
    return sample({ ...cfg, states: { [id]: { ...look, parts } } }, id, usage, model, now, live).card.lines;
  };
  const bare = linesWith();
  const words = (line: string): string[] => line.replace(/^\p{Extended_Pictographic}\ufe0f? /u, "").split(" · ");
  return Object.fromEntries(partsOf(id).map((x) => {
    // the project follows the name of the model
    const project = x === "showProject";
    const without = project ? linesWith("showModel") : bare;
    const note = (project ? linesWith("showModel", x) : linesWith(x)).find((line) => !without.includes(line)) ?? "";
    // it may share a line: "443M tokens · ≈$412"
    const own = words(note).find((word) => !without.some((line) => words(line).includes(word)));
    const at = !partsFor(cfg, id)[x] || !own ? -1 : lines.indexOf(note) >= 0 ? lines.indexOf(note) : lines.findIndex((line) => words(line).includes(own));
    return [x, { note, at }];
  }));
}

const CELEBRATIONS = ["record", "streak"] as const;

function previewFor(cfg: Config, s: { now: number; card: Card | null; usage: Usage | null; model?: string | null; activity?: DiscordActivity | null; sessions?: LiveSession[] }, nameOf: (id: StateId) => string, sceneArt: (id: StateId) => string): Preview {
  const L = tongue(cfg.lang);
  const { panel: p, states: words, app } = L.t;
  const partName = Object.fromEntries(STATES.flatMap(partsOf).map((x) => [x, x === "showStreak" ? p.statStreak : x === "ownLine" ? p.ownLine : p[x]])) as Record<Part, string>;
  const live = s.sessions ?? [];
  const stateOf = (cfg: Config, id: StateId, real: Card | null = null): PreviewState => {
    const look = cfg.states[id] ?? {};
    // the state of right now is the card itself
    const { card, activity } = real ? { card: real, activity: s.activity ?? toActivity(cfg, real, s.usage, s.now) } : sample(cfg, id, s.usage, s.model ?? null, s.now, live);
    const on = partsFor(cfg, id);
    // on Discord the steps come back after every other line; here each line is one page
    const lines = [...new Set(card.lines)];
    const notes = notesOf(cfg, id, s.usage, s.model ?? null, s.now, lines, live);
    const written = !!(look.ownLine ?? cfg.ownLine).trim();
    return {
      id,
      label: nameOf(id),
      custom: !!cfg.states[id] || !!cfg.texts[id],
      shown: { id: `state:${id}:shown`, label: words.shown, checked: isOn(cfg, id) },
      art: artOf(cfg, card, s.now),
      details: card.details,
      lines,
      hover: activity.assets?.large_text ?? "",
      badge: activity.assets?.small_image?.match(/rank-\d\.png/)?.[0] ?? "",
      badgeHover: activity.assets?.small_text ?? "",
      text: { id: `text:${id}`, label: words.text, value: cfg.texts[id] ?? "", hint: builtIn(cfg, id) },
      ownLine: { id: `state:${id}:ownLine`, label: p.ownLine, value: look.ownLine ?? "", hint: cfg.ownLine || "{tokens} · {rank} · {streak}" },
      // without a text there is no own line to switch on
      parts: partsOf(id).filter((x) => x !== "ownLine" || written).map((x) => ({ id: `state:${id}:${x}`, label: partName[x], checked: on[x], ...notes[x] })),
      picture: look.art ?? id,
      costume: look.costume ?? "general",
      background: look.theme ?? "general",
      dressed: hasCostume(card.art),
    };
  };
  const general = stateOf({ ...cfg, texts: {}, states: {} }, "coding");
  return {
    current: null,
    rotateSec: cfg.rotateSec,
    general: {
      ...general, id: "general", label: words.all,
      // it says the built-in text; the own line has its field outside the states
      text: { ...general.text, id: "" },
      ownLine: { ...general.ownLine, id: "ownLine", value: cfg.ownLine, hint: "{tokens} · {rank} · {streak}" },
      parts: general.parts.map((x) => ({ ...x, id: x.id.split(":")[2]! })).filter((x) => x.id !== "ownLine"),
    },
    states: STATES.map((id) => stateOf(cfg, id, s.card?.state === id ? s.card : null)),
    pictures: STATES.map((id) => ({ id, label: nameOf(id), art: sceneArt(id) })),
    costumes: [{ id: "general", label: p.groupGeneral }, ...COSTUMES.map((c) => ({ id: c, label: modelName(c) })), { id: "none", label: words.none }],
    backgrounds: [{ id: "general", label: p.groupGeneral }, ...THEMES.map((t) => ({ id: t, label: words[t] }))],
    text: { ...words, picture: app.animations, costume: p.costumes, ownLine: p.ownLine, parts: p.groupCard },
  };
}

let made = { key: "", preview: null as Preview | null };
/** The panel is written every second or two, but the previews change less often. */
function previewOnce(...args: Parameters<typeof previewFor>): Preview {
  const [cfg, s] = args;
  const key = JSON.stringify([cfg, s.usage, s.model, s.card, s.activity?.assets, s.sessions, themeAt(s.now), Math.floor(s.now / 45_000)]);
  if (made.key !== key) made = { key, preview: previewFor(...args) };
  return made.preview!;
}

/** "state:<id>:<what>" with a value for some; keeps only what differs from the general settings. */
function statePatch(cmd: string, cfg: Config): Partial<Config> | null {
  const [, id, what, value = ""] = cmd.match(/^state:(\w+):(\w+)(?:[:=](.*))?$/s) ?? [];
  if (!isState(id)) return null;
  const look: StateLook = { ...cfg.states[id] };
  const save = (extra: Partial<Config> = {}): Partial<Config> => ({ states: statesOf({ ...cfg.states, [id]: look }, MAX_TEXT), ...extra });
  if (what === "reset") {
    const { [id]: _, ...texts } = cfg.texts;
    const { [id]: __, ...states } = cfg.states;
    return { states, texts };
  }
  if (what === "shown") {
    if (isOn(cfg, id)) {
      look.off = true;
      return save();
    }
    delete look.off;
    if (id === "idle") return save({ showIdle: true });
    const other = CELEBRATIONS.find((x) => x !== id)!;
    if (cfg.celebrate || !CELEBRATIONS.includes(id as "record")) return save();
    // the general switch was off for both; only this one was asked for
    return { celebrate: true, states: statesOf({ ...cfg.states, [id]: look, [other]: { ...cfg.states[other], off: true } }, MAX_TEXT) };
  }
  if (what === "ownLine" && cmd.includes("=")) {
    const text = value.replace(/\s+/g, " ").trim().slice(0, MAX_TEXT);
    const { ownLine: _, ...parts } = look.parts ?? {};
    look.parts = parts;
    if (text) look.ownLine = text;
    else delete look.ownLine;
    return save();
  }
  if (what === "art" && isState(value)) {
    look.art = value;
    return save();
  }
  if (what === "costume" && (value === "general" || value === "none" || COSTUMES.includes(value as "opus"))) {
    if (value === "general") delete look.costume;
    else look.costume = value as StateLook["costume"];
    return save();
  }
  if (what === "background" && (value === "general" || THEMES.includes(value as "day"))) {
    if (value === "general") delete look.theme;
    else look.theme = value as StateLook["theme"];
    return save();
  }
  const part = partsOf(id).find((x) => x === what);
  if (!part) return null;
  const { [part]: _, ...rest } = look.parts ?? {};
  const want = !partsFor(cfg, id)[part];
  const general = partsFor({ ...cfg, states: { ...cfg.states, [id]: { ...look, parts: rest } } }, id)[part];
  look.parts = want === general ? rest : { ...rest, [part]: want };
  return save();
}

function builtIn(cfg: Config, id: StateId): string {
  const { t } = tongue(cfg.cardLang);
  const other = (x: string | { other: string }): string => (typeof x === "string" ? x : x.other);
  if (id === "team") return `{model} → ${other(t.agents)}`;
  return id === "multi" ? other(t.multi) : id === "streak" ? `${other(t.streak)}!` : (cfg.tone === "chaotic" && t.chaos[id]) || t.scene[id];
}

/** The settings a command changes; null for an unknown command. */
export function patchFor(cmd: string, cfg: Config, now: number): Partial<Config> | null {
  const [, target, lang] = cmd.match(/^(lang|card):(\w+)$/) ?? [];
  if (lang === "auto" || LANGS.includes(lang as Lang)) return { [target === "card" ? "cardLang" : "lang"]: lang };
  const tone = cmd.match(/^tone:(plain|playful|chaotic)$/)?.[1];
  if (tone) return { tone: tone as Config["tone"] };
  if (cmd.startsWith("state:")) return statePatch(cmd, cfg);
  if (cmd.startsWith("layout:")) {
    try {
      const layout = layoutOf(JSON.parse(cmd.slice(7)));
      return { layout: isCustom(layout) ? layout : {} };
    } catch {
      return null;
    }
  }
  // "text:<field>=<value>"; an empty value restores the built-in text
  const [, field, raw = ""] = cmd.match(/^text:(\w+)=(.*)$/s) ?? [];
  const value = raw.replace(/\s+/g, " ").trim().slice(0, MAX_TEXT);
  if (field === "appName") return { appName: value || DEFAULTS.appName };
  if (field === "ownLine") return { ownLine: value };
  if (isState(field)) {
    const texts = { ...cfg.texts };
    if (value) texts[field] = value;
    else delete texts[field];
    return { texts };
  }
  switch (cmd) {
    case "layout-reset":
      return { layout: {} };
    case "text-reset":
      return { texts: {}, ownLine: "", appName: DEFAULTS.appName };
    case "show":
      return isHidden(cfg, now) ? { hidden: false, hiddenUntil: 0 } : { hidden: true, hiddenUntil: 0 };
    case "snooze":
      return now < cfg.hiddenUntil ? { hidden: false, hiddenUntil: 0 } : { hidden: false, hiddenUntil: now + HOUR };
    case "showProgress":
    case "showTokens":
    case "showProject":
    case "showTime":
    case "costumes":
    case "celebrate":
    case "showLines":
    case "showCost":
    case "showModel":
    case "showStreak":
    case "showRank":
    case "themes":
      return { [cmd]: !cfg[cmd] };
    case "friends":
      return { statusDisplay: cfg.statusDisplay === "details" ? "name" : "details" };
    default:
      return null;
  }
}

export const startupFile = (): string => join(process.env.APPDATA ?? "", "Microsoft/Windows/Start Menu/Programs/Startup/busycrab.vbs");
export const autostartEnabled = (): boolean => existsSync(startupFile());
export function setAutostart(on: boolean): void {
  if (on) {
    // UTF-16 with a BOM: the script host misreads other encodings when the path has non-English letters
    const exe = join(root, "tray", "busycrab.exe");
    writeFileSync(startupFile(), `\ufeffCreateObject("WScript.Shell").Run """${exe}""", 0, False\r\n`, "utf16le");
  }
  else unlinkSync(startupFile());
}

