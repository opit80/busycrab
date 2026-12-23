// Token usage: an incremental scan of every transcript under ~/.claude/projects.
// The same message appears on several lines and in copied sessions, so each message id counts once.
import { mkdirSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { open, readdir, stat } from "node:fs/promises";
import { dirname, join } from "node:path";
import { costOf } from "./price.ts";

export interface Totals {
  input: number;
  cacheRead: number;
  cacheWrite: number;
  output: number;
}
export interface Usage {
  month: number;
  today: number;
  output: number;
  cachedPct: number;
  streak: number;
  /** The highest day before today. */
  record: number;
  /** Total of the whole history. */
  total: number;
  last24: Recent;
}
/** The 24 hours up to now; does not start over at midnight. */
export interface Recent {
  tokens: number;
  /** What it would cost on the API, in dollars. */
  cost: number;
  /** Minutes Claude was working. */
  minutes: number;
  /** Lines added and removed by the editing tools. */
  added: number;
  removed: number;
}
/** Raw data of the statistics page. */
export interface History {
  days: Record<string, number>;
  hours: Record<string, number[]>;
  models: Record<string, Record<string, number>>;
  lines: Record<string, [number, number]>;
  worked: Record<string, number>;
  /** day → what it would cost on the API, in dollars */
  costs: Record<string, number>;
}

const WINDOW_DAYS = 30;
/** A gap of this many minutes still belongs to the same stretch of work. */
const GAP_MIN = 5;
const DAY_MIN = 24 * 60;
const CHUNK = 8 * 1024 * 1024;
const zero = (): Totals => ({ input: 0, cacheRead: 0, cacheWrite: 0, output: 0 });
const sum = (t: Totals): number => t.input + t.cacheRead + t.cacheWrite + t.output;

export function dayKey(ms: number): string {
  const d = new Date(ms);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}
const daysAgo = (now: number, n: number): string => {
  const d = new Date(now);
  return dayKey(new Date(d.getFullYear(), d.getMonth(), d.getDate() - n, 12).getTime());
};

interface State {
  version: 5;
  /** The first scan reads the whole history (for the streak and the record), later ones only the window. */
  full: boolean;
  files: Record<string, number>;
  days: Record<string, Totals>;
  /** day → message id → output tokens already counted */
  seen: Record<string, Record<string, number>>;
  /** day → minutes with a response (kept for today and yesterday only) */
  minutes: Record<string, number[]>;
  /** day → minutes worked (finished days) */
  worked: Record<string, number>;
  /** day → tokens of its 24 hours */
  hours: Record<string, number[]>;
  /** day → model → tokens */
  models: Record<string, Record<string, number>>;
  /** day → lines added, removed */
  lines: Record<string, [number, number]>;
  /** day → dollars */
  costs: Record<string, number>;
  /** minute → tokens, dollars, lines added, removed (last 24 hours) */
  recent: Record<number, [number, number, number, number]>;
}

const span = (minutes: number[] = []): number =>
  [...minutes].sort((a, b) => a - b).reduce((n, m, i, all) => n + (i > 0 && m - all[i - 1]! <= GAP_MIN ? m - all[i - 1]! : 1), 0);

export class UsageScanner {
  readonly #root: string;
  readonly #cache: string | null;
  #s: State = { version: 5, full: false, files: {}, days: {}, seen: {}, minutes: {}, worked: {}, hours: {}, models: {}, lines: {}, costs: {}, recent: {} };
  #running: Promise<void> | null = null;
  /** The minute the last 24 hours start at. */
  #since = 0;
  ready = false;

  constructor(root: string, cache: string | null) {
    this.#root = root;
    this.#cache = cache;
    if (cache) {
      try {
        const s = JSON.parse(readFileSync(cache, "utf8"));
        if (s?.version === 5) {
          this.#s = s;
          this.ready = true;
        }
      } catch {
        /* first run */
      }
    }
  }

  scan(now = Date.now()): Promise<void> {
    this.#running ??= this.#scan(now).finally(() => (this.#running = null));
    return this.#running;
  }

  async #scan(now: number): Promise<void> {
    const oldest = daysAgo(now, WINDOW_DAYS - 1);
    this.#since = Math.floor(now / 60_000) - DAY_MIN;
    let changed = false;
    const names = await readdir(this.#root, { recursive: true }).catch(() => [] as string[]);
    for (const n of names) {
      if (!n.endsWith(".jsonl")) continue;
      const st = await stat(join(this.#root, n)).catch(() => null);
      if (!st?.isFile() || (this.#s.full && dayKey(st.mtimeMs) < oldest)) continue;
      let from = this.#s.files[n] ?? 0;
      if (st.size < from) from = 0; // the file was rewritten; counting each id once prevents doubles
      if (st.size === from) continue;
      this.#s.files[n] = await this.#file(join(this.#root, n), from, this.#s.full ? oldest : "").catch(() => from);
      changed = true;
    }
    this.#s.full = true;
    for (const m of Object.keys(this.#s.recent)) if (Number(m) <= this.#since) delete this.#s.recent[Number(m)];
    for (const d of Object.keys(this.#s.seen)) if (d < oldest) delete this.#s.seen[d];
    for (const d of Object.keys(this.#s.minutes)) {
      if (d >= daysAgo(now, 1)) continue;
      this.#s.worked[d] = Math.max(this.#s.worked[d] ?? 0, span(this.#s.minutes[d]));
      delete this.#s.minutes[d];
    }
    this.ready = true;
    if (changed && this.#cache) {
      mkdirSync(dirname(this.#cache), { recursive: true });
      writeFileSync(`${this.#cache}.tmp`, JSON.stringify(this.#s));
      renameSync(`${this.#cache}.tmp`, this.#cache);
    }
  }

  /** Reads the file from `from` and returns the end of the last complete line. */
  async #file(path: string, from: number, oldest: string): Promise<number> {
    const fh = await open(path, "r");
    try {
      let done = from;
      let rest: Buffer = Buffer.alloc(0);
      const chunk = Buffer.allocUnsafe(CHUNK);
      for (;;) {
        const { bytesRead } = await fh.read(chunk, 0, CHUNK, done + rest.length);
        if (!bytesRead) return done;
        const data = Buffer.concat([rest, chunk.subarray(0, bytesRead)]);
        let at = 0;
        for (let nl = data.indexOf(10); nl >= 0; nl = data.indexOf(10, at)) {
          const line = data.subarray(at, nl);
          if (line.includes('"type":"assistant"') && line.includes('"usage":{')) this.#line(line.toString("utf8"), oldest);
          else if (line.includes('"structuredPatch":')) this.#patch(line.toString("utf8"), oldest);
          at = nl + 1;
        }
        done += at;
        rest = Buffer.from(data.subarray(at));
      }
    } finally {
      await fh.close();
    }
  }

  /** Result of a file edit: only the lines are counted, the content is not kept. */
  #patch(raw: string, oldest: string): void {
    let j: any;
    try {
      j = JSON.parse(raw);
    } catch {
      return;
    }
    const r = j.toolUseResult;
    const ts = Date.parse(j.timestamp);
    const id = j.message?.content?.[0]?.tool_use_id;
    if (j.type !== "user" || !Array.isArray(r?.structuredPatch) || !id || !Number.isFinite(ts)) return;
    const day = dayKey(ts);
    const seen = (this.#s.seen[day] ??= {});
    const key = String(id).slice(-16);
    if (day < oldest || key in seen) return;
    seen[key] = 0;
    const n = (this.#s.lines[day] ??= [0, 0]);
    const [had, lost] = n;
    if (r.type === "create" && typeof r.content === "string") n[0] += r.content.split("\n").length - (r.content.endsWith("\n") ? 1 : 0);
    for (const h of r.structuredPatch) {
      for (const l of Array.isArray(h?.lines) ? h.lines : []) {
        if (l[0] === "+") n[0]++;
        else if (l[0] === "-") n[1]++;
      }
    }
    this.#recent(ts, 0, 0, n[0] - had, n[1] - lost);
  }

  #recent(ts: number, ...add: [number, number, number, number]): void {
    const minute = Math.floor(ts / 60_000);
    if (minute <= this.#since || !add.some(Boolean)) return;
    const row = (this.#s.recent[minute] ??= [0, 0, 0, 0]);
    add.forEach((v, i) => (row[i]! += v));
  }

  #line(raw: string, oldest: string): void {
    let j: any;
    try {
      j = JSON.parse(raw);
    } catch {
      return;
    }
    const u = j.message?.usage;
    const ts = Date.parse(j.timestamp);
    if (j.type !== "assistant" || !u || !j.message.id || !Number.isFinite(ts)) return;
    const day = dayKey(ts);
    if (day < oldest) return;
    const min = Math.floor(ts / 60_000);
    const mins = (this.#s.minutes[day] ??= []);
    if (!mins.includes(min)) mins.push(min);
    const num = (v: unknown) => (typeof v === "number" && v > 0 ? v : 0);
    const seen = (this.#s.seen[day] ??= {});
    const t = (this.#s.days[day] ??= zero());
    const id = String(j.message.id).slice(-16);
    const out = num(u.output_tokens);
    const prev = seen[id];
    const cost = costOf(String(j.message.model ?? ""), u);
    const dollars = prev === undefined ? cost.input + out * cost.perOutput : Math.max(0, out - prev) * cost.perOutput;
    if (dollars) this.#s.costs[day] = (this.#s.costs[day] ?? 0) + dollars;
    const add = prev === undefined ? num(u.input_tokens) + num(u.cache_read_input_tokens) + num(u.cache_creation_input_tokens) + out : Math.max(0, out - prev);
    this.#recent(ts, add, dollars, 0, 0);
    if (add) {
      (this.#s.hours[day] ??= new Array(24).fill(0))[new Date(ts).getHours()]! += add;
      const m = (this.#s.models[day] ??= {});
      const model = String(j.message.model ?? "");
      m[model] = (m[model] ?? 0) + add;
    }
    if (prev === undefined) {
      t.input += num(u.input_tokens);
      t.cacheRead += num(u.cache_read_input_tokens);
      t.cacheWrite += num(u.cache_creation_input_tokens);
      t.output += out;
      seen[id] = out;
    } else if (out > prev) {
      t.output += out - prev;
      seen[id] = out;
    }
  }

  summary(now = Date.now()): Usage | null {
    if (!this.ready) return null;
    const oldest = daysAgo(now, WINDOW_DAYS - 1);
    const m = zero();
    for (const [d, t] of Object.entries(this.#s.days)) {
      if (d < oldest) continue;
      for (const k of Object.keys(m) as Array<keyof Totals>) m[k] += t[k];
    }
    const used = (d: string) => sum(this.#s.days[d] ?? zero()) > 0;
    let streak = 0;
    // no work yet today: the streak counts from yesterday
    for (let i = used(daysAgo(now, 0)) ? 0 : 1; used(daysAgo(now, i)); i++) streak++;
    const today = dayKey(now);
    let record = 0;
    for (const [d, t] of Object.entries(this.#s.days)) if (d < today) record = Math.max(record, sum(t));
    const since = Math.floor(now / 60_000) - DAY_MIN;
    const [tokens, cost, added, removed] = [0, 1, 2, 3].map((i) => Object.entries(this.#s.recent).reduce((n, [m, row]) => (Number(m) > since ? n + row[i]! : n), 0)) as [number, number, number, number];
    const worked = Object.values(this.#s.minutes).flat().filter((m) => m > since);
    const last24 = { tokens, cost, minutes: worked.length ? span(worked) : 0, added, removed };
    const total = Object.values(this.#s.days).reduce((n, t) => n + sum(t), 0);
    const inAll = m.input + m.cacheRead + m.cacheWrite;
    return { month: sum(m), today: sum(this.#s.days[dayKey(now)] ?? zero()), output: m.output, cachedPct: inAll ? Math.round((m.cacheRead / inAll) * 100) : 0, streak, record, total, last24 };
  }

  history(): History {
    const { hours, models, lines, minutes, costs } = this.#s;
    const worked = { ...this.#s.worked };
    for (const [d, m] of Object.entries(minutes)) worked[d] = Math.max(worked[d] ?? 0, span(m));
    return { days: Object.fromEntries(Object.entries(this.#s.days).map(([d, t]) => [d, sum(t)])), hours, models, lines, worked, costs };
  }
}
