// The panel that opens from the tray icon. Panel.xaml has the look; the content is the panel field of the service's state.json.
using System;
using System.Collections;
using System.Collections.Generic;
using System.IO;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Documents;
using System.Windows.Forms.Integration;
using System.Windows.Input;
using System.Windows.Markup;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Media.Imaging;
using System.Windows.Threading;

class Panel {
  readonly string dir;
  readonly Action<string> send;
  readonly Func<Dictionary<string, object>> read;
  readonly DispatcherTimer clock = new DispatcherTimer();
  readonly DispatcherTimer frames = new DispatcherTimer();
  readonly Dictionary<string, ToggleButton> rows = new Dictionary<string, ToggleButton>();
  readonly Dictionary<string, TextBox> fields = new Dictionary<string, TextBox>();
  public readonly Window Win;
  Dictionary<string, object> data;
  List<BitmapSource> film = new List<BitmapSource>();
  int frame;
  string artShown = "", layout = "";
  bool open, expanded;
  DateTime closedAt, holdUntil;
  double start;

  public Panel(string dir, Action<string> send, Func<Dictionary<string, object>> read) {
    this.dir = dir;
    this.send = send;
    this.read = read;
    using (FileStream f = File.OpenRead(Path.Combine(dir, "Panel.xaml"))) Win = (Window)XamlReader.Load(f);
    ElementHost.EnableModelessKeyboardInterop(Win);
    Win.Deactivated += delegate { Close(); };
    Win.PreviewKeyDown += delegate(object s, KeyEventArgs e) { if (e.Key == Key.Escape) Close(); };
    Win.Closing += delegate(object s, System.ComponentModel.CancelEventArgs e) { e.Cancel = true; Close(); };
    rows["show"] = Get<ToggleButton>("ShowCard");
    rows["show"].Click += delegate { Command("show"); };
    Get<Button>("Snooze").Click += delegate { Command("snooze"); };
    Get<Button>("Quit").Click += delegate { Close(); send("stop"); };
    Get<Button>("OpenApp").Click += delegate { send("open"); Close(); };
    Get<Button>("StatsButton").Click += delegate { send("stats"); Close(); };
    Get<Button>("Lang").Click += delegate { Open("Langs"); };
    Get<Button>("Settings").Click += delegate { Open("Groups"); };
    clock.Interval = TimeSpan.FromMilliseconds(500);
    clock.Tick += delegate { Refresh(); };
    frames.Tick += delegate { Next(); };
  }

