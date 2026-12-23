#!/usr/bin/env node
import { readFileSync } from "node:fs";
import { contact } from "./control.ts";
import { diagnose, doctor } from "./doctor.ts";
import { applyCommand, offlineState, runDaemon, statePath } from "./daemon.ts";
import { setup, startTray, stopAll, trayRunning, uninstall } from "./setup.ts";

const [cmd = "status", arg] = process.argv.slice(2);

if (cmd === "run") await runDaemon();
else if (cmd === "status") {
  const pid = await contact();
  console.log(pid ? `running (pid ${pid})` : trayRunning() ? "waiting: starts when Claude opens" : "not running");
  if (pid) console.log(readFileSync(statePath(), "utf8"));
} else if (cmd === "start") {
  console.log(startTray() ? "started" : "the tray app is not built yet: npm run setup");
} else if (cmd === "stop") {
  console.log((await stopAll()) ? "stopped" : "not running");
} else if (cmd === "setup" || cmd === "uninstall") {
  try {
    await (cmd === "setup" ? setup() : uninstall());
  } catch (e) {
    console.error(`${cmd} failed: ${(e as Error).message}`);
    process.exitCode = 1;
  }
} else if (cmd === "stats") {
  console.log((await contact("stats")) ? "opened the statistics page" : "not running");
} else if (cmd === "send" && arg) {
  // used by the desktop app: through the service if it runs, else straight to the settings file
  if (!(await contact(arg)) && (arg === "app" || applyCommand(arg))) await offlineState();
} else if (cmd === "doctor") {
  if (arg === "--json") console.log(JSON.stringify(await diagnose(true)));
  else process.exitCode = (await doctor()) ? 0 : 1;
} else if (cmd === "demo" && (arg === "record" || arg === "streak")) {
  console.log((await contact(`demo:${arg}`)) ? "showing the celebration for 1 minute" : "not running");
} else {
  console.log("usage: node src/cli.ts setup | uninstall | status | start | stop | stats | doctor | demo record | demo streak | run");
  process.exitCode = 1;
}
