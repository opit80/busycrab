// "Why is my card not showing?" Checks the usual reasons and says what to do about each.
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { connect } from "node:net";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { artUrl } from "./card.ts";
import { claudeHome } from "./claude/sessions.ts";
import { type Config, configPath, DEFAULTS, loadConfig } from "./config.ts";
import { contact } from "./control.ts";
import { DOCTOR } from "./doctor-text.ts";
import { fill, resolveLang } from "./i18n.ts";
import { statePath } from "./daemon.ts";
import { autostartEnabled, isHidden } from "./menu.ts";

export interface Check {
  ok: boolean | null;
  name: string;
  fix?: string;
}

const MIN_NODE = [22, 18] as const;
const EXE = "busycrab.exe";
const windows = process.platform === "win32";

const running = (exe: string): boolean => windows && execFileSync("tasklist.exe", ["/FI", `IMAGENAME eq ${exe}`, "/FO", "CSV", "/NH"], { encoding: "utf8" }).toLowerCase().includes(exe.toLowerCase());

/** Discord listens on discord-ipc-0 to 9. */
async function discordPipe(): Promise<boolean> {
  const base = windows ? "\\\\?\\pipe\\" : `${process.env.XDG_RUNTIME_DIR ?? process.env.TMPDIR ?? "/tmp"}/`;
  const tries = Array.from({ length: 10 }, (_, i) => new Promise<boolean>((done) => {
    const s = connect(`${base}discord-ipc-${i}`);
    const end = (v: boolean) => (s.destroy(), done(v));
    s.once("connect", () => end(true)).once("error", () => end(false));
    setTimeout(() => end(false), 1500).unref();
  }));
  return (await Promise.all(tries)).some(Boolean);
}

/** The desktop app shows these in the panel language; the command line stays in English. */
export async function diagnose(localized = false): Promise<Check[]> {
  const out: Check[] = [];
  const add = (ok: boolean | null, name: string, fix?: string) => out.push(ok ? { ok, name } : { ok, name, fix });
  let cfg: Config = DEFAULTS;
  let broken = "";
  try {
    if (existsSync(configPath())) JSON.parse(readFileSync(configPath(), "utf8"));
    cfg = loadConfig();
  } catch (e) {
    broken = (e as Error).message;
  }
  const t = DOCTOR[localized ? resolveLang(cfg.lang) : "en"];

  const [major = 0, minor = 0] = process.versions.node.split(".").map(Number);
  add(major > MIN_NODE[0] || (major === MIN_NODE[0] && minor >= MIN_NODE[1]), `Node.js ${process.versions.node}`, fill(t.nodeFix, { v: MIN_NODE.join(".") }));
  add(!broken, broken ? t.settingsBad : t.settings, fill(t.settingsFix, { file: configPath(), why: broken }));

  if (windows) {
    const built = existsSync(fileURLToPath(new URL(`../tray/${EXE}`, import.meta.url)));
    add(built, t.built, t.builtFix);
    if (built) add(running(EXE), t.tray, t.trayFix);
    add(autostartEnabled() || null, t.autostart, t.autostartFix);
  }

  const sessions = join(claudeHome(), "sessions");
  add(existsSync(sessions) && readdirSync(sessions).length > 0, t.claude, t.claudeFix);

  const url = artUrl(cfg, "badge");
  const [pid, pipe, res] = await Promise.all([contact(), discordPipe(), fetch(url, { method: "HEAD", signal: AbortSignal.timeout(6000) }).catch(() => null)]);
  add(pid ? true : null, t.service, t.serviceFix);
  add(pipe, t.discord, t.discordFix);
  if (pid && pipe) {
    const s = JSON.parse(readFileSync(statePath(), "utf8")) as { discord: boolean; error: string | null };
    add(s.discord, t.connected, s.error ?? t.connectedFix);
  }
  add(!isHidden(cfg, Date.now()) || null, t.shown, t.shownFix);
  add(!!res?.ok, t.pictures, fill(t.picturesFix, { url }));
  add(null, t.privacy, t.privacyFix);
  return out;
}

export async function doctor(): Promise<boolean> {
  const checks = await diagnose();
  for (const c of checks) {
    console.log(`${c.ok ? "ok  " : c.ok === null ? "note" : "FAIL"}  ${c.name}`);
    if (c.fix) console.log(`      ${c.fix}`);
  }
  const bad = checks.filter((c) => c.ok === false).length;
  console.log(bad ? `\n${bad} problem${bad > 1 ? "s" : ""} found.` : "\nNo problems found.");
  return bad === 0;
}
