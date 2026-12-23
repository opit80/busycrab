// The watcher and the tray icon. Starts the service when Claude opens; the service ends by itself when Claude closes, and the icon hides.
// The panel is in Panel.cs and Panel.xaml; clicks go to the service through a pipe. Built by scripts/build-tray.ts
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.IO.Pipes;
using System.Runtime.InteropServices;
using System.Reflection;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using System.Web.Script.Serialization;
using System.Windows.Forms;

[assembly: AssemblyTitle("Busycrab")]
[assembly: AssemblyProduct("Busycrab")]

static class Program {
  [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
  [STAThread]
  static void Main(string[] args) {
    string home = Environment.GetEnvironmentVariable("BUSYCRAB_HOME");
    if (string.IsNullOrEmpty(home)) home = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile), ".busycrab");
    // same name as pipeName in src/control.ts
    string pipe = "busycrab-" + Regex.Replace(home, "[^A-Za-z0-9_]+", "-");
    bool first;
    Mutex only = new Mutex(true, "Local\\" + pipe, out first);
    // the Start menu shortcut passes --open: if the icon is already running, only the app opens
    if (args.Length > 0 && args[0] == "--open") Tray.OpenApp("");
    if (!first) return;
    SetProcessDPIAware();
    Application.EnableVisualStyles();
    Application.Run(new Tray(pipe, home));
    GC.KeepAlive(only);
  }
}

class Tray : ApplicationContext {
  readonly string pipe, statePath;
  readonly NotifyIcon icon = new NotifyIcon();
  Panel panel; // built on the first click; until then WPF is not loaded
  readonly System.Windows.Forms.Timer timer = new System.Windows.Forms.Timer();
  readonly ClaudeProbe claude = new ClaudeProbe();
  readonly Icon on, off;
  Process daemon;
  DateTime startedAt, nextStart;
  int failures;
  DateTime seen;
  Dictionary<string, object> state;

  public static readonly string AppPath = Path.GetFullPath(Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "..", "app", "busycrab-app.exe"));

  public static bool OpenApp(string args) {
    if (!File.Exists(AppPath)) return false;
    try { Process.Start(new ProcessStartInfo(AppPath, args) { UseShellExecute = false }).Dispose(); } catch (System.ComponentModel.Win32Exception) { return false; }
    return true;
  }

  /** Commands of the panel: those about the app stay here, the rest goes to the service. */
  void Act(string cmd) {
    if (cmd == "open") OpenApp("");
    else if (cmd != "stats" || !OpenApp("--page stats")) Send(cmd);
  }

  public Tray(string pipe, string home) {
    this.pipe = pipe;
    this.statePath = Path.Combine(home, "state.json");
    string dir = AppDomain.CurrentDomain.BaseDirectory;
    on = Load(Path.Combine(dir, "busycrab.ico"));
    off = Load(Path.Combine(dir, "off.ico"));
    icon.Icon = off;
    icon.Text = "Busycrab";
    icon.MouseUp += delegate(object s, MouseEventArgs e) {
      if (e.Button != MouseButtons.Left && e.Button != MouseButtons.Right) return;
      if (panel == null) panel = new Panel(dir, Act, Read);
      panel.Toggle(Cursor.Position);
    };
    icon.MouseDoubleClick += delegate(object s, MouseEventArgs e) {
      if (e.Button != MouseButtons.Left) return;
      if (panel != null) panel.Close();
      OpenApp("");
    };
    timer.Interval = 1500;
    timer.Tick += delegate { Watch(); };
    timer.Start();
    Watch();
  }

  void Watch() {
    if (daemon != null && daemon.HasExited) {
      int code = daemon.ExitCode;
      failures = code == 0 || DateTime.UtcNow - startedAt > TimeSpan.FromMinutes(2) ? 0 : failures + 1;
      nextStart = DateTime.UtcNow.AddSeconds(failures == 0 ? 0 : Math.Min(300, 5 * Math.Pow(2, failures)));
      daemon.Dispose();
      daemon = null;
      state = null;
      if (panel != null) panel.Close();
      icon.Visible = false;
      if (code == 3) { ExitThread(); return; } // stopped by the user
    }
    if (daemon == null) {
      if (DateTime.UtcNow >= nextStart && claude.IsOpen()) Start();
      return;
    }
    Refresh();
  }

  void Start() {
    string node = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles), "nodejs", "node.exe");
    string cli = Path.GetFullPath(Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "..", "src", "cli.ts"));
    ProcessStartInfo i = new ProcessStartInfo(File.Exists(node) ? node : "node.exe", "\"" + cli + "\" run");
    i.UseShellExecute = false;
    i.CreateNoWindow = true;
    i.EnvironmentVariables["BUSYCRAB_WATCHER"] = Process.GetCurrentProcess().Id.ToString();
    i.EnvironmentVariables["BUSYCRAB_LANG"] = System.Globalization.CultureInfo.CurrentUICulture.Name;
    startedAt = DateTime.UtcNow;
    try { daemon = Process.Start(i); }
    catch { failures++; nextStart = DateTime.UtcNow.AddMinutes(1); }
  }

  static Icon Load(string file) {
    return new Icon(file, SystemInformation.SmallIconSize);
  }

  /** The panel content the service wrote last; null if there is none yet. */
  Dictionary<string, object> Read() {
    try {
      DateTime m = File.GetLastWriteTimeUtc(statePath);
      if (m >= startedAt && (m != seen || state == null)) {
        state = (Dictionary<string, object>)new JavaScriptSerializer().Deserialize<Dictionary<string, object>>(File.ReadAllText(statePath, Encoding.UTF8))["panel"];
        seen = m;
      }
    } catch { /* the file may be half written; read on the next round */ }
    return state;
  }

  void Refresh() {
    if (Read() == null) return;
    string tip = "Busycrab\n" + (string)state["summary"];
    icon.Text = tip.Length > 63 ? tip.Substring(0, 62) + "…" : tip;
    icon.Icon = (bool)state["visible"] ? on : off;
    icon.Visible = (bool)state["icon"];
  }

  void Send(string cmd) {
    try {
      using (NamedPipeClientStream p = new NamedPipeClientStream(".", pipe, PipeDirection.InOut)) {
        p.Connect(2000);
        byte[] b = Encoding.UTF8.GetBytes(cmd);
        p.Write(b, 0, b.Length);
        p.Flush();
        p.WaitForPipeDrain();
      }
    } catch { }
  }

  protected override void Dispose(bool d) {
    if (d) icon.Dispose();
    base.Dispose(d);
  }
}

