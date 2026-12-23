// Is the Claude desktop app open, and since when?
import { execFile } from "node:child_process";
import { alive } from "./sessions.ts";

const run = (cmd: string, args: string[]): Promise<string> =>
  new Promise((res) => execFile(cmd, args, { windowsHide: true, timeout: 15_000 }, (e, out) => res(e ? "" : String(out))));

const FIND = "Get-Process claude -ErrorAction Ignore | Where-Object { $_.Path -match 'WindowsApps\\\\Claude_|AnthropicClaude' } | Sort-Object StartTime | Select-Object -First 1 | ForEach-Object { \"$($_.Id) $(([DateTimeOffset]$_.StartTime).ToUnixTimeMilliseconds())\" }";

export class DesktopApp {
  #pid = 0;
  #startedAt = 0;
  #next = 0;
  #busy = false;
  /** Time of the last complete check; at least one must finish before the app counts as closed. */
  checkedAt = 0;

  /** When it was opened, or null. Free while it is open; while closed, one cheap process list every 15 seconds. */
  startedAt(now = Date.now()): number | null {
    if (this.#pid && alive(this.#pid)) return this.#startedAt;
    if (this.#pid) this.#next = 0;
    this.#pid = 0;
    if (process.platform === "win32" && !process.env.BUSYCRAB_IGNORE_DESKTOP && !this.#busy && now >= this.#next) void this.refresh(now);
    return null;
  }

  async refresh(now = Date.now()): Promise<void> {
    this.#busy = true;
    try {
      this.#next = now + 15_000;
      if (!/claude\.exe/i.test(await run("tasklist.exe", ["/FI", "IMAGENAME eq Claude.exe", "/FO", "CSV", "/NH"]))) return;
      const m = (await run("powershell.exe", ["-NoProfile", "-NonInteractive", "-Command", FIND])).match(/(\d+) (\d+)/);
      if (m) {
        this.#pid = Number(m[1]);
        this.#startedAt = Number(m[2]);
      } else this.#next = now + 60_000; // only the CLI is running
    } finally {
      this.checkedAt = Date.now();
      this.#busy = false;
    }
  }
}
