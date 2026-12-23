// What the user changed for a single state of the card, for example only while Claude writes code.
// The file keeps only the differences; everything else follows the general settings.
import type { Costume } from "./render/clawd.ts";
import { COSTUMES, type Scene, type Theme, THEMES } from "./render/scenes.ts";

export const STATES = ["thinking", "writing", "coding", "reading", "web", "terminal", "testing", "building", "installing", "shipping", "tools", "team", "multi", "waiting", "done", "error", "idle", "record", "streak"] as const;
export type StateId = Scene | "team" | "multi";

/** What can stand on the card. The names are those of the general settings. */
export const PARTS = ["showModel", "showProgress", "showTokens", "showCost", "showTime", "showLines", "showStreak", "showProject", "ownLine"] as const;
export type Part = (typeof PARTS)[number];

export interface StateLook {
  parts?: Partial<Record<Part, boolean>>;
  /** Own line for this state instead of the general one. */
  ownLine?: string;
  /** The animation of another state. */
  art?: StateId;
  costume?: Costume | "none";
  theme?: Theme;
  /** No card at all in this state. */
  off?: true;
}
export type States = Partial<Record<StateId, StateLook>>;

const ALONE = new Set<StateId>(["multi", "done", "error", "idle", "record", "streak"]);
/** Steps and the project belong to one running task. */
export const partsOf = (id: StateId): Part[] => PARTS.filter((p) => !(ALONE.has(id) && (p === "showProgress" || p === "showProject")));
/** These say one thing only, unless the user asks for more. */
export const isQuiet = (id: StateId): boolean => id === "waiting" || id === "record" || id === "streak";

const among = <T extends string>(list: readonly T[], x: unknown): x is T => list.includes(x as T);

/** Drops whatever is unknown or malformed. */
export function statesOf(raw: unknown, maxText: number): States {
  const out: States = {};
  for (const id of STATES) {
    const r = (raw as Record<string, unknown> | null)?.[id] as Record<string, unknown> | undefined;
    if (!r || typeof r !== "object") continue;
    const s: StateLook = {};
    const parts = Object.entries((r.parts as object) ?? {}).filter(([k, v]) => among(PARTS, k) && typeof v === "boolean");
    if (parts.length) s.parts = Object.fromEntries(parts);
    if (typeof r.ownLine === "string" && r.ownLine.trim() && r.ownLine.length <= maxText) s.ownLine = r.ownLine;
    if (among(STATES, r.art) && r.art !== id) s.art = r.art;
    if (r.costume === "none" || among(COSTUMES, r.costume)) s.costume = r.costume;
    if (among(THEMES, r.theme)) s.theme = r.theme;
    if (r.off === true) s.off = true;
    if (Object.keys(s).length) out[id] = s;
  }
  return out;
}

export const isState = (x: unknown): x is StateId => among(STATES, x);
