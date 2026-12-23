// Live Claude Code sessions: ~/.claude/sessions/<pid>.json (the desktop app, the CLI and the IDEs all write there).
import { closeSync, existsSync, openSync, readdirSync, readFileSync, readSync, statSync } from "node:fs";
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
/** Unless it waits for a command: that writes nothing until it is done, and may run for 10 minutes. */
const AGENT_TOOL_MS = 15 * 60_000;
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

/** An agent that got a whole conversation answers for the first time after some 260 KB. */
const HEAD_BYTES = 1024 * 1024;

/** The model of the first answer in a transcript; null when there is none yet. */
function answeredBy(path: string): string | null {
  const fd = openSync(path, "r");
  try {
    const buf = Buffer.allocUnsafe(Math.min(HEAD_BYTES, statSync(path).size));
    for (const line of buf.toString("utf8", 0, readSync(fd, buf, 0, buf.length, 0)).split("\n")) {
      if (!line.includes('"assistant"')) continue;
      try {
        const o = JSON.parse(line);
        if (o.type === "assistant" && String(o.message?.model).startsWith("claude-")) return o.message.model;
      } catch {
        /* cut off at the end */
      }
    }
    return null;
  } finally {
    closeSync(fd);
  }
}

const TAIL_BYTES = 64 * 1024;

/**
 * What an agent does by the last message in its transcript. The agents of a workflow, and those that the user
 * interrupts, end without a note in their record.
 */
function doing(path: string): "ended" | "tool" | null {
  const fd = openSync(path, "r");
  try {
    const { size } = statSync(path);
    const buf = Buffer.allocUnsafe(Math.min(TAIL_BYTES, size));
    const lines = buf.toString("utf8", 0, readSync(fd, buf, 0, buf.length, size - buf.length)).split("\n");
    for (const line of lines.reverse()) {
      if (!line.includes('"type":"assistant"') && !line.includes('"type":"user"')) continue;
      const { type, message } = JSON.parse(line);
      const blocks: any[] = Array.isArray(message?.content) ? message.content : [];
      if (type === "assistant") return blocks.some((b) => b.type === "tool_use") ? "tool" : null;
      const over = blocks.some((b) => (b.type === "tool_result" ? b.content === "Structured output provided successfully" : String(b.text).startsWith("[Request interrupted")));
      return over ? "ended" : null;
    }
  } catch {
    /* a line that is cut off says nothing */
  } finally {
    closeSync(fd);
  }
  return null;
}

interface Tracked {
  transcript: Transcript | null;
  locatedAt: number;
  wasActive: boolean | null;
  finished: Map<string, number>;
  /** Exact models of the agents, by file. */
  models: Map<string, string>;
  /** What the agents do, by file, with the state of the file it was read from. */
  doing: Map<string, { mark: string; what: ReturnType<typeof doing> }>;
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
      if (!n.endsWith(".meta.json")) continue;
      try {
        // a finished agent works again after a new message, and its file then says so
        const written = statSync(join(dir, n)).mtimeMs;
        if (t.finished.get(n) === written) continue;
        const meta = JSON.parse(readFileSync(join(dir, n), "utf8"));
        const log = join(dir, n.replace(/\.meta\.json$/, ".jsonl"));
        const { mtimeMs: mtime, size } = statSync(log);
        if (meta.finished) t.finished.set(n, written);
        else if (mtime >= startedAt && now - mtime < AGENT_TOOL_MS) {
          let last = t.doing.get(n);
          const mark = `${mtime} ${size}`;
          if (last?.mark !== mark) t.doing.set(n, (last = { mark, what: doing(log) }));
          if (last.what === "ended" || (last.what !== "tool" && now - mtime >= AGENT_STALE_MS)) continue;
          // the record only has a short name such as "opus", or "inherit"
          const short = typeof meta.model === "string" && meta.model !== "inherit" ? meta.model : t.transcript.model;
          const exact = t.models.get(n) ?? answeredBy(log) ?? (size > HEAD_BYTES ? short : null);
          if (exact) t.models.set(n, exact);
          out.push(exact ?? short);
        }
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
      if (!t) this.#tracked.set(s.sessionId, (t = { transcript: null, locatedAt: 0, wasActive: null, finished: new Map(), models: new Map(), doing: new Map(), listed: true }));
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
      if (!t) this.#tracked.set(s.id, (t = { transcript: null, locatedAt: 0, wasActive: null, finished: new Map(), models: new Map(), doing: new Map(), listed: true }));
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
      if (!t) this.#tracked.set(id, (t = { transcript: new Transcript(path), locatedAt: now, wasActive: null, finished: new Map(), models: new Map(), doing: new Map(), listed: false }));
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
