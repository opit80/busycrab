// Single-instance lock and command channel. The lock dies with the process, so a crash leaves nothing behind.
import { connect, createServer } from "node:net";
import { join } from "node:path";
import { rpcHome } from "./config.ts";

export const pipeName = (): string => `busycrab-${rpcHome().replace(/[^\w]+/g, "-")}`;
const address = (): string => (process.platform === "win32" ? `\\\\.\\pipe\\${pipeName()}` : join(rpcHome(), "control.sock"));

/** Takes the lock; false if another copy is running. */
export function acquire(onCommand: (cmd: string) => void): Promise<boolean> {
  return new Promise((resolve, reject) => {
    const server = createServer((s) => {
      s.on("error", () => {});
      s.on("data", (d) => onCommand(String(d).trim()));
      s.write(String(process.pid));
    });
    server.once("error", (e: NodeJS.ErrnoException) => (e.code === "EADDRINUSE" ? resolve(false) : reject(e)));
    server.listen(address(), () => resolve(true));
  });
}

/** Process id of the running service; passes the command on if there is one. */
export function contact(command?: string): Promise<number | null> {
  return new Promise((resolve) => {
    let pid: number | null = null;
    const s = connect(address());
    s.setTimeout(5000, () => s.destroy());
    s.on("error", () => {});
    s.on("close", () => resolve(pid));
    s.on("data", (d) => {
      pid = Number(d);
      if (command === "stop") s.write(command); // the connection closes when the service does
      else if (command) s.end(command);
      else s.destroy();
    });
  });
}
