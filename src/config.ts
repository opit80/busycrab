// Settings: ~/.busycrab/config.json (BUSYCRAB_HOME changes the folder). Missing keys use the default;
// the running service picks up changes by itself.
import { mkdirSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { type Lang, LANGS } from "./i18n.ts";
import type { Layout } from "./layout.ts";
import { type States, statesOf } from "./states.ts";

export interface Config {
  clientId: string;
  /** Title of the card. */
  appName: string;
  /** Panel language. "auto" = system language; choices are in src/i18n.ts. */
  lang: Lang | "auto";
  /** Language of the text friends see on Discord. */
  cardLang: Lang | "auto";
  /** Timer: "app" = since Claude was opened, "work" = since the current task began. */
  elapsedFrom: "app" | "work";
  showModel: boolean;
  /** Name of the project folder. Chat titles and content are never shown. */
  showProject: boolean;
  showTokens: boolean;
  showStreak: boolean;
  showIdle: boolean;
  /** Seconds between changes of the second line; 0 = never. */
  rotateSec: number;
  /** "▰▰▱▱ 2/4 steps" while there is a step list. The text of the steps is not read. */
  showProgress: boolean;
  /** Working time of the last 24 hours. */
  showTime: boolean;
  /** A costume for each model. */
  costumes: boolean;
  /** Celebrate daily records and streaks. */
  celebrate: boolean;
  celebrateSec: number;
  /** plain: text only. playful: emoji and "Brewing ideas". chaotic: "Deploying on a Friday". */
  tone: "plain" | "playful" | "chaotic";
  /** What the last 24 hours would cost on the Claude API. */
  showCost: boolean;
  /** Lines added and removed in the last 24 hours. */
  showLines: boolean;
  /** Rank badge by lifetime tokens in the corner of the picture. */
  showRank: boolean;
  /** Morning, night and winter scenes. */
  themes: boolean;
  /** Icon next to the clock (Windows). */
  tray: boolean;
  /** Hide the card: for good, or until a moment (epoch ms). */
  hidden: boolean;
  hiddenUntil: number;
  doneHoldSec: number;
  errorHoldSec: number;
  /**
   * Your own words instead of the built-in ones: a scene id ("coding"), "team" or "multi".
   * An empty string is ignored. {n} is the number of agents or tasks.
   */
  texts: Record<string, string>;
  /** Extra rotating line. Knows {model} {tokens} {month} {total} {time} {added} {removed} {streak} {rank}. */
  ownLine: string;
  /** Changes for single states of the card; see states.ts. */
  states: States;
  /** Changes to the desktop app's arrangement; see layout.ts. Empty: the default. */
  layout: Partial<Layout>;
  /** What the friends list shows. */
  statusDisplay: "name" | "details" | "state";
  buttons: Array<{ label: string; url: string }>;
  /** Public address of the pictures; Discord loads them from there. */
  artBaseUrl: string;
  artVersion: string;
}

export const DEFAULTS: Config = {
  clientId: "1585142597402234882",
  appName: "Claude",
  lang: "auto",
  cardLang: "en",
  elapsedFrom: "app",
  showModel: true,
  showProject: false,
  showTokens: true,
  showStreak: true,
  showIdle: true,
  rotateSec: 20,
  showProgress: true,
  showTime: true,
  costumes: true,
  celebrate: true,
  celebrateSec: 180,
  tone: "plain",
  showCost: true,
  showLines: true,
  showRank: false,
  themes: true,
  tray: true,
  hidden: false,
  hiddenUntil: 0,
  doneHoldSec: 90,
  errorHoldSec: 60,
  texts: {},
  ownLine: "",
  states: {},
  layout: {},
  statusDisplay: "name",
  buttons: [],
  artBaseUrl: "https://raw.githubusercontent.com/opit80/claude-rpc-art/main",
  artVersion: "5",
};

export const rpcHome = (): string => process.env.BUSYCRAB_HOME || join(homedir(), ".busycrab");
export const configPath = (): string => join(rpcHome(), "config.json");

const ENUMS: Partial<Record<keyof Config, readonly string[]>> = {
  lang: ["auto", ...LANGS],
  cardLang: ["auto", ...LANGS],
  elapsedFrom: ["app", "work"],
  tone: ["plain", "playful", "chaotic"],
  statusDisplay: ["name", "details", "state"],
};

/** Discord cuts longer lines. */
export const MAX_TEXT = 120;

/** Ignores unknown keys and values of the wrong type. */
export function mergeConfig(user: unknown): Config {
  const out: Record<string, unknown> = { ...DEFAULTS };
  if (typeof user === "object" && user !== null) {
    for (const [k, v] of Object.entries(user)) {
      const d = (DEFAULTS as unknown as Record<string, unknown>)[k];
      if (d === undefined || v === null || typeof v !== typeof d || Array.isArray(v) !== Array.isArray(d)) continue;
      if (typeof v === "number" && !(Number.isFinite(v) && v >= 0)) continue;
      const allowed = ENUMS[k as keyof Config];
      if (allowed && !allowed.includes(v as string)) continue;
      if (typeof v === "string" && v.length > MAX_TEXT) continue;
      out[k] = k === "texts" ? Object.fromEntries(Object.entries(v as object).filter(([, x]) => typeof x === "string" && x.trim() && x.length <= MAX_TEXT)) : v;
    }
  }
  out.states = statesOf(out.states, MAX_TEXT);
  return out as unknown as Config;
}

/** Changes only the given keys and leaves the user's other settings alone. */
export function saveConfig(patch: Partial<Config>): void {
  let user: Record<string, unknown> = {};
  try {
    user = JSON.parse(readFileSync(configPath(), "utf8"));
  } catch (e) {
    if ((e as NodeJS.ErrnoException).code !== "ENOENT") throw e; // never overwrite a broken file
  }
  mkdirSync(rpcHome(), { recursive: true });
  writeFileSync(`${configPath()}.tmp`, JSON.stringify({ ...user, ...patch }, null, 2) + "\n");
  renameSync(`${configPath()}.tmp`, configPath());
}

export function loadConfig(): Config {
  let raw: string;
  try {
    raw = readFileSync(configPath(), "utf8");
  } catch {
    return { ...DEFAULTS };
  }
  return mergeConfig(JSON.parse(raw));
}