/** Is Claude open? The desktop app or a live Claude Code session. */
class ClaudeProbe {
  [DllImport("kernel32.dll")] static extern ulong GetTickCount64();
  readonly Dictionary<int, bool> desktop = new Dictionary<int, bool>();
  readonly bool ignoreDesktop = !string.IsNullOrEmpty(Environment.GetEnvironmentVariable("BUSYCRAB_IGNORE_DESKTOP"));
  readonly string sessions;

  public ClaudeProbe() {
    string dir = Environment.GetEnvironmentVariable("CLAUDE_CONFIG_DIR");
    if (string.IsNullOrEmpty(dir)) dir = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile), ".claude");
    sessions = Path.Combine(dir, "sessions");
  }

  public bool IsOpen() {
    return (!ignoreDesktop && Desktop()) || Session();
  }

  bool Desktop() {
    bool found = false;
    HashSet<int> live = new HashSet<int>();
    foreach (Process p in Process.GetProcessesByName("claude")) using (p) {
      live.Add(p.Id);
      bool yes;
      if (!desktop.TryGetValue(p.Id, out yes)) {
        try { yes = Regex.IsMatch(p.MainModule.FileName, @"\\WindowsApps\\Claude_|\\AnthropicClaude\\", RegexOptions.IgnoreCase); } catch { continue; }
        desktop[p.Id] = yes;
      }
      found |= yes;
    }
    foreach (int id in new List<int>(desktop.Keys)) if (!live.Contains(id)) desktop.Remove(id);
    return found;
  }

  bool Session() {
    if (!Directory.Exists(sessions)) return false;
    DateTime boot = DateTime.UtcNow.AddMilliseconds(-(double)GetTickCount64());
    foreach (string f in Directory.GetFiles(sessions, "*.json")) {
      int pid;
      if (!int.TryParse(Path.GetFileNameWithoutExtension(f), out pid) || File.GetLastWriteTimeUtc(f) < boot) continue;
      try { using (Process p = Process.GetProcessById(pid)) if (Regex.IsMatch(p.ProcessName, "^(claude|node|bun)$", RegexOptions.IgnoreCase)) return true; } catch { }
    }
    return false;
  }
}
