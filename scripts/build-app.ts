// Builds the desktop app (needs Rust) and puts it where the tray icon looks for it.
import { execFileSync } from "node:child_process";
import { copyFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const dir = fileURLToPath(new URL("../app/", import.meta.url));
execFileSync("cargo", ["build", "--release", "--locked"], { cwd: dir, stdio: "inherit" });
copyFileSync(`${dir}target/release/busycrab-app.exe`, `${dir}busycrab-app.exe`);
console.log("built app/busycrab-app.exe");
