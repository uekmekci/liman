// Programı gerçek masaüstünde gerçek fare ve klavyeyle kullanan sürücü. YALNIZ atılacak bir sanal makinede çalışır (dene.ps1 denetler).
using System; using System.Collections.Generic; using System.Diagnostics; using System.Drawing; using System.Drawing.Imaging; using System.Globalization; using System.IO; using System.Linq; using System.Runtime.InteropServices; using System.Text; using System.Threading; using System.Windows.Automation;
public static class U {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int L, T, Rr, B; public int En { get { return Rr - L; } } public int Boy { get { return B - T; } } public override string ToString() { return L + "," + T + " " + En + "x" + Boy; } }
  [StructLayout(LayoutKind.Sequential)] struct PT { public int x, y; }
  [StructLayout(LayoutKind.Sequential)] struct MI { public int dx, dy, d; public uint f, t; public IntPtr e; }
  [StructLayout(LayoutKind.Sequential)] struct KI { public ushort vk, sc; public uint f, t; public IntPtr e; }
  [StructLayout(LayoutKind.Explicit)] struct IU { [FieldOffset(0)] public MI m; [FieldOffset(0)] public KI k; }
  [StructLayout(LayoutKind.Sequential)] struct IN { public int tur; public IU u; }
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct DM { [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string ad; public ushort s, d, boy, ek; public uint alan; public int px, py, yon, sabit; public short r, dup, yr, tt, col; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string form; public ushort lp; public uint bpp, en, by, bay, hz, a, b, c, e, f, g, h, i; }
  delegate bool P(IntPtr h, IntPtr l);
  [DllImport("user32")] static extern bool EnumWindows(P f, IntPtr l);
  [DllImport("user32")] static extern uint SendInput(uint n, IN[] i, int cb);
  [DllImport("user32")] static extern int GetSystemMetrics(int i);
  [DllImport("user32")] static extern bool GetCursorPos(out PT p);
  [DllImport("user32")] static extern IntPtr WindowFromPoint(PT p);
  [DllImport("user32")] static extern IntPtr GetAncestor(IntPtr h, uint f);
  [DllImport("user32")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32", SetLastError = true)] static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint ms, out IntPtr r);
  [DllImport("user32")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32")] static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32")] static extern uint GetDpiForWindow(IntPtr h);
  [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string t);
  [DllImport("user32")] static extern uint GetGuiResources(IntPtr p, uint f);
  [DllImport("user32")] static extern bool SetProcessDpiAwarenessContext(IntPtr c);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern bool EnumDisplaySettingsW(string a, int i, ref DM d);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsW(ref DM d, int f);
  [DllImport("user32", SetLastError = true)] static extern bool SystemParametersInfoW(uint a, int b, IntPtr c, uint f);
  [DllImport("user32", EntryPoint = "SystemParametersInfoW")] static extern bool CalismaAlani(uint a, int b, out R c, uint f);
  [DllImport("shell32")] static extern IntPtr SHAppBarMessage(uint m, ref ABD d);
  [StructLayout(LayoutKind.Sequential)] struct ABD { public int cb; public IntPtr h; public uint c, k; public R r; public IntPtr l; }
  [DllImport("dwmapi")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int n);

  public static string klasor = "."; static Stopwatch t = Stopwatch.StartNew(); static StreamWriter gunluk; public static volatile string adim = "hazırlık"; static volatile bool bitti; static int resimNo;
  public static void Baslat(string k) {
    klasor = k; Directory.CreateDirectory(k); gunluk = new StreamWriter(Path.Combine(k, "gunluk.txt"), false, new UTF8Encoding(true)) { AutoFlush = true }; SetProcessDpiAwarenessContext((IntPtr)(-4));
    foreach (ThreadStart f in new ThreadStart[] { Yokla, CubukIzle }) { var i = new Thread(f); i.IsBackground = true; i.Priority = ThreadPriority.Highest; i.Start(); }
  }
  public static void Bitir() { bitti = true; Thread.Sleep(200); lock (gecikme) foreach (var g in gecikme) Yaz(string.Format(CultureInfo.InvariantCulture, "YANIT {0}: {1} yoklama, ortalama {2:N2} ms, en uzun {3:N0} ms ({5}), 40 ms'den uzun {4}", g.Key, g.Value.n, g.Value.top / g.Value.n, g.Value.en, g.Value.cok, g.Value.enAdim)); }
  public static void Yaz(string s) { s = string.Format(CultureInfo.InvariantCulture, "{0,7:N2} sn  {1}", t.Elapsed.TotalSeconds, s); lock (t) { Console.WriteLine(s); if (gunluk != null) gunluk.WriteLine(s); } }

  // ---------- pencereler ve öğeler
  public class Pen { public IntPtr h; public int pid, tid; public string sinif, ad; public bool gor; public R r; public float o; public override string ToString() { return "[" + ad + "] " + r + " x" + o.ToString("0.##", CultureInfo.InvariantCulture); } }
  public static List<int> Surecler() { var l = new List<int>(); foreach (var p in Process.GetProcessesByName("WinBarDesktop")) using (p) l.Add(p.Id); return l; }
  static Pen Oku(IntPtr h) { uint p; uint ti = GetWindowThreadProcessId(h, out p); var s = new StringBuilder(300); GetClassNameW(h, s, 300); var a = new StringBuilder(300); GetWindowTextW(h, a, 300); R r; GetWindowRect(h, out r); uint d = GetDpiForWindow(h); int gizli = 0; DwmGetWindowAttribute(h, 14, out gizli, 4); return new Pen { h = h, pid = (int)p, tid = (int)ti, sinif = s.ToString(), ad = a.ToString(), gor = IsWindowVisible(h) && gizli == 0, r = r, o = (d == 0 ? 96 : d) / 96f }; }
  /// Bizim pencerelerimiz (hepsi: gizliler de).
  public static List<Pen> Pencereler(bool hepsi) { var pl = Surecler(); var l = new List<Pen>(); EnumWindows((h, x) => { uint p; GetWindowThreadProcessId(h, out p); if (pl.Contains((int)p) && (hepsi || IsWindowVisible(h))) l.Add(Oku(h)); return true; }, IntPtr.Zero);
    // masaüstüne gömülü olanlar üst düzey değildir
    var pr = FindWindowW("Progman", null); if (pr != IntPtr.Zero) AltPencereler(pr, pl, l, hepsi); EnumWindows((h, x) => { var s = new StringBuilder(30); GetClassNameW(h, s, 30); if (s.ToString() == "WorkerW") AltPencereler(h, pl, l, hepsi); return true; }, IntPtr.Zero); return l; }
  [DllImport("user32")] static extern bool EnumChildWindows(IntPtr h, P f, IntPtr l);
  static void AltPencereler(IntPtr u, List<int> pl, List<Pen> l, bool hepsi) { EnumChildWindows(u, (h, x) => { uint p; GetWindowThreadProcessId(h, out p); if (pl.Contains((int)p) && (hepsi || IsWindowVisible(h)) && !l.Any(q => q.h == h)) l.Add(Oku(h)); return true; }, IntPtr.Zero); }
  /// Bütün programların görünen pencereleri (başlık, sınıf).
  public static List<Pen> Butun() { var l = new List<Pen>(); EnumWindows((h, x) => { if (IsWindowVisible(h)) { var p = Oku(h); if (p.gor && p.ad.Length > 0) l.Add(p); } return true; }, IntPtr.Zero); return l; }
  public static Pen Baska(string parca) { var bizim = Surecler(); return Butun().FirstOrDefault(p => !bizim.Contains(p.pid) && p.ad.IndexOf(parca, StringComparison.OrdinalIgnoreCase) >= 0); }
  public static Pen Bul(string ad) { var l = Pencereler(false).Where(p => p.sinif.StartsWith("WinBarDesktop")).ToList(); return l.FirstOrDefault(x => x.ad == ad) ?? l.FirstOrDefault(x => x.ad.IndexOf(ad, StringComparison.OrdinalIgnoreCase) >= 0); }
  public static bool Var(string ad) { return Bul(ad) != null; }
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowExW(IntPtr u, IntPtr s, string c, string t);
  /// `ms` boyunca bakar: bu pencerelerden biri masaüstü simgelerinin arkasında toplam kaç ms kaldı (-1: pencere yok).
  public static int MasadaYok(int ms, string[] adlar) {
    var l = adlar.Select(a => Bul(a)).ToList(); if (l.Any(p => p == null)) return -1; var kok = l.Select(p => GetAncestor(p.h, 2)).ToList(); var s = Stopwatch.StartNew(); double yok = 0, son = 0;
    do {
      var on = new HashSet<IntPtr>(); EnumWindows((h, x) => { on.Add(h); return FindWindowExW(h, IntPtr.Zero, "SHELLDLL_DefView", null) == IntPtr.Zero; }, IntPtr.Zero);
      double z = s.Elapsed.TotalMilliseconds; if (!kok.All(on.Contains)) yok += z - son + 1; son = z; Thread.Sleep(4);
    } while (s.ElapsedMilliseconds < ms);
    return (int)yok;
  }
  /// Programın açtığı Windows ileti kutusu.
  public static Pen Kutu() { return Pencereler(false).FirstOrDefault(p => p.sinif == "#32770"); }
  /// Kutudaki yazı.
  public static string KutuYazisi() { var k = Kutu(); if (k == null) return ""; var b = new StringBuilder(); EnumChildWindows(k.h, (h, x) => { var p = Oku(h); if (p.sinif == "Static") { var s = new StringBuilder(2000); GetWindowTextW(h, s, 2000); b.Append(s); } return true; }, IntPtr.Zero); return b.ToString(); }
  /// Windows'un kendi izin penceresi (konum, mikrofon…) ekranda mı: hiçbirine biz yol açmamalıyız.
  public static string IzinSorusu() { string r = null; EnumWindows((h, x) => { if (IsWindowVisible(h)) { var p = Oku(h); if (p.gor && p.sinif.StartsWith("Shell_SystemDi")) r = p.sinif + " [" + p.ad + "]"; } return true; }, IntPtr.Zero); return r; }
  public static AutomationElement Oge(string pen, string ad) { var p = Bul(pen); if (p == null) return null; var kok = AutomationElement.FromHandle(p.h); var e = kok.FindFirst(TreeScope.Descendants, new PropertyCondition(AutomationElement.NameProperty, ad)); if (e != null) return e;
    AutomationElement ic = null; foreach (AutomationElement x in kok.FindAll(TreeScope.Descendants, Condition.TrueCondition)) { string n = x.Current.Name ?? ""; if (n.StartsWith(ad, StringComparison.OrdinalIgnoreCase)) return x; if (ic == null && n.IndexOf(ad, StringComparison.OrdinalIgnoreCase) >= 0) ic = x; } return ic; }
  public static bool OgeVar(string pen, string ad) { return Oge(pen, ad) != null; }
  public static List<string> Adlar(string pen) { var l = new List<string>(); var p = Bul(pen); if (p == null) return l; foreach (AutomationElement x in AutomationElement.FromHandle(p.h).FindAll(TreeScope.Descendants, Condition.TrueCondition)) l.Add(x.Current.Name ?? ""); return l; }
  public static void Agac(string pen) { var p = Bul(pen); if (p == null) { Yaz("  PENCERE YOK: " + pen); return; } var b = new StringBuilder("  AĞAÇ " + p + ":"); foreach (AutomationElement x in AutomationElement.FromHandle(p.h).FindAll(TreeScope.Descendants, Condition.TrueCondition)) { var u = x.Current; object d; string du = x.TryGetCurrentPattern(TogglePattern.Pattern, out d) ? "=" + ((TogglePattern)d).Current.ToggleState : ""; b.Append(" | " + u.ControlType.ProgrammaticName.Replace("ControlType.", "") + " \"" + u.Name + "\"" + du + (u.IsEnabled ? "" : " kapalı")); } Yaz(b.ToString()); }

  // ---------- gerçek girdi
  static void Gonder(params IN[] i) { SendInput((uint)i.Length, i, Marshal.SizeOf(typeof(IN))); }
  static IN Fr(uint f, int dx, int dy, int d) { return new IN { tur = 0, u = new IU { m = new MI { f = f, dx = dx, dy = dy, d = d } } }; }
  static IN Ty(ushort vk, ushort sc, uint f) { return new IN { tur = 1, u = new IU { k = new KI { vk = vk, sc = sc, f = f } } }; }
  static void Koy(int x, int y) { int sx = GetSystemMetrics(76), sy = GetSystemMetrics(77), w = GetSystemMetrics(78), h = GetSystemMetrics(79); Gonder(Fr(0x8000 | 0x4000 | 1, (int)(((x - sx) * 65536L + w / 2) / w) + 1, (int)(((y - sy) * 65536L + h / 2) / h) + 1, 0)); }
  /// İmleci insan gibi, ara noktalardan geçirerek götürür.
  public static void Fare(int x, int y) { PT p; GetCursorPos(out p); double u = Math.Sqrt((x - p.x) * (double)(x - p.x) + (y - p.y) * (double)(y - p.y)); int n = Math.Max(2, Math.Min(18, (int)(u / 40))); for (int i = 1; i <= n; i++) { double a = i / (double)n; a = a * a * (3 - 2 * a); Koy((int)(p.x + (x - p.x) * a), (int)(p.y + (y - p.y) * a)); Thread.Sleep(8); } Koy(x, y); }
  public static void Bas(string d) { Gonder(Fr(d == "sag" ? 8u : d == "orta" ? 0x20u : 2u, 0, 0, 0)); }
  public static void Birak(string d) { Gonder(Fr(d == "sag" ? 16u : d == "orta" ? 0x40u : 4u, 0, 0, 0)); }
  public static void Tik(string d) { Bas(d == "cift" ? "sol" : d); Thread.Sleep(45); Birak(d == "cift" ? "sol" : d); if (d == "cift") { Thread.Sleep(60); Bas("sol"); Thread.Sleep(35); Birak("sol"); } }
  public static void Teker(int n) { for (int i = 0; i < Math.Abs(n); i++) { Gonder(Fr(0x800, 0, 0, n > 0 ? 120 : -120)); Thread.Sleep(30); } }
  static Dictionary<string, ushort> tuslar = new Dictionary<string, ushort> { { "esc", 0x1B }, { "enter", 0x0D }, { "tab", 9 }, { "bosluk", 0x20 }, { "sil", 0x2E }, { "geri", 8 }, { "sol", 0x25 }, { "yukari", 0x26 }, { "sag", 0x27 }, { "asagi", 0x28 }, { "home", 0x24 }, { "end", 0x23 }, { "ctrl", 0x11 }, { "alt", 0x12 }, { "shift", 0x10 }, { "win", 0x5B }, { "prtscn", 0x2C }, { "f2", 0x71 }, { "f4", 0x73 }, { "f5", 0x74 }, { "f10", 0x79 }, { "menu", 0x5D }, { "arti", 0xBB }, { "eksi", 0xBD } };
  static bool Uzatma(ushort v) { return v >= 0x21 && v <= 0x2E || v == 0x5B || v == 0x5D; }
  /// "ctrl+shift+n", "enter", "win+d"
  public static void Tus(string b) { var l = b.ToLowerInvariant().Split('+').Select(x => tuslar.ContainsKey(x) ? tuslar[x] : (ushort)char.ToUpperInvariant(x[0])).ToList(); foreach (var v in l) { Gonder(Ty(v, 0, Uzatma(v) ? 1u : 0)); Thread.Sleep(25); } l.Reverse(); foreach (var v in l) { Gonder(Ty(v, 0, (Uzatma(v) ? 1u : 0) | 2)); Thread.Sleep(20); } }
  /// Son tuşu basılı tutar (klavye gibi yineler).
  public static void Basili(string b, int ms) { var l = b.ToLowerInvariant().Split('+').Select(x => tuslar.ContainsKey(x) ? tuslar[x] : (ushort)char.ToUpperInvariant(x[0])).ToList(); foreach (var v in l) { Gonder(Ty(v, 0, Uzatma(v) ? 1u : 0)); Thread.Sleep(25); } ushort son = l[l.Count - 1]; var s = Stopwatch.StartNew(); while (s.ElapsedMilliseconds < ms) { Gonder(Ty(son, 0, Uzatma(son) ? 1u : 0)); Thread.Sleep(33); } l.Reverse(); foreach (var v in l) { Gonder(Ty(v, 0, (Uzatma(v) ? 1u : 0) | 2)); Thread.Sleep(20); } }
  public static void Metin(string s) { foreach (char c in s) { Gonder(Ty(0, c, 4), Ty(0, c, 6)); Thread.Sleep(30); } }
  static int[] Orta(AutomationElement e) { var r = e.Current.BoundingRectangle; return new[] { (int)(r.X + r.Width / 2), (int)(r.Y + r.Height / 2) }; }
  static string Altindaki(int x, int y) { var h = GetAncestor(WindowFromPoint(new PT { x = x, y = y }), 2); var p = Oku(h); return p.sinif + " [" + p.ad + "]"; }
  static bool Bizim(int x, int y) { uint p; GetWindowThreadProcessId(WindowFromPoint(new PT { x = x, y = y }), out p); return Surecler().Contains((int)p); }
  /// İlk soruda öğeler gelmez (erişilebilirlik kitaplığı arka planda yüklenir), pencere de yeni açılmış olabilir: en çok 3 sn yeniden sorar.
  static AutomationElement OgeBekle(string pen, string ad) { var s = Stopwatch.StartNew(); while (true) { try { var e = Oge(pen, ad); if (e != null) return e; } catch (ElementNotAvailableException) { } if (s.ElapsedMilliseconds > 3000) return null; Thread.Sleep(80); } }
  /// Öğenin üstüne gider ve tıklar. Öğe yoksa ya da imlecin altında bizim penceremiz yoksa false.
  public static bool Tikla(string pen, string ad, string d) {
    for (int i = 0; ; i++) {
      var e = OgeBekle(pen, ad); if (e == null) { Yaz("  ÖĞE YOK: \"" + ad + "\" (" + pen + ")"); return false; }
      var o = Orta(e); Fare(o[0], o[1]); Thread.Sleep(60);
      if (Bizim(o[0], o[1])) { if (d != "fare") Tik(d); return true; }
      // makinenin kendi pencereleri (uçbirim, karşılama) araya girebiliyor: kullanıcının yapacağı gibi küçültülür
      var h = GetAncestor(WindowFromPoint(new PT { x = o[0], y = o[1] }), 2); Yaz("  ÜSTÜ ÖRTÜLÜ: \"" + ad + "\" yerinde " + Altindaki(o[0], o[1]));
      string sn = Oku(h).sinif; if (i == 2 || sn == "Progman" || sn == "WorkerW" || sn == "Shell_TrayWnd") return false;
      ShowWindow(h, 6); Thread.Sleep(500); var p = Bul(pen); if (p != null) SetForegroundWindow(p.h); Thread.Sleep(300);
    }
  }
  /// Pencere içi yere (DIP) tıklar.
  public static bool TiklaYer(string pen, float x, float y, string d) { var p = Bul(pen); if (p == null) { Yaz("  PENCERE YOK: " + pen); return false; } int px = p.r.L + (int)(x * p.o), py = p.r.T + (int)(y * p.o); Fare(px, py); Thread.Sleep(60); if (d != "fare") Tik(d); return true; }
  public static void Surukle(int x0, int y0, int x1, int y1, int ms) { Fare(x0, y0); Thread.Sleep(80); Bas("sol"); Thread.Sleep(120); int n = Math.Max(6, ms / 12); for (int i = 1; i <= n; i++) { Koy(x0 + (x1 - x0) * i / n, y0 + (y1 - y0) * i / n); Thread.Sleep(12); } Thread.Sleep(150); Birak("sol"); }
  public static int[] OgeYeri(string pen, string ad) { var e = OgeBekle(pen, ad); return e == null ? null : Orta(e); }

  // ---------- resim
  static ImageCodecInfo jpg = ImageCodecInfo.GetImageEncoders().First(c => c.MimeType == "image/jpeg");
  static Bitmap Cek() { int w = GetSystemMetrics(0), h = GetSystemMetrics(1); var b = new Bitmap(w, h, PixelFormat.Format24bppRgb); using (var g = Graphics.FromImage(b)) g.CopyFromScreen(0, 0, 0, 0, b.Size); return b; }
  public static void Resim(string ad) { try { using (var b = Cek()) b.Save(Path.Combine(klasor, string.Format("{0:00}-{1}.png", ++resimNo, new string(ad.Select(c => char.IsLetterOrDigit(c) ? c : '-').ToArray()))), ImageFormat.Png); } catch (Exception e) { Yaz("  RESİM OLMADI: " + e.Message); } }
  /// ms boyunca kareleri biriktirir (açılış ve canlandırmalar): kucuk/<ad>-<zaman>.jpg
  public static Thread Film(string ad, int ms, int ara) { string k = Path.Combine(klasor, "film"); Directory.CreateDirectory(k); var i = new Thread(() => { var s = Stopwatch.StartNew(); while (s.ElapsedMilliseconds < ms) { long b = s.ElapsedMilliseconds; try { using (var r = Cek()) { var q = new EncoderParameters(1); q.Param[0] = new EncoderParameter(System.Drawing.Imaging.Encoder.Quality, 70L); r.Save(Path.Combine(k, string.Format("{0}-{1:00000}.jpg", ad, b)), jpg, q); } } catch { } int d = (int)(ara - (s.ElapsedMilliseconds - b)); if (d > 0) Thread.Sleep(d); } }); i.IsBackground = true; i.Start(); return i; }

  // ---------- görev çubuğu
  [DllImport("ntdll")] static extern int NtSuspendProcess(IntPtr h); [DllImport("ntdll")] static extern int NtResumeProcess(IntPtr h);
  /// Gezgin'i dondurur ya da çözer: takılmış bir Gezgin'in taklidi.
  /// En çok 90 sn: betiğin kendisi takılı Gezgin'i beklerse deneme sonsuza kadar sürmesin.
  public static void Dondur(bool don) { DondurIc(don); if (don) { var t = new Thread(() => { Thread.Sleep(90000); DondurIc(false); }); t.IsBackground = true; t.Start(); } }
  static void DondurIc(bool don) { foreach (var p in Process.GetProcessesByName("explorer")) using (p) { if (don) NtSuspendProcess(p.Handle); else NtResumeProcess(p.Handle); } }
  [DllImport("user32", CharSet = CharSet.Unicode, EntryPoint = "SystemParametersInfoW")] static extern bool KagitKur(uint a, int b, string c, uint f);
  public static bool Kagit(string yol) { return KagitKur(20, 0, yol, 3); }
  public static IntPtr Cubuk() { return FindWindowW("Shell_TrayWnd", null); }
  /// Var, görünür ve ekranda (kendiliğinden gizlenen çubuk kenarda ince bir çizgidir).
  public static bool CubukEkranda() { var h = Cubuk(); if (h == IntPtr.Zero || !IsWindowVisible(h)) return false; R r; GetWindowRect(h, out r); int w = GetSystemMetrics(0), b = GetSystemMetrics(1); return Math.Min(r.Rr, w) - Math.Max(r.L, 0) > 12 && Math.Min(r.B, b) - Math.Max(r.T, 0) > 12; }
  public static int CubukDurum() { var d = new ABD(); d.cb = Marshal.SizeOf(typeof(ABD)); return (int)SHAppBarMessage(4, ref d); }
  public static string Alan() { R r; CalismaAlani(48, 0, out r, 0); return r.ToString(); }
  static void CubukIzle() { string son = null; while (!bitti) { var h = Cubuk(); string s = h == IntPtr.Zero ? "yok" : CubukEkranda() ? "EKRANDA" : IsWindowVisible(h) ? "kenarda" : "gizli"; if (s != son) { Yaz("  çubuk: " + s + ", alan " + Alan()); son = s; } Thread.Sleep(15); } }

  // ---------- ekran
  public static string Cozunurluk(int w, int h) { var d = new DM(); d.boy = (ushort)Marshal.SizeOf(typeof(DM)); var l = new List<string>(); for (int i = 0; EnumDisplaySettingsW(null, i, ref d); i++) { string s = d.en + "x" + d.by; if (!l.Contains(s)) l.Add(s); } EnumDisplaySettingsW(null, -1, ref d); d.en = (uint)w; d.by = (uint)h; d.alan = 0x180000; int k = ChangeDisplaySettingsW(ref d, 0); return "sonuç=" + k + " şimdi=" + GetSystemMetrics(0) + "x" + GetSystemMetrics(1) + " kipler=" + string.Join(" ", l); }
  /// Ölçek basamağı (0: önerilen, 1: bir üst…). Belgelenmemiş ama Ayarlar'ın yaptığıyla aynı.
  public static bool Olcek(int basamak) { return SystemParametersInfoW(0x9F, basamak, IntPtr.Zero, 1); }

  // ---------- yük ve takılma
  static Dictionary<string, string> roller = new Dictionary<string, string>();
  public static string Rol(int pid) { string r, an = pid + ""; try { using (var p = Process.GetProcessById(pid)) an += "/" + p.StartTime.Ticks; } catch { } /* Windows kapanan sürecin numarasını yeniden verir */ lock (roller) if (roller.TryGetValue(an, out r)) return r; try { using (var m = new System.Management.ManagementObjectSearcher("SELECT CommandLine FROM Win32_Process WHERE ProcessId=" + pid)) foreach (System.Management.ManagementObject o in m.Get()) { string k = (o["CommandLine"] ?? "").ToString(); int i = k.LastIndexOf(".exe", StringComparison.OrdinalIgnoreCase); k = i < 0 ? k : k.Substring(i); i = k.IndexOf("--"); r = i < 0 ? "kabuk" : k.Substring(i).Split(' ')[0]; if (r == "--yeniden" || r == "--goster") r = "kabuk"; } } catch { } if (r != null) lock (roller) roller[an] = r; return r ?? "?"; }
  public static int Pid(string rol) { return Surecler().FirstOrDefault(p => Rol(p) == rol); }
  [DllImport("kernel32")] static extern bool TerminateProcess(IntPtr h, int kod);
  /// kod: 0xC0000005 çökme sayılır, 1 Görev Yöneticisi'nin "Görevi sonlandır"ıdır.
  public static bool Oldur(string rol, int kod) { int p = Pid(rol); if (p == 0) return false; using (var s = Process.GetProcessById(p)) return TerminateProcess(s.Handle, kod); }
  static Dictionary<int, double> Islemci() { var o = new Dictionary<int, double>(); foreach (int pid in Surecler()) try { using (var p = Process.GetProcessById(pid)) o[pid] = p.TotalProcessorTime.TotalMilliseconds; } catch { } return o; }
  public static string Ozet(int ms) { var o = ms > 0 ? Islemci() : null; if (ms > 0) { sus = true; Thread.Sleep(60); o = Islemci(); Thread.Sleep(ms); } var l = new List<string>(); foreach (int pid in Surecler()) try { using (var p = Process.GetProcessById(pid)) { double c = p.TotalProcessorTime.TotalMilliseconds, e; l.Add(string.Format(CultureInfo.InvariantCulture, "{0}: {1}{2:N0} MB özel, {3} iş, {4} tutamaç, {5} gdi, {6} user, toplam {7:N0} ms", Rol(pid), o != null && o.TryGetValue(pid, out e) ? ((c - e) * 1000 / ms).ToString("N1", CultureInfo.InvariantCulture) + " ms/sn, " : "", p.PrivateMemorySize64 / 1048576.0, p.Threads.Count, p.HandleCount, GetGuiResources(p.Handle, 0), GetGuiResources(p.Handle, 1), c)); } } catch { } sus = false; return string.Join(" ; ", l); }
  /// Kabuğun boştaki işlemci yükü, ms/sn.
  public static double Bosta(string rol, int ms) { int pid = Pid(rol); if (pid == 0) return -1; sus = true; Thread.Sleep(60); try { using (var p = Process.GetProcessById(pid)) { double a = p.TotalProcessorTime.TotalMilliseconds; Thread.Sleep(ms); p.Refresh(); return (p.TotalProcessorTime.TotalMilliseconds - a) * 1000 / ms; } } catch { return -1; } finally { sus = false; } }
  class Gec { public int n, cok; public double en, top; public string enAdim; }
  static Dictionary<string, Gec> gecikme = new Dictionary<string, Gec>(); static int gecYazi; static volatile bool sus;
  public static int GecSayisi(double ms) { lock (gecikme) return gecikme.Values.Count(g => g.en > ms); }
  static void Yokla() {
    var sw = new Stopwatch(); int tur = 0; List<Pen> l = null;
    while (!bitti) {
      if (sus) { Thread.Sleep(10); continue; }
      if (l == null || tur++ % 40 == 0) try { l = Pencereler(true).Where(x => x.sinif.StartsWith("WinBarDesktop")).GroupBy(x => x.tid).Select(g => g.First()).ToList(); } catch { l = new List<Pen>(); }
      foreach (var p in l) { IntPtr r; string an = adim; sw.Restart(); bool ok = SendMessageTimeoutW(p.h, 0, IntPtr.Zero, IntPtr.Zero, 0, 15000, out r) != IntPtr.Zero; double ms = sw.Elapsed.TotalMilliseconds;
        if (!ok && ms < 14000) continue; // pencere kapandı
        lock (gecikme) { string ad = Rol(p.pid); Gec g; if (!gecikme.TryGetValue(ad, out g)) gecikme[ad] = g = new Gec(); g.n++; g.top += ms; if (ms > g.en) { g.en = ms; g.enAdim = an; } if (ms > 40) { g.cok++; if (gecYazi++ < 80) Yaz(string.Format(CultureInfo.InvariantCulture, "  GEÇ YANIT {0}: {1:N0} ms ({2}, {3}){4}", ad, ms, an, p.sinif, ok ? "" : " YANIT YOK")); } } }
      Thread.Sleep(4);
    }
  }
}
