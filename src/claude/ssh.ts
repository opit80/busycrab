// Sessions that the desktop app runs on another computer over SSH. Claude Code writes its files there, and the copy of
// the transcript arrives late, often only at the end of a turn; but the app keeps a record of every session here and notes
// whether a turn is running.
// The format is not documented: a record without this leaves the decision to the transcript.
//
// PRIVACY: only the fields of SshSession leave this file. The records also hold chat titles and the address of the
// other computer; they are never stored anywhere.
import { readdirSync, readFileSync, statSync } from "node:fs";
import { homedir } from "node:os";
import { basename, join } from "node:path";

export interface SshSession {
  id: string;
  model: string | null;
  project: string;
  /** Start of the turn that is running by the clock of this computer, or null. */
  turnAt: number | null;
  /** Last start or end of a turn; 0 if the record does not say. */
  edgeAt: number;
  /** The last turn was stopped before its end. */
  cut: boolean;
  errorAt: number;
}

const SCAN_MS = 3000;

const list = (dir: string): string[] => {
  try {
    return readdirSync(dir);
  } catch {
    return [];
  }
};

/** Where the desktop app may keep its data; it depends on the version and the installer. */
export function desktopHomes(): string[] {
  if (process.platform !== "win32") return [];
  const local = process.env.LOCALAPPDATA || join(homedir(), "AppData", "Local");
  const roaming = process.env.APPDATA || join(homedir(), "AppData", "Roaming");
  return [
    join(roaming, "Claude"),
    ...list(join(local, "Claude-Data")).map((d) => join(local, "Claude-Data", d)),
    ...list(join(local, "Packages")).filter((d) => d.startsWith("Claude_")).map((d) => join(local, "Packages", d, "LocalCache", "Roaming", "Claude")),
  ];
}

const time = (x: unknown): number => (typeof x === "number" ? x : 0);

function parse(file: string): SshSession | null {
  const j = JSON.parse(readFileSync(file, "utf8"));
  // the app forgets the process when it closes the session
  if (!j.sshConfig || j.isArchived || !j.sshRemoteProcessId || typeof j.cliSessionId !== "string") return null;
  return {
    id: j.cliSessionId,
    model: typeof j.model === "string" ? j.model : null,
    project: basename(String(j.cwd ?? "").replace(/\\/g, "/")),
    turnAt: j.sshReattach?.midTurn === true ? time(j.lastTurnEdgeAt) || time(j.lastActivityAt) || null : null,
    edgeAt: time(j.lastTurnEdgeAt),
    cut: j.lastTurnCutShort === true,
    errorAt: time(j.errorAt),
  };
}

interface Cached {
  mtime: number;
  session: SshSession | null;
}

export class SshReader {
  readonly #homes: () => string[];
  #cache = new Map<string, Cached>();
  #at = 0;
  #found: SshSession[] = [];

  constructor(homes: () => string[] = desktopHomes) {
    this.#homes = homes;
  }

  /** The open ones. The app writes a record again when it starts, so what is older than `appStart` is a leftover. */
  read(now: number, appStart: number | null): SshSession[] {
    if (appStart === null) return [];
    if (now - this.#at < SCAN_MS && now >= this.#at) return this.#found;
    this.#at = now;
    const cache = new Map<string, Cached>();
    for (const home of this.#homes()) {
      const root = join(home, "claude-code-sessions");
      for (const account of list(root))
        for (const org of list(join(root, account)))
          for (const f of list(join(root, account, org))) {
            if (!/^local_.*\.json$/.test(f)) continue;
            const file = join(root, account, org, f);
            try {
              const mtime = statSync(file).mtimeMs;
              if (mtime < appStart) continue;
              const old = this.#cache.get(file);
              cache.set(file, old?.mtime === mtime ? old : { mtime, session: parse(file) });
            } catch {
              /* half-written or gone: read on the next round */
            }
          }
    }
    this.#cache = cache;
    this.#found = [...cache.values()].flatMap((x) => x.session ?? []);
    return this.#found;
  }
}
