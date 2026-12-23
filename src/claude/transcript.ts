// Follows the transcript of one session and answers "what is it doing right now?" with a one-word scene.
//
// PRIVACY: only the scene name, the model id and timestamps leave this file.
// Message text, commands, file paths and chat titles are never stored anywhere.
import { closeSync, openSync, readSync, statSync } from "node:fs";
import type { Scene } from "../render/scenes.ts";

const TAIL = 2 * 1024 * 1024;
/** Most tools finish at once; the last one stays on screen this long so the scene does not flicker. */
const STICKY_MS = 15_000;

const TEST = /\b(vitest|jest|pytest|playwright test|mocha|ctest|node --test|(?:npm|pnpm|yarn|bun|cargo|go|dotnet|gradlew?)\s+(?:run\s+)?(?:test|check|lint|typecheck|clippy|vet)|tsc\b|eslint)\b/i;
const SHIP = /\b(git\s+(?:-C\s+\S+\s+)?(?:(?:commit|push|merge)(?![-\w])|tag(?=\s+(?:-[asmfu]+\s+)*[\w"'$]))|gh\s+(?:pr|release)\s+(?:create|merge)|(?:vercel|wrangler|netlify|fly|firebase)\s+(?:deploy|publish|--prod)|npm\s+publish|docker\s+push)\b/i;
const INSTALL = /\b((?:npm|pnpm|yarn|bun)\s+(?:i|ci|install|add)\b|(?:pip3?|uv|cargo|go|gem|brew|apt(?:-get)?|winget|choco|scoop)\s+(?:pip\s+)?(?:install|add|get)\b|playwright\s+install|dotnet\s+(?:add|restore))/i;
const BUILD = /\b((?:npm|pnpm|yarn|bun)\s+(?:run\s+)?build|(?:cargo|go|dotnet|docker|vite|next|swift|flutter)\s+build|gradlew?(?:\.bat)?\s+\S*(?:assemble|build)|mvn\s|msbuild|cmake|csc(?:\.exe)?\s)/i;
const EDIT = /(<<\s*['"]?\w+|\bsed\s+-i|\bSet-Content\b|\bOut-File\b|\bAdd-Content\b|\bapply_patch\b)/;
const LOOK = /^\s*(?:cd\s+\S+\s*(?:&&|;)\s*)?(?:cat|head|tail|less|grep|rg|ls|find|fd|tree|wc|sed\s+-n|git\s+(?:status|log|diff|show|blame)|Get-Content|Get-ChildItem|Select-String)\b/i;

/** Commands that only show or look for text; what they name does not run. */
const QUOTE = /\b(?:grep|rg|echo|printf|Select-String|Write-Output|Write-Host)\b(?:"[^"]*"|'[^']*'|[^;&|\n"'])*/gi;

export function classifyCommand(cmd: string): Scene {
  // the content of a file written by a command is not a command
  const bare = cmd.replace(/<<-?\s*['"]?(\w+)['"]?[\s\S]*?\n\s*\1(?=\s|$)/g, "").replace(/@'[\s\S]*?\n'@/g, "").replace(QUOTE, "");
  if (SHIP.test(bare)) return "shipping";
  if (TEST.test(bare)) return "testing";
  if (INSTALL.test(bare)) return "installing";
  if (BUILD.test(bare)) return "building";
  if (EDIT.test(cmd)) return "coding";
  if (LOOK.test(cmd)) return "reading";
  return "terminal";
}

/** null = an internal tool that means nothing to the user; it leaves the scene alone. */
export function classifyTool(name: string, input?: { command?: unknown } | null): Scene | null {
  if (/^(AskUserQuestion|ExitPlanMode)$/.test(name)) return "waiting";
  if (/^(Edit|Write|MultiEdit|NotebookEdit)$/.test(name)) return "coding";
  if (/^(Read|Grep|Glob|LS|LSP|NotebookRead)$/.test(name)) return "reading";
  if (/^(Bash|PowerShell)$/.test(name)) return classifyCommand(typeof input?.command === "string" ? input.command : "");
  if (/^(WebSearch|WebFetch)$/.test(name) || /^mcp__.*(browser|brave|chrome|playwright)/i.test(name)) return "web";
  if (/^mcp__terminal__/.test(name)) return "terminal";
  if (/^mcp__ccd_|^(Todo|Task|Cron)|^(Agent|Workflow|ToolSearch|Skill|SendMessage|ListAgents|MarkChapter|Monitor|BashOutput|KillShell|EnterPlanMode|ScheduleWakeup)$/.test(name)) return null;
  return "tools";
}

export interface Progress {
  done: number;
  total: number;
}

type Step = "pending" | "in_progress" | "completed";

/** Follows the step list. Only the states are kept, never the text of a step. */
export class Plan {
  #steps: Step[] = [];

  apply(name: string, input: any): void {
    if (name.endsWith("__wrap_up")) this.#steps = this.#steps.map(() => "completed");
    const list = name === "TodoWrite" ? input?.todos : name.endsWith("__update_plan") ? input?.items : undefined;
    if (Array.isArray(list)) this.#steps = list.map((x) => (x?.status === "completed" || x?.status === "in_progress" ? x.status : "pending"));
    if (!name.endsWith("__update_plan")) return;
    for (const i of Array.isArray(input?.done) ? input.done : []) if (this.#steps[i - 1]) this.#steps[i - 1] = "completed";
    if (input?.advance === true) {
      this.#steps = this.#steps.map((s) => (s === "in_progress" ? "completed" : s));
      const next = this.#steps.indexOf("pending");
      if (next >= 0) this.#steps[next] = "in_progress";
    }
    if (this.#steps[input?.start - 1]) this.#steps[input.start - 1] = "in_progress";
  }

  clear(): void {
    this.#steps = [];
  }

  get progress(): Progress | null {
    return this.#steps.length < 2 ? null : { done: this.#steps.filter((s) => s === "completed").length, total: this.#steps.length };
  }
}

/** An unfinished turn that wrote nothing for this long was cut off. */
const TURN_STALE_MS = 10 * 60_000;

export class Transcript {
  readonly plan = new Plan();
  readonly path: string;
  model: string | null = null;
  errorAt = 0;
  interrupted = false;
  /** Start of the turn that is running, or null. */
  turnAt: number | null = null;
  /** Time of the last message. */
  lineAt = 0;
  #offset = -1;
  #rest: Buffer = Buffer.alloc(0);
  #pending = new Map<string, Scene>();
  #last: { scene: Scene; at: number } | null = null;

  constructor(path: string) {
    this.path = path;
  }

  /** Reads the lines added since the last call. */
  poll(): void {
    const size = statSync(this.path).size;
    let skipFirst = false;
    if (this.#offset < 0 || size < this.#offset) {
      this.#offset = Math.max(0, size - TAIL);
      this.#rest = Buffer.alloc(0);
      skipFirst = this.#offset > 0;
    }
    if (size === this.#offset) return;
    const fd = openSync(this.path, "r");
    try {
      const buf = Buffer.alloc(size - this.#offset);
      const got = readSync(fd, buf, 0, buf.length, this.#offset);
      this.#offset += got;
      const data = this.#rest.length ? Buffer.concat([this.#rest, buf.subarray(0, got)]) : buf.subarray(0, got);
      let from = skipFirst ? data.indexOf(10) + 1 : 0;
      for (let nl = data.indexOf(10, from); nl >= 0; nl = data.indexOf(10, from)) {
        this.line(data.toString("utf8", from, nl));
        from = nl + 1;
      }
      this.#rest = Buffer.from(data.subarray(from));
    } finally {
      closeSync(fd);
    }
  }

  line(raw: string): void {
    if (!raw.includes('"type":"assistant"') && !raw.includes('"type":"user"')) return;
    let j: any;
    try {
      j = JSON.parse(raw);
    } catch {
      return;
    }
    if (j.isSidechain || j.isMeta) return;
    const at = Date.parse(j.timestamp) || 0;
    this.lineAt = Math.max(this.lineAt, at);
    const content = j.message?.content;
    if (j.type === "assistant") {
      this.interrupted = false;
      const more = !j.isApiErrorMessage && (j.message?.stop_reason ?? "tool_use") === "tool_use";
      this.turnAt = more ? (this.turnAt ?? at) : null;
      if (j.isApiErrorMessage) {
        this.errorAt = at;
        return;
      }
      if (typeof j.message?.model === "string" && j.message.model.startsWith("claude")) this.model = j.message.model;
      for (const b of Array.isArray(content) ? content : []) {
        if (b.type === "text") this.#last = { scene: "writing", at };
        if (b.type !== "tool_use") continue;
        this.plan.apply(String(b.name), b.input);
        const scene = classifyTool(String(b.name), b.input);
        if (!scene) continue;
        this.#pending.set(String(b.id), scene);
        this.#last = { scene, at };
      }
    } else if (j.type === "user") {
      const blocks = Array.isArray(content) ? content : [{ type: "text", text: content }];
      for (const b of blocks) {
        if (b.type === "tool_result") {
          if (this.#pending.get(b.tool_use_id) === "waiting") this.#last = null;
          this.#pending.delete(b.tool_use_id);
        } else if (b.type === "text") {
          this.#pending.clear();
          this.#last = null;
          // background notifications start with "<"; only a real request starts a new task
          if (typeof b.text === "string" && !b.text.startsWith("<")) this.plan.clear();
          this.interrupted = typeof b.text === "string" && b.text.startsWith("[Request interrupted");
          if (this.interrupted) this.turnAt = null;
          else if (typeof b.text === "string" && !b.text.startsWith("<")) this.turnAt = at;
        }
      }
    }
  }

  /** Is a turn running? For sessions that Claude Code does not report itself. */
  working(now: number): boolean {
    return this.turnAt !== null && now - this.lineAt < TURN_STALE_MS;
  }

  scene(now: number): Scene {
    const pending = [...this.#pending.values()];
    if (pending.includes("waiting")) return "waiting";
    if (pending.length) return pending.at(-1)!;
    if (this.#last && now - this.#last.at < STICKY_MS) return this.#last.scene;
    return "thinking";
  }
}
