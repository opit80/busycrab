// Installs this folder as the running copy on Windows, and takes it back.
import { execFileSync, spawn } from "node:child_process";
import { createWriteStream, existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Readable } from "node:stream";
import { pipeline } from "node:stream/promises";
import { fileURLToPath } from "node:url";
import { rpcHome } from "./config.ts";
import { contact } from "./control.ts";
import { autostartEnabled, setAutostart, startupFile } from "./menu.ts";

const ART = "https://codeload.github.com/opit80/claude-rpc-art/tar.gz/refs/heads/main";
const root = fileURLToPath(new URL("../", import.meta.url));
const TRAY = join(root, "tray", "busycrab.exe");
const APP = join(root, "app", "busycrab-app.exe");
const shortcut = (): string => join(process.env.APPDATA ?? "", "Microsoft/Windows/Start Menu/Programs/Busycrab.lnk");
const powershell = (script: string, env: NodeJS.ProcessEnv = {}): string => execFileSync("powershell.exe", ["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", script], { encoding: "utf8", env: { ...process.env, ...env }, windowsHide: true }).trim();

/** The folder that starts with Windows; another one than this after an update to a new folder. */
function installedRoot(): string | null {
  if (!autostartEnabled()) return null;
  return readFileSync(startupFile(), "utf16le").match(/"""(.+)[\\/]tray[\\/]busycrab\.exe"""/)?.[1] ?? null;
}

/** Ids of the running tray and app processes of this folder and of the installed one. Other copies are left alone. */
function processes(names: string): string[] {
  const folders = [root, installedRoot()].filter((x) => x !== null).map((x) => x.replace(/[\\/]+$/, ""));
  return powershell(`$f = $env:BUSYCRAB_FOLDERS -split '\\|'; Get-Process ${names} -ErrorAction SilentlyContinue | Where-Object { $p = $_.Path; $p -and ($f | Where-Object { $p.StartsWith($_ + '\\', 'OrdinalIgnoreCase') }) } | ForEach-Object Id; exit 0`, { BUSYCRAB_FOLDERS: folders.join("|") }).split(/\s+/).filter(Boolean);
}

export const trayRunning = (): boolean => process.platform === "win32" && processes("busycrab").length > 0;

/** Stops the service and the tray icon. False if neither was running. */
export async function stopAll(withApp = false): Promise<boolean> {
  const pid = await contact("stop");
  if (pid) await new Promise((r) => setTimeout(r, 2500));
  if (process.platform !== "win32") return pid !== null;
  // while Claude is closed only the watcher runs
  const left = processes(withApp ? "busycrab,busycrab-app" : "busycrab");
  for (const id of left) {
    try {
      execFileSync("taskkill.exe", ["/F", "/PID", id], { stdio: "ignore" });
    } catch {
      /* it ended by itself in the meantime */
    }
  }
  return pid !== null || left.length > 0;
}

export function startTray(...args: string[]): boolean {
  if (!existsSync(TRAY)) return false;
  spawn(TRAY, args, { detached: true, stdio: "ignore" }).unref();
  return true;
}

/** The animations are too large for this repository, so they live in their own. */
async function fetchArt(): Promise<void> {
  const art = join(root, "art");
  if (existsSync(join(art, "badge.png"))) return;
  console.log("Downloading the animations (about 150 MB) ...");
  const res = await fetch(ART);
  if (!res.ok || !res.body) throw new Error(`the animations could not be downloaded (HTTP ${res.status})`);
  const temp = mkdtempSync(join(tmpdir(), "busycrab-"));
  try {
    const file = join(temp, "art.tar.gz");
    await pipeline(Readable.fromWeb(res.body as Parameters<typeof Readable.fromWeb>[0]), createWriteStream(file));
    // unpacked next to its place and renamed at the end, so an interrupted setup leaves no half folder
    const part = `${art}.part`;
    rmSync(part, { recursive: true, force: true });
    mkdirSync(part);
    execFileSync(join(process.env.SystemRoot ?? "C:\\Windows", "System32", "tar.exe"), ["-xzf", file, "--strip-components=1", "-C", part]);
    rmSync(art, { recursive: true, force: true });
    renameSync(part, art);
  } finally {
    rmSync(temp, { recursive: true, force: true });
  }
}

export async function setup(): Promise<void> {
  if (process.platform !== "win32") {
    console.log("The tray icon and the desktop app are for Windows. Here only the card itself runs: npm start");
    return;
  }
  await fetchArt();
  if (!existsSync(TRAY)) execFileSync(process.execPath, [join(root, "scripts", "build-tray.ts")], { stdio: "inherit" });
  await stopAll(true);
  setAutostart(true);
  powershell(`& $env:BUSYCRAB_SCRIPT | Out-Null`, { BUSYCRAB_SCRIPT: join(root, "scripts", "shortcut.ps1") });
  startTray("--open");
  console.log("Busycrab is installed. It starts with Windows and waits for Claude.");
  if (!existsSync(APP)) console.log("The desktop app is not in this folder. Build it with: npm run app (needs Rust)");
  console.log(`Keep this folder: ${root}`);
}

export async function uninstall(): Promise<void> {
  await stopAll(true);
  if (process.platform === "win32") {
    if (autostartEnabled()) setAutostart(false);
    rmSync(shortcut(), { force: true });
  }
  console.log("Busycrab is stopped and no longer starts with Windows.");
  console.log(`To remove everything, delete these folders:\n  ${root}\n  ${rpcHome()}  (your settings)`);
}