  [StructLayout(LayoutKind.Sequential)] struct RECT { public int Left, Top, Right, Bottom; }
  [DllImport("user32.dll")] static extern IntPtr FindWindow(string cls, string name);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);

  /** The lower edge for the panel. An auto-hidden taskbar is not part of the work area, so its height is left free here. */
  static int Floor(System.Windows.Forms.Screen s) {
    RECT t;
    if (s.WorkingArea.Bottom < s.Bounds.Bottom || !GetWindowRect(FindWindow("Shell_TrayWnd", null), out t)) return s.WorkingArea.Bottom;
    bool bottom = t.Right - t.Left > t.Bottom - t.Top && t.Bottom >= s.Bounds.Bottom;
    return bottom ? s.Bounds.Bottom - (t.Bottom - t.Top) : s.WorkingArea.Bottom;
  }

  T Get<T>(string name) where T : class { return (T)Win.FindName(name); }
  static bool Motion { get { return SystemParameters.ClientAreaAnimation; } }
  static Brush Hex(string c) { return (Brush)new BrushConverter().ConvertFromString(c); }

  /** A clicked button changes at once; the old state is not written back until the service answers. */
  void Command(string id) {
    holdUntil = DateTime.UtcNow.AddMilliseconds(400);
    send(id);
  }

  public void Toggle(System.Drawing.Point cursor) {
    // a second click on the icon first closes the panel because it loses the focus; do not open it again at once
    if (open || DateTime.UtcNow - closedAt < TimeSpan.FromMilliseconds(300)) { Close(); return; }
    data = read();
    if (data == null) return;
    open = true;
    Page("Groups");
    Expand(false, false);
    Refresh();
    System.Windows.Forms.Screen screen = System.Windows.Forms.Screen.FromPoint(cursor);
    System.Drawing.Rectangle a = screen.WorkingArea;
    int floor = Floor(screen);
    double k = 96.0 / System.Drawing.Graphics.FromHwnd(IntPtr.Zero).DpiX;
    Win.Height = Math.Min(860, (floor - a.Top) * k);
    Win.Left = Math.Max(a.Left * k, Math.Min(cursor.X * k - Win.Width / 2, a.Right * k - Win.Width + 4));
    Win.Top = floor * k - Win.Height + 4;
    Win.Opacity = Motion ? 0 : 1;
    Win.Show();
    Win.Activate();
    if (Motion) {
      Win.BeginAnimation(UIElement.OpacityProperty, new DoubleAnimation(0, 1, Ms(110)));
      Get<TranslateTransform>("Slide").BeginAnimation(TranslateTransform.YProperty, Ease(14, 0, 200));
    }
    clock.Start();
  }

  public void Close() {
    if (!open) return;
    foreach (KeyValuePair<string, TextBox> f in fields) if (f.Value.IsKeyboardFocused) Commit(f.Key);
    open = false;
    Pulse(false);
    closedAt = DateTime.UtcNow;
    clock.Stop();
    frames.Stop();
    film.Clear();
    artShown = "";
    Win.BeginAnimation(UIElement.OpacityProperty, null);
    Win.Hide();
  }

  static Duration Ms(int ms) { return new Duration(TimeSpan.FromMilliseconds(ms)); }
  static DoubleAnimation Ease(double from, double to, int ms) {
    DoubleAnimation a = new DoubleAnimation(from, to, Ms(ms));
    a.EasingFunction = new CubicEase { EasingMode = EasingMode.EaseOut };
    return a;
  }

  string page = "Groups";

  /** Settings and languages share one drawer; pressing the open one again closes it. */
  public void Open(string next) {
    bool on = !expanded || (page != next && !(page == "Edit" && next == "Groups"));
    Page(next);
    Expand(on, true);
  }

  void Page(string next) {
    page = next;
    foreach (string p in new string[] { "Groups", "Langs", "Edit" }) Get<StackPanel>(p).Visibility = p == next ? Visibility.Visible : Visibility.Collapsed;
    Get<ScrollViewer>("Scroll").ScrollToTop();
  }

  public void Expand(bool on, bool animate) {
    expanded = on;
    Border drawer = Get<Border>("Drawer");
    StackPanel g = Get<StackPanel>(page);
    g.Measure(new Size(294, double.PositiveInfinity));
    // on a small screen the part that does not fit scrolls
    double rest = Get<Border>("Root").ActualHeight - drawer.ActualHeight;
    double room = rest > 0 ? Win.Height - 32 - rest : double.PositiveInfinity;
    double to = on ? Math.Min(g.DesiredSize.Height, room) : 0, from = double.IsNaN(drawer.Height) ? 0 : drawer.Height;
    g.IsEnabled = on; // Tab must not enter it while it is closed
    drawer.BeginAnimation(FrameworkElement.HeightProperty, null);
    drawer.Height = to;
    RotateTransform c = Get<RotateTransform>("Chevron");
    c.BeginAnimation(RotateTransform.AngleProperty, null);
    double was = c.Angle, angle = on && page != "Langs" ? 0 : 180;
    c.Angle = angle;
    if (!animate || !Motion) return;
    drawer.BeginAnimation(FrameworkElement.HeightProperty, Ease(from, to, 220));
    c.BeginAnimation(RotateTransform.AngleProperty, Ease(was, angle, 220));
  }

  public void Refresh() {
    Dictionary<string, object> d = read();
    if (d != null && DateTime.UtcNow >= holdUntil) { data = d; Fill(); }
    if (start > 0) {
      TimeSpan e = DateTime.UtcNow - new DateTime(1970, 1, 1, 0, 0, 0, DateTimeKind.Utc).AddMilliseconds(start);
      Get<TextBlock>("Timer").Text = string.Format("{0}:{1:00}:{2:00}", (int)e.TotalHours, e.Minutes, e.Seconds);
    }
  }

  void Fill() {
    bool visible = (bool)data["visible"];
    // no scene while Claude is closed: the name of the card
    Get<TextBlock>("Details").Text = (string)data["details"] != "" ? (string)data["details"] : (string)data["title"];
    Get<TextBlock>("Line").Text = (string)data["line"];
    string st = (string)data["state"];
    Dictionary<string, object> snooze = Dict("snooze");
    bool napping = (bool)snooze["checked"];
    Get<TextBlock>("Status").Text = (string)(napping ? data["note"] : data["status"]);
    rows["show"].ToolTip = napping ? data["status"] : data["note"];
    Pulse(st == "live");
    Get<System.Windows.Shapes.Ellipse>("Dot").Fill = Hex(st == "live" ? "#6CC08B" : st == "waiting" ? "#E3B341" : "#8A8880");
    Get<StackPanel>("Card").Opacity = visible ? 1 : 0.5;
    start = Convert.ToDouble(data["start"]);
    Get<TextBlock>("Timer").Visibility = start > 0 ? Visibility.Visible : Visibility.Collapsed;

    Dictionary<string, object> p = Dict("progress");
    Border rail = Get<Border>("Rail");
    rail.Visibility = p == null ? Visibility.Collapsed : Visibility.Visible;
    if (p != null) {
      rail.ToolTip = p["label"];
      Win.UpdateLayout();
      Get<Border>("Fill").Width = rail.ActualWidth * Convert.ToDouble(p["done"]) / Convert.ToDouble(p["total"]);
    }

    Dictionary<string, object> show = Dict("show");
    rows["show"].IsChecked = (bool)show["checked"];
    AutomationProperties.SetName(rows["show"], (string)show["label"] + ", " + (string)data["status"]);
    Get<Button>("Snooze").ToolTip = snooze["label"];
    AutomationProperties.SetName(Get<Button>("Snooze"), (string)snooze["label"]);
    // moon: hide for a while · eye: show now
    Get<System.Windows.Shapes.Path>("SnoozeIcon").Data = Geometry.Parse(napping ? "M1,8 C4,3 12,3 15,8 C12,13 4,13 1,8 Z M8,5.8 A2.2,2.2 0 1 1 7.99,5.8 Z" : "M13.5,9.5 A6,6 0 1 1 6.5,2.5 A4.8,4.8 0 0 0 13.5,9.5 Z");
    Get<TextBlock>("SettingsText").Text = (string)Dict("text")["settings"];
    Get<Button>("Quit").Content = Dict("text")["quit"];
    Dictionary<string, object> langs = Dict("languages");
    Get<TextBlock>("LangText").Text = (string)langs["label"];
    Get<Button>("Lang").ToolTip = langs["title"];
    AutomationProperties.SetName(Get<Button>("Lang"), (string)langs["title"] + ", " + (string)langs["label"]);

    UniformGrid stats = Get<UniformGrid>("Stats");
    stats.Children.Clear();
    foreach (object o in (ArrayList)data["stats"]) {
      Dictionary<string, object> s = (Dictionary<string, object>)o;
      StackPanel c = new StackPanel { Margin = new Thickness(10, 0, 0, 0), VerticalAlignment = VerticalAlignment.Center };
      c.Children.Add(new TextBlock { Text = (string)s["value"], FontSize = 14, FontWeight = FontWeights.SemiBold, TextTrimming = TextTrimming.CharacterEllipsis });
      c.Children.Add(new TextBlock { Text = (string)s["label"], FontSize = 12, Foreground = Hex("#A8A59B") });
      stats.Children.Add(c);
    }

    Button app = Get<Button>("OpenApp");
    app.Visibility = File.Exists(Tray.AppPath) ? Visibility.Visible : Visibility.Collapsed;
    app.ToolTip = Dict("text")["open"];
    AutomationProperties.SetName(app, (string)Dict("text")["open"]);
    Get<Button>("StatsButton").ToolTip = Dict("text")["stats"];
    AutomationProperties.SetName(Get<Button>("StatsButton"), (string)Dict("text")["stats"]);

    // rebuild the rows only when the language changes, or the focus and the transitions break
    string chosen = "";
    foreach (string k in new string[] { "card", "panel" }) foreach (Dictionary<string, object> l in (ArrayList)langs[k]) if ((bool)l["checked"]) chosen += (string)l["id"];
    if (layout != (string)data["lang"] + chosen) {
      layout = (string)data["lang"] + chosen;
      Languages();
      Settings();
      Editor();
      if (expanded) Expand(true, false);
    }
    foreach (string k in new string[] { "chips", "tone", "look" }) foreach (Dictionary<string, object> x in (ArrayList)Dict(k)["items"]) Row(x);
    foreach (Dictionary<string, object> x in (ArrayList)data["switches"]) Row(x);
    foreach (Dictionary<string, object> g in (ArrayList)Dict("editor")["groups"]) foreach (Dictionary<string, object> f in (ArrayList)g["fields"]) {
      TextBox b = fields[(string)f["id"]];
      b.Tag = f["hint"];
      if (!b.IsKeyboardFocused && b.Text != (string)f["value"]) b.Text = (string)f["value"];
    }
    ShowArt((string)data["art"]);
  }

  bool pulsing;

  /** The ring that slowly spreads from the status dot while the card is live; runs only while the panel is open. */
  void Pulse(bool on) {
    on &= open && Motion;
    if (on == pulsing) return;
    pulsing = on;
    ScaleTransform s = Get<ScaleTransform>("PulseScale");
    DoubleAnimation grow = null, fade = null;
    if (on) {
      grow = Ease(1, 2.4, 2000); fade = Ease(0.55, 0, 2000);
      grow.RepeatBehavior = fade.RepeatBehavior = RepeatBehavior.Forever;
      Timeline.SetDesiredFrameRate(grow, 30); Timeline.SetDesiredFrameRate(fade, 30);
    }
    s.BeginAnimation(ScaleTransform.ScaleXProperty, grow);
    s.BeginAnimation(ScaleTransform.ScaleYProperty, grow);
    Get<System.Windows.Shapes.Ellipse>("Pulse").BeginAnimation(UIElement.OpacityProperty, fade);
  }

  static TextBlock Heading(string text) {
    return new TextBlock { Text = text, FontSize = 12, Foreground = Hex("#A8A59B"), Margin = new Thickness(6, 12, 0, 7) };
  }

  /** A row that leads forward or back: "Edit card ›", "‹ Edit card". */
  Button Link(string text, bool back, string page) {
    DockPanel d = new DockPanel { LastChildFill = false };
    System.Windows.Shapes.Path arrow = new System.Windows.Shapes.Path { Data = Geometry.Parse(back ? "M4,0 L0,4 L4,8" : "M0,0 L4,4 L0,8"), Stroke = Hex("#A8A59B"), StrokeThickness = 1.6, VerticalAlignment = VerticalAlignment.Center, Margin = back ? new Thickness(0, 0, 9, 0) : new Thickness(0) };
    DockPanel.SetDock(arrow, back ? Dock.Left : Dock.Right);
    d.Children.Add(arrow);
    d.Children.Add(new TextBlock { Text = text });
    Button b = new Button { Style = (Style)Win.FindResource("Soft"), Background = Brushes.Transparent, Content = d, HorizontalContentAlignment = HorizontalAlignment.Stretch, Padding = new Thickness(6, 0, 8, 0) };
    AutomationProperties.SetName(b, text);
    b.Click += delegate { Page(page); Expand(true, true); };
    return b;
  }

  void Settings() {
    StackPanel host = Get<StackPanel>("Groups");
    host.Children.Clear();
    host.Children.Add(new Border { Height = 6 });
    host.Children.Add(Link((string)Dict("editor")["title"], false, "Edit"));
    foreach (string k in new string[] { "chips", "tone", "look" }) {
      host.Children.Add(Heading((string)Dict(k)["title"]));
      WrapPanel wrap = new WrapPanel { Margin = new Thickness(6, 0, 0, 0) };
      foreach (Dictionary<string, object> x in (ArrayList)Dict(k)["items"]) wrap.Children.Add(Switch((string)x["id"], "Chip"));
      host.Children.Add(wrap);
    }
    host.Children.Add(new Border { Height = 6 });
    foreach (Dictionary<string, object> x in (ArrayList)data["switches"]) {
      ToggleButton b = Switch((string)x["id"], "Row");
      b.Margin = new Thickness(-4, 0, -4, 0);
      host.Children.Add(b);
    }
  }

  ToggleButton Switch(string id, string style) {
    ToggleButton b = new ToggleButton { Style = (Style)Win.FindResource(style) };
    b.Click += delegate { Command(id); };
    rows[id] = b;
    return b;
  }

  /** The texts of the card: an empty field uses the built-in text. */
  void Editor() {
    Dictionary<string, object> e = Dict("editor");
    StackPanel host = Get<StackPanel>("Edit");
    host.Children.Clear();
    fields.Clear();
    Grid head = new Grid { Margin = new Thickness(0, 6, 0, 6) };
    head.Children.Add(Link((string)e["title"], true, "Groups"));
    Button reset = new Button { Style = (Style)Win.FindResource("Soft"), Background = Brushes.Transparent, Foreground = Hex("#E8A088"), Content = e["reset"], HorizontalAlignment = HorizontalAlignment.Right, Padding = new Thickness(8, 0, 8, 0) };
    reset.Click += delegate { Command("text-reset"); };
    head.Children.Add(reset);
    host.Children.Add(head);
    foreach (Dictionary<string, object> g in (ArrayList)e["groups"]) {
      if ((string)g["title"] != "") host.Children.Add(Heading((string)g["title"]));
      foreach (Dictionary<string, object> f in (ArrayList)g["fields"]) {
        string id = (string)f["id"];
        Grid row = new Grid { Margin = new Thickness(6, 0, 0, 5) };
        row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(112) });
        row.ColumnDefinitions.Add(new ColumnDefinition());
        row.Children.Add(new TextBlock { Text = (string)f["label"], ToolTip = f["label"], FontSize = 12.5, Foreground = Hex("#C9C6BC"), VerticalAlignment = VerticalAlignment.Center, TextTrimming = TextTrimming.CharacterEllipsis, Margin = new Thickness(0, 0, 8, 0) });
        TextBox box = new TextBox { Style = (Style)Win.FindResource("Field") };
        AutomationProperties.SetName(box, (string)f["label"]);
        box.LostKeyboardFocus += delegate { if (open) Commit(id); };
        box.PreviewKeyDown += delegate(object s, KeyEventArgs k) { if (k.Key == Key.Enter) Commit(id); };
        Grid.SetColumn(box, 1);
        row.Children.Add(box);
        host.Children.Add(row);
        fields[id] = box;
      }
    }
  }

  void Commit(string id) {
    foreach (Dictionary<string, object> g in (ArrayList)Dict("editor")["groups"]) foreach (Dictionary<string, object> f in (ArrayList)g["fields"]) {
      if ((string)f["id"] != id || (string)f["value"] == fields[id].Text.Trim()) continue;
      f["value"] = fields[id].Text.Trim();
      Command("text:" + id + "=" + fields[id].Text.Trim());
    }
  }

  /** The card and the panel each have their own language. */
  string target = "card";

  void Languages() {
    Dictionary<string, object> langs = Dict("languages");
    StackPanel host = Get<StackPanel>("Langs");
    host.Children.Clear();
    DockPanel head = new DockPanel { LastChildFill = false, Margin = new Thickness(0, 8, 2, 4) };
    head.Children.Add(new TextBlock { Text = (string)langs["title"], FontSize = 12, FontWeight = FontWeights.SemiBold, Foreground = Hex("#A8A59B"), Margin = new Thickness(10, 0, 0, 0), VerticalAlignment = VerticalAlignment.Center });
    StackPanel tabs = new StackPanel { Orientation = Orientation.Horizontal };
    foreach (string k in new string[] { "card", "panel" }) {
      string key = k;
      Button tab = new Button { Style = (Style)Win.FindResource("Soft"), Content = k == "card" ? "Discord" : "Panel", Height = 28, Padding = new Thickness(12, 0, 12, 0), Background = Hex(k == target ? "#2EFFFFFF" : "#00FFFFFF") };
      if (k == target) AutomationProperties.SetItemStatus(tab, "✓");
      tab.Click += delegate { target = key; Languages(); };
      tabs.Children.Add(tab);
    }
    Border frame = new Border { CornerRadius = new CornerRadius(8), Background = Hex("#0CFFFFFF"), Child = tabs };
    DockPanel.SetDock(frame, Dock.Right);
    head.Children.Add(frame);
    host.Children.Add(head);
    UniformGrid grid = new UniformGrid { Columns = 2 };
    foreach (Dictionary<string, object> l in (ArrayList)langs[target]) {
      string id = (string)l["id"];
      bool on = (bool)l["checked"];
      TextBlock text = new TextBlock { Text = (string)l["label"], TextTrimming = TextTrimming.CharacterEllipsis, FontWeight = on ? FontWeights.SemiBold : FontWeights.Normal };
      Button b = new Button { Style = (Style)Win.FindResource("Soft"), Content = text, Padding = new Thickness(10, 0, 10, 0), Height = 32, Margin = new Thickness(2), HorizontalContentAlignment = HorizontalAlignment.Left };
      b.Background = Hex(on ? "#B4532F" : "#0CFFFFFF");
      AutomationProperties.SetName(b, (string)l["label"]);
      if (on) AutomationProperties.SetItemStatus(b, "✓");
      b.Click += delegate { Command(id); };
      if (id.EndsWith(":auto")) host.Children.Add(b); else grid.Children.Add(b);
    }
    host.Children.Add(grid);
  }

  Dictionary<string, object> Dict(string k) { return (Dictionary<string, object>)data[k]; }

  void Row(Dictionary<string, object> t) {
    ToggleButton b = rows[(string)t["id"]];
    b.Content = t["label"];
    b.IsChecked = (bool)t["checked"];
  }

  // --- GIF: WPF does not play animated GIFs, so the frames are composed here.

  void ShowArt(string art) {
    if (art == artShown) return;
    artShown = art;
    frames.Stop();
    frame = 0;
    film = new List<BitmapSource>();
    string file = Path.Combine(dir, "..", "art", art.Replace('/', Path.DirectorySeparatorChar));
    int delay = 66;
    try {
      if (art != "" && File.Exists(file)) film = Decode(file, out delay);
      else film.Add(new BitmapImage(new Uri(Path.Combine(dir, "icon.png"))));
    } catch { return; }
    frame = -1;
    Next();
    if (film.Count > 1 && Motion) { frames.Interval = TimeSpan.FromMilliseconds(delay); frames.Start(); }
  }

  void Next() {
    if (film.Count == 0) return;
    frame = (frame + 1) % film.Count;
    Get<ImageBrush>("Art").ImageSource = film[frame];
  }

  static List<BitmapSource> Decode(string file, out int delay) {
    List<BitmapSource> list = new List<BitmapSource>();
    delay = 66;
    using (FileStream f = File.OpenRead(file)) {
      GifBitmapDecoder g = new GifBitmapDecoder(f, BitmapCreateOptions.PreservePixelFormat, BitmapCacheOption.OnLoad);
      int w = g.Frames[0].PixelWidth, h = g.Frames[0].PixelHeight;
      const int S = 168; // 84 units, sharp even at 200% scale
      BitmapSource last = null;
      foreach (BitmapFrame b in g.Frames) {
        BitmapMetadata m = (BitmapMetadata)b.Metadata;
        double x = Convert.ToDouble(m.GetQuery("/imgdesc/Left")), y = Convert.ToDouble(m.GetQuery("/imgdesc/Top"));
        delay = Math.Max(20, Convert.ToInt32(m.GetQuery("/grctlext/Delay")) * 10);
        DrawingVisual v = new DrawingVisual();
        using (DrawingContext c = v.RenderOpen()) {
          if (last != null) c.DrawImage(last, new Rect(0, 0, w, h));
          c.DrawImage(b, new Rect(x, y, b.PixelWidth, b.PixelHeight));
        }
        RenderTargetBitmap r = new RenderTargetBitmap(w, h, 96, 96, PixelFormats.Pbgra32);
        r.Render(v);
        r.Freeze();
        last = r;
        TransformedBitmap small = new TransformedBitmap(r, new ScaleTransform((double)S / w, (double)S / h));
        BitmapSource flat = new CachedBitmap(small, BitmapCreateOptions.None, BitmapCacheOption.OnLoad);
        flat.Freeze();
        list.Add(flat);
      }
    }
    return list;
  }
}
