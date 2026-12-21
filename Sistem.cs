using System.Runtime.InteropServices;
using System.Text;
using System.Windows;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Media.Imaging;

namespace WinBarDesktop;

static class Sistem
{
    [StructLayout(LayoutKind.Sequential)] public struct NOKTA { public int X, Y; }
    [StructLayout(LayoutKind.Sequential)] struct DIK { public int L, T, R, B; }
    [StructLayout(LayoutKind.Sequential)] struct EKRAN { public int cb; public DIK M, W; public int f; }
    [StructLayout(LayoutKind.Sequential)] struct GUC { public byte Ac, Bayrak, Yuzde, Tasarruf; public int Kalan, Tam; }
    [StructLayout(LayoutKind.Sequential)] struct BOYUT { public int W, H; }
    [DllImport("gdi32")] static extern int GetDIBits(IntPtr dc, IntPtr hbm, int ilk, int satir, byte[] bit, int[] bilgi, int kullanim);
    [DllImport("user32")] static extern IntPtr GetDC(IntPtr h);
    [DllImport("user32")] static extern int ReleaseDC(IntPtr h, IntPtr dc);
    [StructLayout(LayoutKind.Sequential)] struct BITMAP { public int Tur, W, H, SatirBayt; public short Duzlem, Bit; public IntPtr Bitler; }

