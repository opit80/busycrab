// Builds tray/busycrab.exe with the C# compiler that is part of Windows.
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const dir = fileURLToPath(new URL("../tray/", import.meta.url));
const csc = `${process.env.WINDIR}\\Microsoft.NET\\Framework64\\v4.0.30319\\csc.exe`;
const wpf = `${process.env.WINDIR}\\Microsoft.NET\\Framework64\\v4.0.30319\\WPF`;
execFileSync(csc, ["/nologo", "/target:winexe", "/optimize", "/utf8output", "/codepage:65001", `/out:${dir}busycrab.exe`, `/win32icon:${dir}busycrab.ico`, "/r:System.Web.Extensions.dll", "/r:System.Windows.Forms.dll", "/r:System.Drawing.dll", ...["PresentationFramework", "PresentationCore", "WindowsBase", "WindowsFormsIntegration"].map((n) => `/r:${wpf}\\${n}.dll`), "/r:System.Xaml.dll", `${dir}Tray.cs`, `${dir}Panel.cs`], { stdio: "inherit", windowsHide: true });
console.log("built tray/busycrab.exe");
