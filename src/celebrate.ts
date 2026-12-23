// Celebrations: a new daily record and round streaks. Each at most once a day.
import { readFileSync, writeFileSync } from "node:fs";
import type { Usage } from "./claude/usage.ts";
import { dayKey } from "./claude/usage.ts";

export type Party = "record" | "streak";

export const isMilestone = (days: number): boolean => [7, 14, 30, 50, 75].includes(days) || (days >= 100 && days % 50 === 0) || (days > 0 && days % 365 === 0);

export class Celebrations {
  #done: Partial<Record<Party, string>> = {};
  #now: { kind: Party; until: number } | null = null;
  readonly #file: string | null;

  constructor(file: string | null) {
    this.#file = file;
    try {
      if (file) this.#done = JSON.parse(readFileSync(file, "utf8"));
    } catch {
      /* nothing celebrated yet */
    }
  }

  /** Started by hand (cli demo). */
  demo(kind: Party, now: number, ms: number): void {
    this.#now = { kind, until: now + ms };
  }

  current(usage: Usage | null, now: number, ms: number): Party | null {
    if (this.#now && now < this.#now.until) return this.#now.kind;
    this.#now = null;
    if (!usage || usage.today <= 0) return null;
    const today = dayKey(now);
    const due: Party | null =
      usage.record > 0 && usage.today > usage.record && this.#done.record !== today ? "record" : isMilestone(usage.streak) && this.#done.streak !== today ? "streak" : null;
    if (!due) return null;
    this.#done[due] = today;
    this.#now = { kind: due, until: now + ms };
    if (this.#file) writeFileSync(this.#file, JSON.stringify(this.#done));
    return due;
  }
}
