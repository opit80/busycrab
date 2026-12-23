// Live Claude Code sessions: ~/.claude/sessions/<pid>.json (the desktop app, the CLI and the IDEs all write there).
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { homedir, uptime } from "node:os";
import { basename, join } from "node:path";
import type { Scene } from "../render/scenes.ts";
import { desktopHomes, SshReader } from "./ssh.ts";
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
/** Sessions that are missing from ~/.claude/sessions are looked for this often, among transcripts written in this time. */
const UNLISTED_MS = 10_000;
const UNLISTED_AGE_MS = 10 * 60_000;
/** The clock of another computer may be this much ahead of ours. */
const SKEW_MS = 60_000;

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
  listed: boolean;
  remote?: boolean;
}

export class SessionReader {
  readonly home: string;
  #tracked = new Map<string, Tracked>();
  #outcome: Snapshot["outcome"] = null;
  #lastModel: string | null = null;
  #unlisted = new Map<string, string>();
  #unlistedAt = 0;
  /** When a listed session ended. Closed in the middle of its work, it must not count as an unlisted one. */
  #ended = new Map<string, number>();
  readonly #alive: (pid: number) => boolean;
  readonly #ssh: SshReader;

  constructor(home = claudeHome(), isAlive = alive, homes = desktopHomes) {
    this.home = home;
    this.#alive = isAlive;
    this.#ssh = new SshReader(homes);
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

  /** Finds the transcript of a session and reads what is new in it. */
  #pollTranscript(t: Tracked, id: string, now: number): void {
    try {
      if (now - t.locatedAt > (t.transcript ? LOCATE_MS : 2000)) {
        t.locatedAt = now;
        const p = this.#locate(id);
        if (p && p !== t.transcript?.path) t.transcript = new Transcript(p);
      }
      t.transcript?.poll();
    } catch {
      t.transcript = null;
    }
  }

  /** The desktop app runs some sessions without listing them; only their transcripts show that they work. */
  #findUnlisted(listed: Set<string>, now: number): Map<string, string> {
    if (now - this.#unlistedAt < UNLISTED_MS && now >= this.#unlistedAt) return this.#unlisted;
    this.#unlistedAt = now;
    this.#unlisted = new Map();
    try {
      const root = join(this.home, "projects");
      for (const d of readdirSync(root, { withFileTypes: true })) {
        if (!d.isDirectory()) continue;
        for (const f of readdirSync(join(root, d.name))) {
          const id = f.slice(0, -6);
          if (!f.endsWith(".jsonl") || listed.has(id)) continue;
          if (now - statSync(join(root, d.name, f)).mtimeMs < UNLISTED_AGE_MS) this.#unlisted.set(id, join(root, d.name, f));
        }
      }
    } catch {
      /* no projects yet, or a file went away meanwhile */
    }
    return this.#unlisted;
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

  /** Remembers the model, and how the work ended when it just did. */
  #follow(t: Tracked, active: boolean, now: number, model = t.transcript?.model ?? null, end?: { cut: boolean; errorAt: number }): void {
    if (active) this.#lastModel = model ?? this.#lastModel;
    if (t.wasActive && !active && !(end ? end.cut : t.transcript?.interrupted)) {
      const failed = Math.max(t.transcript?.errorAt ?? 0, end?.errorAt ?? 0) > now - 60_000;
      this.#outcome = { kind: failed ? "error" : "done", at: now, model };
    }
    t.wasActive = active;
  }

  /** `appStart`: since when the desktop app is open. Without it there are no SSH sessions. */
  read(now = Date.now(), appStart: number | null = null): Snapshot {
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
      if (typeof s.sessionId !== "string") continue;
      if (!(s.startedAt > boot) || !this.#alive(s.pid)) {
        if (!this.#ended.has(s.sessionId)) this.#ended.set(s.sessionId, now);
        continue;
      }
      if (/[\\/]\.claude[\\/]spares[\\/]/.test(String(s.cwd))) continue; // an empty session that was started in advance
      live.add(s.sessionId);
      this.#ended.delete(s.sessionId);
      firstStart = firstStart === null ? s.startedAt : Math.min(firstStart, s.startedAt);

      let t = this.#tracked.get(s.sessionId);
      if (!t) this.#tracked.set(s.sessionId, (t = { transcript: null, locatedAt: 0, wasActive: null, finished: new Set(), listed: true }));
      t.listed = true;
      this.#pollTranscript(t, s.sessionId, now);
      const agents = this.#agents(t, s.startedAt, now);
      const waiting = s.status === "waiting";
      const active = s.status === "busy" || waiting || agents.length > 0 || (s.status === undefined && (t.transcript?.working(now) ?? false));
      const model = t.transcript?.model ?? null;
      const since = s.promptedAt ?? s.statusUpdatedAt ?? s.startedAt;
      this.#follow(t, active, now);
      sessions.push({ id: s.sessionId, active, scene: waiting ? "waiting" : (t.transcript?.scene(now) ?? "thinking"), model, since, agents, progress: t.transcript?.plan.progress ?? null, project: basename(String(s.cwd).replace(/\\/g, "/")) });
    }
    for (const s of this.#ssh.read(now, appStart)) {
      if (live.has(s.id)) continue;
      live.add(s.id);
      this.#ended.delete(s.id);
      let t = this.#tracked.get(s.id);
      if (!t) this.#tracked.set(s.id, (t = { transcript: null, locatedAt: 0, wasActive: null, finished: new Set(), listed: true }));
      t.listed = t.remote = true;
      this.#pollTranscript(t, s.id, now);
      const x = t.transcript;
      const active = s.turnAt !== null || (x !== null && x.working(now) && x.lineAt > s.edgeAt + SKEW_MS);
      const model = s.model ?? x?.model ?? null;
      this.#follow(t, active, now, model, s);
      // the copy of the transcript is late: until the new turn is in it, it only knows the last one
      const known = x !== null && x.turnAt !== null;
      sessions.push({ id: s.id, active, scene: known ? x.scene(now) : "thinking", model, since: s.turnAt ?? x?.turnAt ?? now, agents: [], progress: known ? x.plan.progress : null, project: s.project });
    }
    for (const [id, t] of this.#tracked) if (t.listed && !live.has(id) && !this.#ended.has(id)) this.#ended.set(id, now + (t.remote ? SKEW_MS : 0));
    for (const [id, path] of this.#findUnlisted(live, now)) {
      if (live.has(id)) continue;
      let t = this.#tracked.get(id);
      if (!t) this.#tracked.set(id, (t = { transcript: new Transcript(path), locatedAt: now, wasActive: null, finished: new Set(), listed: false }));
      t.listed = false;
      try {
        t.transcript?.poll();
      } catch {
        continue;
      }
      live.add(id);
      const x = t.transcript;
      const active = x !== null && x.working(now) && x.lineAt > (this.#ended.get(id) ?? 0);
      this.#follow(t, active, now);
      if (x && active) sessions.push({ id, active, scene: x.scene(now), model: x.model, since: x.turnAt ?? now, agents: this.#agents(t, x.turnAt ?? now, now), progress: x.plan.progress, project: "" });
    }
    for (const id of this.#tracked.keys()) if (!live.has(id)) this.#tracked.delete(id);
    return { sessions, firstStart, outcome: this.#outcome, lastModel: this.#lastModel };
  }
}
