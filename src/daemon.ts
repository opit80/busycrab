import { appendFileSync, existsSync, mkdirSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { type Card, decide, toActivity } from "./card.ts";
import { spawn } from "node:child_process";
import { writeStats, writeStatsJson } from "./stats.ts";
import { Celebrations } from "./celebrate.ts";
import { DesktopApp } from "./claude/app.ts";
import { alive, claudeHome, type LiveSession, SessionReader } from "./claude/sessions.ts";
import { UsageScanner } from "./claude/usage.ts";
import { type Config, configPath, loadConfig, rpcHome, saveConfig } from "./config.ts";
import { acquire, contact } from "./control.ts";
import type { DiscordActivity } from "./discord/activity.ts";
import { PresenceClient } from "./discord/presence.ts";
import { autostartEnabled, isHidden, panelFor, patchFor, setAutostart } from "./menu.ts";

const TICK_MS = 1500;
const USAGE_MS = 60_000;
/** A new scene has to last this long before it replaces the old one… */
const SETTLE_MS = 2000;
/** …and every scene stays at least this long. */
const DWELL_MS = 7000;
const CLOSE_GRACE_MS = 8000;
const URGENT = /^(waiting|done|error|idle)$/;

export class Steady {
  #shown: Card | null = null;
  #at = 0;
  #next = "";
  #nextAt = 0;

  /** Updates the text within a scene, but holds back scene changes while tools switch quickly. */
  pick(card: Card, now: number): Card {
    const key = (c: Card | null) => c && `${c.state} ${c.art}`;
    const changed = key(card) !== key(this.#shown);
    if (!this.#shown || !changed || URGENT.test(card.state) || URGENT.test(this.#shown.state)) return this.#show(card, now, changed);
    if (key(card) !== this.#next) {
      this.#next = key(card)!;
      this.#nextAt = now;
    }
    if (now - this.#nextAt >= SETTLE_MS && now - this.#at >= DWELL_MS) return this.#show(card, now, true);
    return this.#shown;
  }

  #show(card: Card, now: number, changed: boolean): Card {
    if (changed) this.#at = now;
    this.#shown = card;
    this.#next = "";
    return card;
  }

  reset(): void {
    this.#shown = null;
  }
}

export const statePath = (): string => join(rpcHome(), "state.json");

/** Process id of the watcher (tray/Tray.cs); with one, the service ends when Claude closes. */
const WATCHER = Number(process.env.BUSYCRAB_WATCHER) || 0;
/** The watcher does not restart a service that exits with this code, and exits too. */
const EXIT_STOPPED = 3;
const MAX_LOG = 1024 * 1024;

const log = (m: string): void => {
  const line = `${new Date().toLocaleString("sv-SE")} ${m}`;
  if (!WATCHER) return console.log(line);
  const file = join(rpcHome(), "daemon.log");
  if (existsSync(file) && statSync(file).size > MAX_LOG) writeFileSync(file, "");
  appendFileSync(file, `${line}\n`);
};

export class Observer {
  readonly sessions = new SessionReader();
  readonly app = new DesktopApp();
  readonly usage = new UsageScanner(join(claudeHome(), "projects"), join(rpcHome(), "usage-cache.json"));
  readonly parties = new Celebrations(join(rpcHome(), "celebrated.json"));

  observe(cfg: Config, now = Date.now()): { card: Card | null; open: boolean; model: string | null; sessions: LiveSession[] } {
    const start = this.app.startedAt(now);
    const snap = this.sessions.read(now, start);
    const usage = this.usage.summary(now);
    const open = start !== null || snap.firstStart !== null;
    const party = open && cfg.celebrate && !isHidden(cfg, now) ? this.parties.current(usage, now, cfg.celebrateSec * 1000) : null;
    return { card: decide(cfg, snap, usage, start, now, party), open, model: snap.sessions.find((s) => s.active)?.model ?? snap.lastModel, sessions: snap.sessions };
  }

  activity(cfg: Config, card: Card, now = Date.now()): DiscordActivity {
    return toActivity(cfg, card, this.usage.summary(now), now);
  }
}

/** Panel state while the service is not running, so the desktop app also works with Claude closed. */
export async function offlineState(): Promise<void> {
  mkdirSync(rpcHome(), { recursive: true });
  const cfg = loadConfig();
  const obs = new Observer();
  await obs.usage.scan();
  const panel = panelFor(cfg, { now: Date.now(), connected: false, user: null, card: null, usage: obs.usage.summary(), autostart: autostartEnabled() });
  // the service may have started during the scan; its state is the fresher one
  if (await contact()) return;
  writeFileSync(statePath(), JSON.stringify({ discord: false, error: null, activity: null, panel }, null, 2));
  writeStatsJson(cfg, obs.usage.history());
}

/** Applies a panel command to the settings file. False if the command is unknown. */
export function applyCommand(cmd: string): boolean {
  if (cmd === "autostart") setAutostart(!autostartEnabled());
  else {
    const patch = patchFor(cmd, loadConfig(), Date.now());
    if (!patch) return false;
    saveConfig(patch);
  }
  return true;
}

export async function runDaemon(): Promise<void> {
  mkdirSync(rpcHome(), { recursive: true });
  let stop = async (_code?: number): Promise<void> => process.exit(EXIT_STOPPED);
  let refresh = (): void => {};
  let stats = (): void => {};
  let statsJson = (): void => {};
  let party = (_kind: "record" | "streak"): void => {};
  const command = (cmd: string): void => {
    try {
      if (cmd === "stop" || cmd === "quit") return void stop(EXIT_STOPPED);
      const demo = cmd.match(/^demo:(record|streak)$/)?.[1];
      if (demo) party(demo as "record" | "streak");
      else if (cmd === "stats") return stats();
      else if (cmd === "app") return statsJson();
      else if (!applyCommand(cmd)) return;
      refresh();
    } catch (e) {
      log(`menu command: ${(e as Error).message}`);
    }
  };
  if (!(await acquire(command))) {
    log("already running");
    process.exitCode = 1;
    return;
  }

  const mtime = () => (existsSync(configPath()) ? statSync(configPath()).mtimeMs : 0);
  let cfg = loadConfig();
  let cfgAt = mtime();
  const obs = new Observer();
  const steady = new Steady();
  const newClient = () => new PresenceClient({ clientId: cfg.clientId, logger: { debug() {}, info: log, warn: log } });
  let discord = newClient();
  discord.start();

  const scan = () => void obs.usage.scan().catch((e) => log(`usage scan: ${e.message}`));
  scan();
  setInterval(scan, USAGE_MS);

  let shown = "";
  let state = "";
  let goneAt = 0;
  const tick = () => {
    const now = Date.now();
    try {
      if (mtime() !== cfgAt) {
        cfgAt = mtime();
        const old = cfg.clientId;
        cfg = loadConfig();
        steady.reset();
        log("settings reloaded");
        if (old !== cfg.clientId) {
          void discord.stop();
          discord = newClient();
          discord.start();
        }
      }
      let { card, open, model, sessions } = obs.observe(cfg, now);
      if (WATCHER && !alive(WATCHER)) return void stop(0);
      const hidden = isHidden(cfg, now);
      let act: DiscordActivity | null = null;
      if (card) {
        goneAt = 0;
        card = steady.pick(card, now);
        act = obs.activity(cfg, card, now);
      } else {
        goneAt ||= now;
        if (now - goneAt < CLOSE_GRACE_MS) return;
        const sure = process.platform !== "win32" || !!process.env.BUSYCRAB_IGNORE_DESKTOP || obs.app.checkedAt > goneAt;
        if (WATCHER && !open && sure) {
          log("Claude closed");
          return void stop(0);
        }
        steady.reset();
      }
      discord.set(hidden ? null : act);
      if ((card?.state ?? "none") !== shown) log(`→ ${(shown = card?.state ?? "none")}`);
      const { connected, applied } = discord.status();
      const panel = panelFor(cfg, { now, connected, user: discord.status().user?.username ?? null, card, usage: obs.usage.summary(now), autostart: autostartEnabled(), open, activity: act, sent: hidden ? null : applied, model, sessions });
      const s = JSON.stringify({ discord: connected, error: discord.status().lastError, activity: hidden ? null : act, panel }, null, 2);
      if (s !== state) writeFileSync(statePath(), (state = s));
    } catch (e) {
      log(`error: ${(e as Error).message}`);
    }
  };
  tick();
  const timer = setInterval(tick, TICK_MS);
  refresh = tick;
  statsJson = () => writeStatsJson(cfg, obs.usage.history());
  stats = () => {
    const file = writeStats(cfg, obs.usage.history());
    const [open, args] = process.platform === "win32" ? ["explorer.exe", [file]] : [process.platform === "darwin" ? "open" : "xdg-open", [file]];
    // BUSYCRAB_NO_OPEN: tests write the page without opening a browser
    if (!process.env.BUSYCRAB_NO_OPEN) spawn(open as string, args as string[], { detached: true, stdio: "ignore" }).unref();
  };
  party = (kind) => obs.parties.demo(kind, Date.now(), 60_000);

  let stopping = false;
  stop = async (code = 0) => {
    if (stopping) return;
    stopping = true;
    clearInterval(timer);
    await discord.stop();
    log("stopped");
    process.exit(code);
  };
  process.on("SIGINT", () => void stop(0));
  process.on("SIGTERM", () => void stop());
}
