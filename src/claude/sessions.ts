// Live Claude Code sessions: ~/.claude/sessions/<pid>.json (the desktop app, the CLI and the IDEs all write there).
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { homedir, uptime } from "node:os";
import { basename, join } from "node:path";
import type { Scene } from "../render/scenes.ts";
import { type Progress, Transcript } from "./transcript.ts";

export interface LiveSession {
  id: string;
  /** Working, or waiting for the user. */
  active: boolean;
  scene: Scene;
  model: string | null;
  /** Start of the current task. */
  since: number;
  /** Models of the subagents that are running now. */
  agents: Array<string | null>;
  project: string;
  progress: Progress | null;
}

export interface Snapshot {
  sessions: LiveSession[];
  /** Start of the oldest live session; without the desktop app the timer counts from here. */
  firstStart: number | null;
  outcome: { kind: "done" | "error"; at: number; model: string | null } | null;
  lastModel: string | null;
}

/** A subagent that has not written to its file for this long counts as finished (or dead). */
const AGENT_STALE_MS = 5 * 60_000;
const LOCATE_MS = 30_000;

export const claudeHome = (): string => process.env.CLAUDE_CONFIG_DIR || join(homedir(), ".claude");

export function alive(pid: number): boolean {
  try {
    process.kill(pid, 0);
    return true;
  } catch (e) {
    return (e as NodeJS.ErrnoException).code === "EPERM";
  }
}

interface Tracked {
  transcript: Transcript | null;
  locatedAt: number;
  wasActive: boolean | null;
  finished: Set<string>;
}

export class SessionReader {
  readonly home: string;
  #tracked = new Map<string, Tracked>();
  #outcome: Snapshot["outcome"] = null;
  #lastModel: string | null = null;
  readonly #alive: (pid: number) => boolean;

  constructor(home = claudeHome(), isAlive = alive) {
    this.home = home;
    this.#alive = isAlive;
  }

  #locate(id: string): string | null {
    const root = join(this.home, "projects");
    let best: { p: string; m: number } | null = null;
    for (const d of readdirSync(root)) {
      const p = join(root, d, `${id}.jsonl`);
      if (!existsSync(p)) continue;
      const m = statSync(p).mtimeMs;
      if (!best || m > best.m) best = { p, m };
    }
    return best?.p ?? null;
  }

  #agents(t: Tracked, startedAt: number, now: number): Array<string | null> {
    if (!t.transcript) return [];
    const dir = join(t.transcript.path.replace(/\.jsonl$/, ""), "subagents");
    let names: string[];
    try {
      names = readdirSync(dir, { recursive: true }) as string[];
    } catch {
      return [];
    }
    const out: Array<string | null> = [];
    for (const n of names) {
      if (!n.endsWith(".meta.json") || t.finished.has(n)) continue;
      try {
        const meta = JSON.parse(readFileSync(join(dir, n), "utf8"));
        const mtime = statSync(join(dir, n.replace(/\.meta\.json$/, ".jsonl"))).mtimeMs;
        if (meta.finished) t.finished.add(n);
        else if (mtime >= startedAt && now - mtime < AGENT_STALE_MS) out.push(typeof meta.model === "string" ? meta.model : null);
      } catch {
        /* half-written file: read on the next round */
      }
    }
    return out;
  }

  read(now = Date.now()): Snapshot {
    const boot = now - uptime() * 1000 - 60_000;
    const sessions: LiveSession[] = [];
    let firstStart: number | null = null;
    let files: string[] = [];
    try {
      files = readdirSync(join(this.home, "sessions")).filter((f) => /^\d+\.json$/.test(f));
    } catch {
      /* Claude Code has never run */
    }
    const live = new Set<string>();
    for (const f of files) {
      let s: any;
      try {
        s = JSON.parse(readFileSync(join(this.home, "sessions", f), "utf8"));
      } catch {
        continue;
      }
      if (typeof s.sessionId !== "string" || !(s.startedAt > boot) || !this.#alive(s.pid)) continue;
      if (/[\\/]\.claude[\\/]spares[\\/]/.test(String(s.cwd))) continue; // an empty session that was started in advance
      live.add(s.sessionId);
      firstStart = firstStart === null ? s.startedAt : Math.min(firstStart, s.startedAt);

      let t = this.#tracked.get(s.sessionId);
      if (!t) this.#tracked.set(s.sessionId, (t = { transcript: null, locatedAt: 0, wasActive: null, finished: new Set() }));
      if (now - t.locatedAt > (t.transcript ? LOCATE_MS : 2000)) {
        t.locatedAt = now;
        const p = this.#locate(s.sessionId);
        if (p && p !== t.transcript?.path) t.transcript = new Transcript(p);
      }
      try {
        t.transcript?.poll();
      } catch {
        t.transcript = null;
      }
      const agents = this.#agents(t, s.startedAt, now);
      const waiting = s.status === "waiting";
      const active = s.status === "busy" || waiting || agents.length > 0;
      const model = t.transcript?.model ?? null;
      const since = s.promptedAt ?? s.statusUpdatedAt ?? s.startedAt;
      if (active) this.#lastModel = model ?? this.#lastModel;
      if (t.wasActive && !active && !t.transcript?.interrupted) {
        const failed = (t.transcript?.errorAt ?? 0) > now - 60_000;
        this.#outcome = { kind: failed ? "error" : "done", at: now, model };
      }
      t.wasActive = active;
      sessions.push({ id: s.sessionId, active, scene: waiting ? "waiting" : (t.transcript?.scene(now) ?? "thinking"), model, since, agents, progress: t.transcript?.plan.progress ?? null, project: basename(String(s.cwd).replace(/\\/g, "/")) });
    }
    for (const id of this.#tracked.keys()) if (!live.has(id)) this.#tracked.delete(id);
    return { sessions, firstStart, outcome: this.#outcome, lastModel: this.#lastModel };
  }
}