    [DllImport("user32")] static extern IntPtr GetWindowLongPtr(IntPtr h, int i);
    [DllImport("user32")] static extern IntPtr SetWindowLongPtr(IntPtr h, int i, IntPtr v);
    [StructLayout(LayoutKind.Sequential)] struct VURGU { public int Durum, Bayrak, Renk, Anim; }
    [StructLayout(LayoutKind.Sequential)] struct WCA { public int Oznitelik; public IntPtr Veri; public int Boyut; }
    [DllImport("user32")] static extern int SetWindowCompositionAttribute(IntPtr h, ref WCA v);
    [DllImport("dwmapi")] static extern int DwmSetWindowAttribute(IntPtr h, int a, ref int v, int n);
    [DllImport("user32")] static extern bool SetWindowPos(IntPtr h, IntPtr sonra, int x, int y, int w, int yk, int bayrak);
    [DllImport("gdi32")] static extern int GetObject(IntPtr h, int n, out BITMAP b);
    [DllImport("gdi32")] static extern bool DeleteObject(IntPtr h);
    [DllImport("kernel32")] static extern bool GetSystemPowerStatus(out GUC g);
    [DllImport("user32")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32")] static extern bool GetWindowRect(IntPtr h, out DIK r);
    [DllImport("user32")] static extern bool IsZoomed(IntPtr h);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
    [DllImport("user32")] static extern IntPtr MonitorFromWindow(IntPtr h, int f);
    [DllImport("user32")] static extern bool GetMonitorInfo(IntPtr m, ref EKRAN e);
    [DllImport("user32")] public static extern bool GetCursorPos(out NOKTA p);
    [StructLayout(LayoutKind.Sequential)] struct CUBUK { public int cb; public IntPtr h; public int ileti, kenar; public DIK rc; public IntPtr l; }
    delegate bool PencereSay(IntPtr h, IntPtr l);
    [DllImport("user32")] static extern bool EnumWindows(PencereSay p, IntPtr l);
    [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32")] static extern bool IsIconic(IntPtr h);
    [DllImport("user32")] static extern IntPtr GetWindow(IntPtr h, int n);
    [DllImport("user32")] static extern int GetWindowTextLength(IntPtr h);
    [DllImport("user32")] static extern int GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32")] static extern bool ShowWindow(IntPtr h, int n);
    [DllImport("user32")] static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr FindWindow(string sinif, string? ad);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr ust, IntPtr sonra, string sinif, string? ad);
    [DllImport("dwmapi")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int n);
    [DllImport("kernel32")] static extern IntPtr OpenProcess(int erisim, bool devral, uint pid);
    [DllImport("kernel32")] static extern bool CloseHandle(IntPtr h);
    [DllImport("kernel32", CharSet = CharSet.Unicode)] static extern bool QueryFullProcessImageName(IntPtr h, int f, StringBuilder s, ref int n);
    [DllImport("shell32")] static extern IntPtr SHAppBarMessage(int ileti, ref CUBUK c);
    [DllImport("shell32", CharSet = CharSet.Unicode)]
    static extern int SHCreateItemFromParsingName(string yol, IntPtr bc, in Guid riid, out IResimFabrikasi? o);

    [ComImport, Guid("bcc18b79-ba16-442f-80c4-8a59c30c463b"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IResimFabrikasi { [PreserveSig] int GetImage(BOYUT b, int bayrak, out IntPtr hbm); }

    /// Alt-Tab'da görünmeyen araç penceresi; etkinlesmesin = tıklayınca odağı çalmaz.
    public static void Arac(Window w, bool etkinlesmesin)
    {
        var h = new WindowInteropHelper(w).Handle;
        long s = GetWindowLongPtr(h, -20).ToInt64() | 0x80 | (etkinlesmesin ? 0x08000000L : 0);
        SetWindowLongPtr(h, -20, new IntPtr(s));
    }

    delegate void OlayIsleyici(IntPtr kanca, uint olay, IntPtr h, int nesne, int cocuk, uint is_, uint zaman);
    [DllImport("user32")] static extern IntPtr SetWinEventHook(uint ilk, uint son, IntPtr mod, OlayIsleyici i, uint pid, uint is_, uint bayrak);
    static OlayIsleyici? onKanca; // çöp toplayıcı temsilciyi almasın

    /// Öndeki pencere her değiştiğinde (Win+D, pencere geçişi) hemen çağrılır; saniyelik zamanlayıcıyı beklemeden.
    public static void OnPencereDegisince(Action a)
    {
        onKanca = (_, _, _, _, _, _, _) => a();
        SetWinEventHook(3, 3, IntPtr.Zero, onKanca, 0, 0, 0); // EVENT_SYSTEM_FOREGROUND, işlem dışı
    }

    public static IntPtr TanitimZemin;
    static IntPtr Masaustu()
    {
        if (TanitimZemin != IntPtr.Zero) return TanitimZemin; // tanıtım çekiminde saat ve kart düz arka planın üstünde dursun
        IntPtr m = IntPtr.Zero; // simgeleri taşıyan pencere: Progman ya da bir WorkerW
        EnumWindows((h, _) => { if (FindWindowEx(h, IntPtr.Zero, "SHELLDLL_DefView", null) == IntPtr.Zero) return true; m = h; return false; }, IntPtr.Zero);
        return m;
    }

    /// Pencereyi masaüstünün hemen üstüne koyar: diğer tüm pencerelerin altında kalır,
    /// "masaüstünü göster" (Win+D) masaüstünü öne aldığında da onunla birlikte görünür.
    public static void Alta(Window w)
    {
        var h = new WindowInteropHelper(w).Handle;
        var m = Masaustu();
        if (m == IntPtr.Zero) { SetWindowPos(h, new IntPtr(1), 0, 0, 0, 0, 0x13); return; }
        uint biz = (uint)Environment.ProcessId;
        var ust = GetWindow(m, 3); // masaüstünün bir üstündeki pencere
        while (ust != IntPtr.Zero)
        {
            if (ust == h) return; // zaten yerinde
            GetWindowThreadProcessId(ust, out uint pid);
            if (pid != biz) break; // bizim diğer masaüstü pencerelerimizi atla
            ust = GetWindow(ust, 3);
        }
        SetWindowPos(h, ust, 0, 0, 0, 0, 0x13); // ust'un altına; ust yoksa (0 = HWND_TOP) en üste
    }

    /// Pencereyi masaüstü penceresine bağlar (sahibi yapar): Windows, sahipli pencereyi sahibiyle birlikte
    /// taşır, yani Win+D masaüstünü öne aldığı anda saat ve kart da onunla gelir. Çocuk yapmak (SetParent)
    /// denendi: saydam WPF penceresi masaüstünün çocuğu olunca hiç çizilmiyor.
    public static bool Gom(Window w)
    {
        var m = Masaustu();
        if (m == IntPtr.Zero) return false;
        SetWindowLongPtr(new WindowInteropHelper(w).Handle, -8, m); // GWLP_HWNDPARENT = sahip
        Alta(w);
        return true;
    }

    /// Pencerenin arkasını bulanıklaştırır / bulanıklığı kaldırır.
    /// Windows bulanıklığı yalnızca kendi yuvarlak köşesiyle (yaklaşık 8 birim) kırpar; daha yuvarlak şekillerde dışarı taşar.
    public static void Bulanik(Window w, bool ac)
    {
        var h = new WindowInteropHelper(w).Handle;
        var p = Marshal.AllocHGlobal(Marshal.SizeOf<VURGU>());
        Marshal.StructureToPtr(new VURGU { Durum = ac ? 3 : 0 }, p, false); // 3 = ACCENT_ENABLE_BLURBEHIND
        var d = new WCA { Oznitelik = 19, Veri = p, Boyut = Marshal.SizeOf<VURGU>() };
        SetWindowCompositionAttribute(h, ref d);
        Marshal.FreeHGlobal(p);
        int kose = ac ? 2 : 1; // DWMWA_WINDOW_CORNER_PREFERENCE: yuvarlak / yuvarlama
        DwmSetWindowAttribute(h, 33, ref kose, 4);
    }

    const string AcilisAnahtari = @"Software\Microsoft\Windows\CurrentVersion\Run";

    const string Gorev = "WinBarDesktop";

    static int Schtasks(string arg)
    {
        try
        {
            using var p = System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo("schtasks.exe", arg) { CreateNoWindow = true, UseShellExecute = false })!;
            return p.WaitForExit(15000) ? p.ExitCode : -1;
        }
        catch { return -1; }
    }

    // Oturum açılınca çalışan görev: Run kaydındaki programları Windows sıraya koyup geciktirir, görev hemen başlar.
    static bool GorevKur()
    {
        string ben = System.Security.Principal.WindowsIdentity.GetCurrent().Name, xml = System.IO.Path.Combine(System.IO.Path.GetTempPath(), "wbd-gorev.xml");
        string X(string m) => System.Security.SecurityElement.Escape(m);
        System.IO.File.WriteAllText(xml, $@"<?xml version=""1.0"" encoding=""UTF-16""?>
<Task version=""1.2"" xmlns=""http://schemas.microsoft.com/windows/2004/02/mit/task"">
  <Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{X(ben)}</UserId></LogonTrigger></Triggers>
  <Principals><Principal id=""Author""><UserId>{X(ben)}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
  <Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><ExecutionTimeLimit>PT0S</ExecutionTimeLimit><Priority>4</Priority></Settings>
  <Actions Context=""Author""><Exec><Command>{X(Environment.ProcessPath!)}</Command></Exec></Actions>
</Task>", System.Text.Encoding.Unicode);
        return Schtasks($"/create /tn {Gorev} /xml \"{xml}\" /f") == 0;
    }

    static bool GorevVar => Schtasks($"/query /tn {Gorev}") == 0;

    /// Windows açılışında (oturum açınca) programı başlat. Önce zamanlanmış görev; kurulamazsa (kısıtlı hesap) Run kaydı.
    public static bool Acilista
    {
        get { using var k = Microsoft.Win32.Registry.CurrentUser.OpenSubKey(AcilisAnahtari); return k?.GetValue("WinBarDesktop") != null || GorevVar; }
        set
        {
            using var k = Microsoft.Win32.Registry.CurrentUser.CreateSubKey(AcilisAnahtari);
            k.DeleteValue("Liman", false); // eski ad
            if (!value) { k.DeleteValue("WinBarDesktop", false); Schtasks($"/delete /tn {Gorev} /f"); }
            else if (GorevKur()) k.DeleteValue("WinBarDesktop", false);
            else k.SetValue("WinBarDesktop", $"\"{Environment.ProcessPath}\"");
        }
    }

    /// Her açılışta: otomatik başlatma açıksa kaydı şimdiki exe yoluna göre yeniler (exe taşındıysa / adı değiştiyse
    /// eski kayıt boşa düşer) ve Run kaydını göreve çevirir. Açık değilse dokunmaz.
    public static string AcilisOnar()
    {
        try
        {
            bool eski;
            using (var k = Microsoft.Win32.Registry.CurrentUser.OpenSubKey(AcilisAnahtari)) eski = k?.GetValue("Liman") != null;
            if (GezginYerine) GezginYerine = true; // exe taşındıysa komut yolunu yenile
            if (!eski && !Acilista) return "kapalı";
            Acilista = true;
            return GorevVar ? "görev" : "kayıt";
        }
        catch (Exception h) { return "hata: " + h.Message; }
    }

    // ---- Dosya gezgini: çalışan kopyaya iletme ve "Windows Gezgini yerine kullan"
    static string Boru => "WinBarDesktop.Dosya." + Environment.UserName;

    /// Çalışan kopyaya "bu klasörü aç" der; kopya yoksa false.
    public static bool DosyaIlet(string yol)
    {
        try
        {
            using var b = new System.IO.Pipes.NamedPipeClientStream(".", Boru, System.IO.Pipes.PipeDirection.Out);
            b.Connect(400);
            using var y = new System.IO.StreamWriter(b);
            y.WriteLine(yol);
            return true;
        }
        catch { return false; }
    }

    /// Çalışan kopyada: başka kopyalardan gelen klasör yollarını dinler (yalnız bu kullanıcının oturumu bağlanabilir).
    public static void DosyaDinle(Action<string> ac)
    {
        new Thread(() =>
        {
            while (true)
                try
                {
                    using var b = new System.IO.Pipes.NamedPipeServerStream(Boru, System.IO.Pipes.PipeDirection.In, 1, System.IO.Pipes.PipeTransmissionMode.Byte, System.IO.Pipes.PipeOptions.CurrentUserOnly);
                    b.WaitForConnection();
                    using var o = new System.IO.StreamReader(b);
                    if (o.ReadLine() is { } yol) Application.Current.Dispatcher.BeginInvoke(() => ac(yol));
                }
                catch { Thread.Sleep(1000); }
        }) { IsBackground = true }.Start();
    }

    static readonly string[] KlasorSiniflari = { "Directory", "Drive" };

    /// Klasörlerin varsayılan "aç" eylemi bizim gezginimiz olsun (yalnız bu kullanıcı için, HKCU). Kapatınca kayıtlar silinir,
    /// Windows Gezgini geri gelir. Win+E ve Gezgin'in kendi kısayolu bundan etkilenmez.
    public static bool GezginYerine
    {
        get { using var k = Microsoft.Win32.Registry.CurrentUser.OpenSubKey(@"Software\Classes\Directory\shell"); return k?.GetValue("") as string == "wbd"; }
        set
        {
            foreach (var sinif in KlasorSiniflari)
            {
                using var k = Microsoft.Win32.Registry.CurrentUser.CreateSubKey($@"Software\Classes\{sinif}\shell");
                if (value)
                {
                    k.SetValue("", "wbd");
                    using var c = k.CreateSubKey(@"wbd\command");
                    using (var a = k.CreateSubKey("wbd")) a.SetValue("", "Dosyalar'da aç");
                    c.SetValue("", $"\"{Environment.ProcessPath}\" --dosya \"%1\"");
                }
                else
                {
                    if (k.GetValue("") as string == "wbd") k.DeleteValue("", false);
                    k.DeleteSubKeyTree("wbd", false);
                }
            }
        }
    }

    /// Oturum açılışında masaüstü (görev çubuğu) hazır olmadan başlamış olabiliriz; en çok 60 sn bekler.
    public static async Task KabukBekle()
    {
        for (int i = 0; i < 200 && Cubuk == IntPtr.Zero; i++) await Task.Delay(300);
    }

    public static void HataYaz(object h)
    {
        try { System.IO.File.AppendAllText(System.IO.Path.Combine(Klasor, "hata.txt"), $"{DateTime.Now:yyyy-MM-dd HH:mm:ss} {h}\n\n"); } catch { }
    }

    /// Pil yüzdesi; pil yoksa (masaüstü) -1.
    public static int Pil(out bool sarjda)
    {
        GetSystemPowerStatus(out var g);
        sarjda = g.Ac == 1;
        return g.Yuzde > 100 ? -1 : g.Yuzde;
    }

    /// Öndeki pencere: 0 = normal/masaüstü, 1 = büyütülmüş, 2 = tam ekran.
    public static int OnPencere()
    {
        var h = GetForegroundWindow();
        if (h == IntPtr.Zero) return 0;
        var sb = new StringBuilder(64);
        GetClassName(h, sb, 64);
        if (sb.ToString() is "Progman" or "WorkerW" or "Shell_TrayWnd") return 0;
        if (IsZoomed(h)) return 1;
        var e = new EKRAN { cb = Marshal.SizeOf<EKRAN>() };
        GetWindowRect(h, out var r);
        GetMonitorInfo(MonitorFromWindow(h, 2), ref e);
        return r.L <= e.M.L && r.T <= e.M.T && r.R >= e.M.R && r.B >= e.M.B ? 2 : 0;
    }

    /// Görev çubuğunda görünecek türden açık pencereler, öndekinden arkaya.
    public static List<(IntPtr H, string Exe)> Pencereler()
    {
        var l = new List<(IntPtr, string)>();
        uint biz = (uint)Environment.ProcessId;
        var sb = new StringBuilder(520);
        EnumWindows((h, _) =>
        {
            if (!IsWindowVisible(h) || GetWindow(h, 4) != IntPtr.Zero || GetWindowTextLength(h) == 0) return true;
            if ((GetWindowLongPtr(h, -20).ToInt64() & 0x80) != 0) return true;       // araç penceresi
            DwmGetWindowAttribute(h, 14, out int gizli, 4);                            // başka sanal masaüstü / askıdaki mağaza uygulaması
            if (gizli != 0) return true;
            GetClassName(h, sb, 64);
            if (sb.ToString() == "Progman") return true;
            GetWindowThreadProcessId(h, out uint pid);
            if (pid == biz) return true;
            var hp = OpenProcess(0x1000, false, pid);
            if (hp == IntPtr.Zero) return true;
            int n = 520;
            // shortcut: mağaza uygulamaları ApplicationFrameHost.exe olarak görünür (genel simge); gerekirse pencerenin AUMID'sinden çöz.
            if (QueryFullProcessImageName(hp, 0, sb, ref n)) l.Add((h, sb.ToString()));
            CloseHandle(hp);
            return true;
        }, IntPtr.Zero);
        return l;
    }

    [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
    [DllImport("user32")] static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
    [StructLayout(LayoutKind.Sequential)] struct KD { public int L, T, R, B; }
    [StructLayout(LayoutKind.Sequential)] struct KUCUKOZ { public int Bayrak; public KD Hedef, Kaynak; public byte Opaklik; public bool Gorunur, YalnizIstemci; }
    [DllImport("dwmapi")] static extern int DwmRegisterThumbnail(IntPtr hedef, IntPtr kaynak, out IntPtr kucuk);
    [DllImport("dwmapi")] static extern int DwmUnregisterThumbnail(IntPtr kucuk);
    [DllImport("dwmapi")] static extern int DwmQueryThumbnailSourceSize(IntPtr kucuk, out KD boyut); // SIZE: ilk iki alan
    [DllImport("dwmapi")] static extern int DwmUpdateThumbnailProperties(IntPtr kucuk, ref KUCUKOZ o);

    public static string Baslik(IntPtr h) { var sb = new StringBuilder(260); GetWindowText(h, sb, 260); return sb.ToString(); }
    public static void One(IntPtr h) { if (IsIconic(h)) ShowWindow(h, 9); SetForegroundWindow(h); }
    public static void Kapat(IntPtr h) => PostMessage(h, 0x10 /* WM_CLOSE */, IntPtr.Zero, IntPtr.Zero);
    public static void Kose(Window w) { int k = 2; DwmSetWindowAttribute(new WindowInteropHelper(w).Handle, 33, ref k, 4); }

    /// Kaynak pencerenin canlı küçük görüntüsünü hedef pencerenin verilen dikdörtgenine (piksel) oranı koruyarak çizer.
    public static IntPtr KucukResim(Window hedef, IntPtr kaynak, int x, int y, int w, int h)
    {
        if (DwmRegisterThumbnail(new WindowInteropHelper(hedef).Handle, kaynak, out var k) != 0) return IntPtr.Zero;
        DwmQueryThumbnailSourceSize(k, out var b); // L = en, T = boy
        double o = Math.Min(1, Math.Min((double)w / Math.Max(1, b.L), (double)h / Math.Max(1, b.T)));
        int gw = (int)(b.L * o), gh = (int)(b.T * o), gx = x + (w - gw) / 2, gy = y + (h - gh) / 2;
        var oz = new KUCUKOZ { Bayrak = 1 | 8, Hedef = new KD { L = gx, T = gy, R = gx + gw, B = gy + gh }, Gorunur = true };
        DwmUpdateThumbnailProperties(k, ref oz);
        return k;
    }
    public static void KucukBirak(IntPtr k) => DwmUnregisterThumbnail(k);

    [StructLayout(LayoutKind.Sequential)] struct BELLEK { public uint Boyut, Yuk; public ulong Toplam, Bos, a, b, c, d, e; }
    [DllImport("kernel32")] static extern bool GlobalMemoryStatusEx(ref BELLEK b);
    [DllImport("kernel32")] static extern bool GetSystemTimes(out long bos, out long cekirdek, out long kullanici);

    /// Bellek kullanımı yüzdesi.
    public static int Ram(out double kullanilanGb, out double toplamGb)
    {
        var b = new BELLEK { Boyut = 64 };
        GlobalMemoryStatusEx(ref b);
        (toplamGb, kullanilanGb) = (b.Toplam / 1073741824.0, (b.Toplam - b.Bos) / 1073741824.0);
        return (int)b.Yuk;
    }

    static long oncekiBos, oncekiToplam;
    /// İşlemci kullanımı yüzdesi: önceki çağrıdan bu yana (ilk çağrıda açılıştan beri).
    public static int Islemci()
    {
        GetSystemTimes(out long bos, out long cekirdek, out long kullanici);
        long toplam = cekirdek + kullanici; // çekirdek süresi boşta süreyi de içerir
        int y = toplam == oncekiToplam ? 0 : (int)Math.Round(100 - 100.0 * (bos - oncekiBos) / (toplam - oncekiToplam));
        (oncekiBos, oncekiToplam) = (bos, toplam);
        return Math.Clamp(y, 0, 100);
    }

    /// Görev çubuğu düğmesi gibi: öne getir; zaten öndeyse simge durumuna küçült.
    public static void Etkinlestir(IntPtr h)
    {
        if (GetForegroundWindow() == h) { ShowWindow(h, 6); return; }
        if (IsIconic(h)) ShowWindow(h, 9);
        SetForegroundWindow(h);
    }

    static IntPtr Cubuk => FindWindow("Shell_TrayWnd", null);

    /// Windows görev çubuğunun "otomatik gizle" durumu (1 = gizli).
    public static int CubukDurumu()
    {
        var c = new CUBUK { cb = Marshal.SizeOf<CUBUK>() };
        return (int)SHAppBarMessage(4, ref c) & 1;
    }

    /// gizle: otomatik gizlemeyi açar (pencereler tüm ekranı kullanır) ve çubuğu tümden saklar.
    // shortcut: yalnızca birincil ekranın çubuğu; ikinci ekran gelirse Shell_SecondaryTrayWnd de eklenmeli.
    public static void CubukAyarla(bool gizle, int otomatikGizle)
    {
        var c = new CUBUK { cb = Marshal.SizeOf<CUBUK>(), h = Cubuk, l = new IntPtr(gizle ? 1 : otomatikGizle) };
        SHAppBarMessage(10, ref c);
        ShowWindow(Cubuk, gizle ? 0 : 5);
    }

    /// Explorer çubuğu ara sıra geri gösteriyor (Win tuşu vb.); yeniden sakla.
    public static void CubukGizliTut() { if (IsWindowVisible(Cubuk)) ShowWindow(Cubuk, 0); }

    [ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class SesAygitlari { }
    [ComImport, Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface ISesAygitlari { [PreserveSig] int _0(); [PreserveSig] int GetDefaultAudioEndpoint(int akis, int rol, out ISesAygiti a); }
    [ComImport, Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface ISesAygiti { [PreserveSig] int Activate(in Guid iid, int baglam, IntPtr p, [MarshalAs(UnmanagedType.IUnknown)] out object o); }
    // IAudioEndpointVolume: sıra vtable sırasıdır, kullanılmayanlar yer tutucu.
    [ComImport, Guid("5CDF2C82-841E-4546-9722-0CF74078229A"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface ISesDuzeyi
    {
        [PreserveSig] int _0(); [PreserveSig] int _1(); [PreserveSig] int _2(); [PreserveSig] int _3();
        [PreserveSig] int SetMasterVolumeLevelScalar(float duzey, in Guid baglam);
        [PreserveSig] int _5();
        [PreserveSig] int GetMasterVolumeLevelScalar(out float duzey);
        [PreserveSig] int _7(); [PreserveSig] int _8(); [PreserveSig] int _9(); [PreserveSig] int _10();
        [PreserveSig] int SetMute([MarshalAs(UnmanagedType.Bool)] bool sessiz, in Guid baglam);
        [PreserveSig] int GetMute([MarshalAs(UnmanagedType.Bool)] out bool sessiz);
    }

    static ISesDuzeyi? SesUcu()
    {
        try
        {
            ((ISesAygitlari)new SesAygitlari()).GetDefaultAudioEndpoint(0, 1, out var a); // çıkış, multimedya
            a.Activate(typeof(ISesDuzeyi).GUID, 23, IntPtr.Zero, out var o);
            return (ISesDuzeyi)o;
        }
        catch { return null; }
    }

    /// Ana ses düzeyi, 0..1.
    public static double Ses
    {
        get { float v = 0; SesUcu()?.GetMasterVolumeLevelScalar(out v); return v; }
        set => SesUcu()?.SetMasterVolumeLevelScalar((float)Math.Clamp(value, 0, 1), Guid.Empty);
    }

    public static bool Sessiz
    {
        get { bool m = false; SesUcu()?.GetMute(out m); return m; }
        set => SesUcu()?.SetMute(value, Guid.Empty);
    }

    // System.Management: betik COM'u (SWbemLocator) ilk yazmadan sonra "belirtilmemiş hata" verdi, bu yol sorunsuz.
    /// Dahili ekran parlaklığı 0..100; desteklenmiyorsa (harici monitör) -1.
    public static int Parlaklik()
    {
        try
        {
            using var a = new System.Management.ManagementObjectSearcher(@"root\WMI", "SELECT CurrentBrightness FROM WmiMonitorBrightness");
            foreach (var o in a.Get()) return (byte)o["CurrentBrightness"];
        }
        catch { }
        return -1;
    }

    public static void ParlaklikAyarla(int yuzde)
    {
        try
        {
            using var a = new System.Management.ManagementObjectSearcher(@"root\WMI", "SELECT * FROM WmiMonitorBrightnessMethods");
            foreach (System.Management.ManagementObject o in a.Get()) o.InvokeMethod("WmiSetBrightness", new object[] { (uint)1, (byte)yuzde });
        }
        catch { }
    }

    [DllImport("gdi32")] static extern IntPtr CreateCompatibleDC(IntPtr dc);
    [DllImport("gdi32")] static extern IntPtr CreateCompatibleBitmap(IntPtr dc, int w, int h);
    [DllImport("gdi32")] static extern IntPtr SelectObject(IntPtr dc, IntPtr o);
    [DllImport("gdi32")] static extern bool BitBlt(IntPtr hedef, int x, int y, int w, int h, IntPtr kaynak, int kx, int ky, uint islem);
    [DllImport("gdi32")] static extern bool DeleteDC(IntPtr dc);
    [DllImport("user32")] static extern int GetSystemMetrics(int i);
    [DllImport("user32")] static extern bool RegisterHotKey(IntPtr h, int id, uint degistirici, uint tus);

    /// Birincil ekranın o anki görüntüsü (gerçek piksel çözünürlüğünde).
    public static BitmapSource EkranYakala()
    {
        int w = GetSystemMetrics(0), h = GetSystemMetrics(1);
        IntPtr ekr = GetDC(IntPtr.Zero), dc = CreateCompatibleDC(ekr), bm = CreateCompatibleBitmap(ekr, w, h), eski = SelectObject(dc, bm);
        BitBlt(dc, 0, 0, w, h, ekr, 0, 0, 0x40CC0020); // SRCCOPY | CAPTUREBLT (saydam pencereler de)
        SelectObject(dc, eski);
        var k = System.Windows.Interop.Imaging.CreateBitmapSourceFromHBitmap(bm, IntPtr.Zero, Int32Rect.Empty, BitmapSizeOptions.FromEmptyOptions());
        k.Freeze();
        DeleteObject(bm); DeleteDC(dc); ReleaseDC(IntPtr.Zero, ekr);
        return k;
    }

    /// PrtSc tuşunu bu iş parçacığına bağlar (WM_HOTKEY). Windows tuşu kendi aracına ayırmışsa false.
    public static bool PrtScKaydet() => RegisterHotKey(IntPtr.Zero, 1, 0x4000 /* tekrar etme */, 0x2C);
    /// Ctrl+Alt+R: son komutu tekrarla (WM_HOTKEY kimliği 2).
    public static bool TekrarKaydet() => RegisterHotKey(IntPtr.Zero, 2, 0x4000 | 0x2 | 0x1, 0x52);

    /// Exe'nin durduğu klasör: ayar dosyaları burada. (Taşınabilir tek dosyada AppContext.BaseDirectory geçici klasörü gösterir.)
    public static string Klasor => System.IO.Path.GetDirectoryName(Environment.ProcessPath) ?? AppContext.BaseDirectory;

    [DllImport("shell32")] static extern int SHGetKnownFolderPath(in Guid kimlik, int bayrak, IntPtr belirtec, out IntPtr yol);
    public static string? BilinenKlasor(Guid kimlik)
    {
        if (SHGetKnownFolderPath(kimlik, 0, IntPtr.Zero, out var p) != 0) return null;
        var s = Marshal.PtrToStringUni(p);
        Marshal.FreeCoTaskMem(p);
        return s;
    }

    [DllImport("user32")] static extern int GetGuiResources(IntPtr islem, int tur);

    /// Bellek tanısı (--bellek): yönetilen yığın, çalışma zamanının ayırdığı, işlemin özel belleği, çöp toplama sayıları, tanıtıcılar.
    public static string BellekSatiri()
    {
        using var p = System.Diagnostics.Process.GetCurrentProcess();
        var g = GC.GetGCMemoryInfo();
        double mb = 1048576.0;
        return string.Create(System.Globalization.CultureInfo.InvariantCulture,
            $"{DateTime.Now:HH:mm:ss} ozel={p.PrivateMemorySize64 / mb:0} calisma={p.WorkingSet64 / mb:0} yonetilen={GC.GetTotalMemory(false) / mb:0.0} ayrilan={g.TotalCommittedBytes / mb:0} gc={GC.CollectionCount(0)}/{GC.CollectionCount(1)}/{GC.CollectionCount(2)} tanitici={p.HandleCount} gdi={GetGuiResources(p.Handle, 0)} user={GetGuiResources(p.Handle, 1)}");
    }

    static Dictionary<int, long> oncekiSureler = new();
    static DateTime oncekiOlcum;

    /// En çok tüketen uygulamalar, ada göre toplanmış (bir tarayıcının bütün işlemleri tek satır).
    /// RAM: MB (özel bellek). İşlemci: bir önceki çağrıdan bu yana yüzde; ilk çağrıda boş döner.
    /// Yaklaşık 80 ms sürer: yalnız ipucu açıkken ve arka planda çağır.
    public static List<(string Ad, double Deger)> EnCok(bool islemci, int n = 5)
    {
        var simdi = DateTime.UtcNow;
        var sureler = new Dictionary<int, long>();
        var toplam = new Dictionary<string, double>();
        foreach (var p in System.Diagnostics.Process.GetProcesses())
            using (p)
                try
                {
                    double d;
                    if (islemci)
                    {
                        long t = p.TotalProcessorTime.Ticks; // yetkili sistem işlemlerinde fırlatır: onlar listede olmaz
                        sureler[p.Id] = t;
                        if (!oncekiSureler.TryGetValue(p.Id, out long once)) continue;
                        d = t - once;
                    }
                    else d = p.PrivateMemorySize64 / 1048576.0;
                    toplam[p.ProcessName] = toplam.GetValueOrDefault(p.ProcessName) + d;
                }
                catch { }
        if (islemci)
        {
            double gecen = Math.Max(1, (simdi - oncekiOlcum).Ticks) * Environment.ProcessorCount;
            foreach (var k in toplam.Keys.ToList()) toplam[k] = toplam[k] / gecen * 100;
            (oncekiSureler, oncekiOlcum) = (sureler, simdi);
        }
        return toplam.Where(k => k.Value > 0).OrderByDescending(k => k.Value).Take(n).Select(k => (k.Key, k.Value)).ToList();
    }

    public static int DuzSayisi, CarpilmisSayisi; // tanı: --simge

    /// Dosya, kısayol ya da "shell:AppsFolder\..." öğesinin simgesi.
    /// İşi kendi STA iş parçacığında çalıştırır (kabuk ve dosya işlemleri arayüzü dondurmasın).
    public static Task<T> Sta<T>(Func<T> is_)
    {
        var t = new TaskCompletionSource<T>();
        var th = new Thread(() => { try { t.SetResult(is_()); } catch (Exception h) { t.SetException(h); } }) { IsBackground = true };
        th.SetApartmentState(ApartmentState.STA);
        th.Start();
        return t.Task;
    }

    static System.Windows.Threading.Dispatcher? kabukIs;
    /// Kabuk eklentileri için tek, ileti döngülü STA iş parçacığı: sağ tık menüsü orada kurulur ve komutu orada çalışır;
    /// yavaş bir eklenti (antivirüs, bulut) pencereyi dondurmaz. Arayüz iş parçacığından çağrılır.
    public static Task<T> Kabukta<T>(Func<T> is_)
    {
        if (kabukIs == null)
        {
            using var hazir = new ManualResetEventSlim();
            var th = new Thread(() => { kabukIs = System.Windows.Threading.Dispatcher.CurrentDispatcher; hazir.Set(); System.Windows.Threading.Dispatcher.Run(); }) { IsBackground = true };
            th.SetApartmentState(ApartmentState.STA);
            th.Start();
            hazir.Wait();
        }
        return kabukIs!.InvokeAsync(is_).Task;
    }

    /// Başkasına ait bir HBITMAP'i (silmeden) resme çevirir; alfa kanalı boşsa opak sayar.
    public static ImageSource? BitEslem(IntPtr hbm)
    {
        try
        {
            if (GetObject(hbm, Marshal.SizeOf<BITMAP>(), out var b) == 0 || b.W <= 0 || b.H <= 0 || b.W > 256 || b.H > 256) return null;
            int satir = b.W * 4;
            var px = new byte[satir * b.H];
            var bi = new int[10];
            (bi[0], bi[1], bi[2], bi[3]) = (40, b.W, -b.H, 1 | 32 << 16);
            var dc = GetDC(IntPtr.Zero);
            int okunan = GetDIBits(dc, hbm, 0, b.H, px, bi, 0);
            ReleaseDC(IntPtr.Zero, dc);
            if (okunan != b.H) return null;
            bool alfa = false;
            for (int n = 3; n < px.Length && !alfa; n += 4) alfa = px[n] != 0;
            if (!alfa) for (int n = 3; n < px.Length; n += 4) px[n] = 255;
            var kaynak = BitmapSource.Create(b.W, b.H, 96, 96, PixelFormats.Pbgra32, null, px, satir);
            kaynak.Freeze();
            return kaynak;
        }
        catch { return null; }
    }

    /// kucukResim: varsa içeriğin küçük resmi (fotoğraf, video, PDF…), yoksa simge.
    public static ImageSource? Simge(string yol, int boyut, bool kucukResim = false)
    {
        try
        {
            if (SHCreateItemFromParsingName(yol, IntPtr.Zero, typeof(IResimFabrikasi).GUID, out var f) != 0 || f == null) return null;
            if (f.GetImage(new BOYUT { W = boyut, H = boyut }, kucukResim ? 0 : 4 /* yalnız simge */, out var hbm) != 0) return null;
            try
            {
                GetObject(hbm, Marshal.SizeOf<BITMAP>(), out var b);
                // Bitleri GetDIBits ile, üstten-alta isteyerek oku: kabuk kimi simgeyi alttan-üste, kimini üstten-alta
                // veriyor ve ham belleği okuyunca bazıları baş aşağı çıkıyordu. (CreateBitmapSourceFromHBitmap alfayı atıyor.)
                int satir = b.W * 4;
                var px = new byte[satir * b.H];
                var bi = new int[10]; // BITMAPINFOHEADER: boyut, en, -boy (üstten-alta), düzlem|bit, sıkıştırma yok
                (bi[0], bi[1], bi[2], bi[3]) = (40, b.W, -b.H, 1 | 32 << 16);
                var dc = GetDC(IntPtr.Zero);
                int okunan = GetDIBits(dc, hbm, 0, b.H, px, bi, 0);
                ReleaseDC(IntPtr.Zero, dc);
                if (okunan != b.H) return null;
                // Yalnız küçük boyutu olan simgeyi kabuk, ince bir kare çerçevenin ortasına koyar:
                // kenar ortaları dolu, hemen içi boşsa çerçevedir; küçük boyutu iste.
                int Alfa(int x, int y) => px[y * satir + x * 4 + 3];
                if (!kucukResim && boyut > 48 && b.W > 16 && Alfa(b.W / 2, 0) > 0 && Alfa(0, b.H / 2) > 0 && Alfa(b.W / 2, 4) == 0 && Alfa(4, b.H / 2) == 0)
                    return Simge(yol, 48);
                // Windows kabuğu simgeyi kimi zaman önceden çarpılmış, kimi zaman düz alfayla veriyor. Düz alfayı
                // "önceden çarpılmış" diye çizince kenarlarda parlak, tırtıklı bir saçak oluşuyor.
                // Renk kanalı alfadan büyükse veri önceden çarpılmış olamaz.
                // Bazı küçük resimler alfa kanalı boş (hep 0) gelir: opak say.
                if (kucukResim && !px.Where((_, n) => n % 4 == 3).Any(a => a != 0)) for (int n = 3; n < px.Length; n += 4) px[n] = 255;
                bool duz = false;
                for (int n = 0; n < px.Length && !duz; n += 4) duz = px[n] > px[n + 3] || px[n + 1] > px[n + 3] || px[n + 2] > px[n + 3];
                if (duz) DuzSayisi++; else CarpilmisSayisi++;
                var kaynak = BitmapSource.Create(b.W, b.H, 96, 96, duz ? PixelFormats.Bgra32 : PixelFormats.Pbgra32, null, px, satir);
                kaynak.Freeze();
                return kaynak;
            }
            finally { DeleteObject(hbm); }
        }
        catch { return null; }
    }
}
