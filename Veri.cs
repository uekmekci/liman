using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Net.Http;
using System.Text.Json;
using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using Windows.Devices.Geolocation;
using Windows.Media.Control;

namespace WinBarDesktop;

/// Exe: çalışan pencereyle eşleştirmek için hedef program; Pencere: açıksa penceresi; Alt: ikinci satır.
public record Uyg(string Ad, string Yol, ImageSource? Simge, string Exe = "", IntPtr Pencere = default, string Alt = "")
{
    public bool Acik => Pencere != IntPtr.Zero;
    public bool Kapali => !Acik; // ipucu yalnız kapalı uygulamada; açıkta önizleme çıkar
}

/// Başlatıcıdaki uygulama grubu (klasör).
public record Grup(string Ad, List<Uyg> Uygulamalar)
{
    public IEnumerable<Uyg> Ilk4 => Uygulamalar.Take(4);
}

/// Gruplar exe yanındaki gruplar.txt'de durur: her satır "Ad=yol1|yol2".
static class Gruplar
{
    public static readonly List<Grup> Liste = new();
    static string Dosya => Path.Combine(Sistem.Klasor, "gruplar.txt");

    // İlk açılışta ada bakarak doldurulan başlangıç grupları; sonrası kullanıcının.
    static readonly (string Ad, string[] Anahtar)[] Tohum =
    {
        ("Yapay zekâ", new[] { "ChatGPT", "Claude", "Copilot", "Ollama", "Gemini" }),
        ("Geliştirici", new[] { "Visual Studio", "Android Studio", "Unity", "Git ", "Docker", "PowerShell", "Terminal", "Python", "Node.js", "Blender" }),
        ("İnternet", new[] { "Chrome", "Edge", "Firefox", "WhatsApp", "Telegram", "Zoom", "Teams", "Outlook", "Drive" }),
        ("Ofis", new[] { "Word", "Excel", "PowerPoint", "OneNote", "PDF", "Not Defteri", "Notepad", "Yapışkan" }),
        ("Medya", new[] { "Spotify", "VLC", "Medya", "Media", "Fotoğraflar", "Photos", "Paint", "Kamera", "Ses Kaydedici", "Ekran Alıntısı" }),
        ("Oyun", new[] { "Steam", "Xbox", "Solitaire", "Play Games", "Epic" }),
        ("Araçlar", new[] { "Ayarlar", "Hesap Makinesi", "Denetim Masası", "Dosya Gezgini", "Görev Yöneticisi", "Saat", "Büyüteç" }),
    };

    public static void Yukle(List<Uyg> tumu)
    {
        Liste.Clear();
        try
        {
            if (File.Exists(Dosya))
            {
                var yoldan = tumu.GroupBy(u => u.Yol).ToDictionary(g => g.Key, g => g.First());
                foreach (var satir in File.ReadAllLines(Dosya))
                {
                    var p = satir.Split('=', 2);
                    if (p.Length == 2) Liste.Add(new Grup(p[0], p[1].Split('|').Where(yoldan.ContainsKey).Select(y => yoldan[y]).ToList()));
                }
                return;
            }
        }
        catch { }
        foreach (var (ad, anahtar) in Tohum)
        {
            var u = tumu.Where(x => anahtar.Any(k => x.Ad.Contains(k, StringComparison.OrdinalIgnoreCase))).ToList();
            if (u.Count > 0) Liste.Add(new Grup(ad, u));
        }
        Kaydet();
    }

    public static void Kaydet()
    {
        Liste.RemoveAll(g => g.Uygulamalar.Count == 0);
        try { File.WriteAllLines(Dosya, Liste.Select(g => g.Ad + "=" + string.Join("|", g.Uygulamalar.Select(u => u.Yol)))); } catch { }
    }
}

/// Denetim merkezindeki kısayollar (kilitle, ekran görüntüsü, hesap makinesi…). Bara da sabitlenebilir; yolu "wbd:<kimlik>".
static class Kisayol
{
    public const string On = "wbd:";
    static readonly (string K, string Ad, string Glif, string Renk, string Exe, string Arg)[] Liste =
    {
        ("kilit", "Kilitle", "\uE72E", "#5E6B7D", "rundll32.exe", "user32.dll,LockWorkStation"),
        ("ekran", "Ekran görüntüsü", "\uE722", "#0A84FF", "", ""),
        ("hesap", "Hesap Makinesi", "\uE8EF", "#F2700F", "", ""),
        ("yansit", "Yansıt", "\uE7F4", "#2A9D8F", "DisplaySwitch.exe", ""),
        ("gece", "Gece ışığı", "\uE708", "#7B5BD6", "explorer.exe", "ms-settings:nightlight"),
        ("ayar", "Ayarlar", "\uE713", "#6C757D", "explorer.exe", "ms-settings:"),
        ("tekrar", "Son komutu tekrarla", "\uE8EE", "#34A853", "", ""),
        ("dosya", "Dosyalar", "\uE8B7", "#E0A32E", "", ""),
    };
    static readonly Dictionary<string, Uyg> onbellek = new();

    public static bool Mi(string yol) => yol.StartsWith(On);

    public static Uyg Uyg(string yol)
    {
        if (onbellek.TryGetValue(yol, out var u)) return u;
        var k = Liste.FirstOrDefault(x => On + x.K == yol);
        return onbellek[yol] = k.K == null ? new Uyg(yol, yol, null) : new Uyg(k.Ad, yol, k.K == "hesap" ? Hesap.Simge : Simge(k.Glif, k.Renk));
    }

    public static async void Ac(string yol)
    {
        var k = Liste.FirstOrDefault(x => On + x.K == yol);
        if (k.K == "tekrar") { if (Uygulamalar.Son is { } son) Uygulamalar.Ac(son); }
        else if (k.K == "hesap") Hesap.Ac();
        else if (k.K == "dosya") Dosya.Ac();
        else if (k.K == "ekran") { await Task.Delay(200); Yakala.Baslat(); } // açık panel ekrandan kalksın
        else if (k.K != null) try { Process.Start(k.Exe, k.Arg); } catch { }
    }

    // Renkli yuvarlak kare üstünde beyaz simge (simge yazı tipinden).
    static ImageSource Simge(string glif, string renk)
    {
        var g = new DrawingGroup();
        g.Children.Add(new GeometryDrawing((Brush)new BrushConverter().ConvertFromString(renk)!, null, new RectangleGeometry(new Rect(4, 4, 88, 88), 22, 22)));
        var yazi = new FormattedText(glif, CultureInfo.InvariantCulture, FlowDirection.LeftToRight,
            new Typeface(new FontFamily("Segoe Fluent Icons, Segoe MDL2 Assets"), FontStyles.Normal, FontWeights.Normal, FontStretches.Normal), 46, Brushes.White, 1);
        var sekil = yazi.BuildGeometry(new Point());
        sekil.Transform = new TranslateTransform(48 - sekil.Bounds.X - sekil.Bounds.Width / 2, 48 - sekil.Bounds.Y - sekil.Bounds.Height / 2);
        g.Children.Add(new GeometryDrawing(Brushes.White, null, sekil));
        var d = new DrawingImage(g);
        d.Freeze();
        return d;
    }
}

static class Uygulamalar
{
    /// Rıhtıma sabitlenmiş uygulamalar. Exe yanındaki sabit.txt'de durur (satır: "Ad|yol");
    /// dosya yoksa bir kez Windows görev çubuğunun sabitlediklerinden doldurulur.
    /// Bardaki klasörler (Android'deki gibi): klasör öğesinin yolu → içindeki uygulamalar. sabit.txt'de klasör satırının
    /// ardından ">Ad|yol" satırları olarak durur.
    public static readonly Dictionary<string, List<Uyg>> Klasor = new();
    public const string KlasorOn = Kisayol.On + "klasor:";
    public static bool KlasorMu(Uyg u) => u.Yol.StartsWith(KlasorOn);
    public static readonly List<Uyg> Sabit = Oku();
    public static event Action? SabitDegisti;
    static string SabitDosya => Path.Combine(Sistem.Klasor, "sabit.txt");
    const string Baslat = @"shell:AppsFolder\";

    static List<Uyg> Oku()
    {
        try
        {
            if (File.Exists(SabitDosya))
                return Coz(File.ReadAllLines(SabitDosya));
        }
        catch { }
        var kl = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData),
            @"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar");
        var l = Directory.Exists(kl) ? Directory.GetFiles(kl, "*.lnk").Select(f => Ogeden(Path.GetFileNameWithoutExtension(f), f)).ToList() : new List<Uyg>();
        Yaz(l);
        return l;
    }

    public static List<Uyg> Coz(IEnumerable<string> satirlar)
    {
        var l = new List<Uyg>();
        foreach (var x in satirlar)
        {
            bool uye = x.StartsWith('>');
            var p = x.TrimStart('>').Replace("liman:", Kisayol.On).Split('|', 2);
            if (p.Length != 2) continue;
            if (!uye) { l.Add(Ogeden(p[0], p[1])); if (KlasorMu(l[^1])) Klasor[p[1]] = new(); }
            else if (l.Count > 0 && Klasor.TryGetValue(l[^1].Yol, out var k)) k.Add(Ogeden(p[0], p[1]));
        }
        l.RemoveAll(u => KlasorMu(u) && Klasor[u.Yol].Count == 0);
        for (int i = 0; i < l.Count; i++) if (KlasorMu(l[i])) l[i] = l[i] with { Simge = KlasorSimge(Klasor[l[i].Yol]) };
        return l;
    }

    public static IEnumerable<string> Satirlar(List<Uyg> l) =>
        l.SelectMany(u => new[] { u.Ad + "|" + u.Yol }.Concat(Klasor.TryGetValue(u.Yol, out var k) ? k.Select(x => ">" + x.Ad + "|" + x.Yol) : Array.Empty<string>()));

    static void Yaz(List<Uyg> l) { try { File.WriteAllLines(SabitDosya, Satirlar(l)); } catch { } }

    // Klasör simgesi: yarı saydam karo üstünde ilk dört uygulamanın simgesi.
    static ImageSource KlasorSimge(List<Uyg> ic)
    {
        var g = new DrawingGroup();
        g.Children.Add(new GeometryDrawing(new SolidColorBrush(Color.FromArgb(0x55, 255, 255, 255)), null, new RectangleGeometry(new Rect(4, 4, 88, 88), 22, 22)));
        for (int i = 0; i < Math.Min(4, ic.Count); i++)
            if (ic[i].Simge != null) g.Children.Add(new ImageDrawing(ic[i].Simge, new Rect(14 + i % 2 * 36, 14 + i / 2 * 36, 32, 32)));
        var d = new DrawingImage(g);
        d.Freeze();
        return d;
    }

    /// k'yi klasöre koyar; klasor null ise k'nin yerinde yeni klasör açar. Klasör klasöre girmez.
    public static void KlasoreEkle(Uyg k, Uyg? klasor)
    {
        if (KlasorMu(k)) return;
        int i = Sabit.FindIndex(x => Ayni(x, k));
        var oge = i >= 0 ? Sabit[i] : Ogeden(k.Ad, k.Yol);
        if (klasor == null)
        {
            int n = 1;
            while (Klasor.ContainsKey(KlasorOn + n)) n++;
            klasor = new Uyg("Klasör " + n, KlasorOn + n, null);
            Klasor[klasor.Yol] = new();
            if (i >= 0) Sabit[i] = klasor; else Sabit.Add(klasor);
        }
        else if (i >= 0) Sabit.RemoveAt(i);
        if (!Klasor[klasor.Yol].Any(x => Ayni(x, oge))) Klasor[klasor.Yol].Add(oge);
        KlasorYenile(klasor.Yol);
    }

    /// k'yi klasörden çıkarıp barda klasörün sağına koyar; k null ise klasörü dağıtır. Boşalan klasör kalkar.
    public static void KlasordenCikar(Uyg klasor, Uyg? k)
    {
        var ic = Klasor[klasor.Yol];
        var cikan = k == null ? ic.ToList() : ic.Where(x => Ayni(x, k)).ToList();
        ic.RemoveAll(cikan.Contains);
        Sabit.InsertRange(Sabit.FindIndex(x => x.Yol == klasor.Yol) + 1, cikan);
        KlasorYenile(klasor.Yol);
    }

    public static void KlasorAd(string yol, string ad)
    {
        int i = Sabit.FindIndex(x => x.Yol == yol);
        if (i < 0) return;
        Sabit[i] = Sabit[i] with { Ad = ad.Replace("|", " ") }; // "|" dosyada ayraç
        Yaz(Sabit);
        SabitDegisti?.Invoke();
    }

    static void KlasorYenile(string yol)
    {
        int i = Sabit.FindIndex(x => x.Yol == yol);
        if (Klasor[yol].Count == 0) { Sabit.RemoveAt(i); Klasor.Remove(yol); }
        else Sabit[i] = Sabit[i] with { Simge = KlasorSimge(Klasor[yol]) };
        Yaz(Sabit);
        SabitDegisti?.Invoke();
    }

    /// Yol: kısayol (.lnk), program dosyası ya da Başlat menüsü öğesi. Exe bulunursa açıkken barda eşleşir (nokta, önizleme).
    static Uyg Ogeden(string ad, string yol)
    {
        if (yol.StartsWith(KlasorOn)) return new Uyg(ad, yol, null);
        if (Kisayol.Mi(yol)) return Kisayol.Uyg(yol);
        string exe = yol;
        try
        {
            if (yol.EndsWith(".lnk", StringComparison.OrdinalIgnoreCase))
            {
                dynamic ws = Activator.CreateInstance(Type.GetTypeFromProgID("WScript.Shell")!)!;
                exe = ws.CreateShortcut(yol).TargetPath;
            }
            else if (yol.StartsWith(Baslat, StringComparison.OrdinalIgnoreCase))
            {
                // Masaüstü programlarının Başlat kimliği çoğu kez "{klasör kimliği}\alt\yol.exe" biçimindedir.
                // shortcut: mağaza uygulamaları ve kimliği yol olmayanlar (Chrome gibi) çözülmez; açıkken barda ayrı simge olur.
                exe = yol[Baslat.Length..];
                if (exe.StartsWith('{') && exe.IndexOf('}') is > 0 and var k && Guid.TryParse(exe[..(k + 1)], out var kimlik)
                    && Sistem.BilinenKlasor(kimlik) is { } kok) exe = kok + exe[(k + 1)..];
            }
        }
        catch { }
        bool var = File.Exists(exe);
        // Hedefin simgesi: kısayolun kendisinde ok işareti çıkıyor.
        return new Uyg(ad, yol, Sistem.Simge(var ? exe : yol, 96), var ? exe : "");
    }

    static bool Ayni(Uyg a, Uyg b) => a.Yol == b.Yol || a.Exe != "" && string.Equals(a.Exe, b.Exe, StringComparison.OrdinalIgnoreCase);
    public static bool Sabitli(Uyg u) => Sabit.Any(x => Ayni(x, u));

    /// Sürükle-bırak: k öğesini hedefin yerine koyar (sabitli değilse oraya sabitler); hedef sabitli değilse sona.
    public static void Tasi(List<Uyg> l, Uyg k, Uyg? hedef)
    {
        int h = hedef == null ? -1 : l.FindIndex(x => Ayni(x, hedef)), i = l.FindIndex(x => Ayni(x, k));
        if (i >= 0 && i == h) return;
        var oge = i >= 0 ? l[i] : k;
        if (i >= 0) l.RemoveAt(i);
        if (h < 0) l.Add(oge); else l.Insert(Math.Min(h, l.Count), oge); // hedefin eski sırası: soldan gelen sağına, sağdan gelen soluna düşer
    }

    public static void Tasi(Uyg k, Uyg? hedef)
    {
        Tasi(Sabit, Sabit.Any(x => Ayni(x, k)) ? k : Ogeden(k.Ad, k.Yol), hedef);
        Yaz(Sabit);
        SabitDegisti?.Invoke();
    }

    public static void SabitDegistir(Uyg u)
    {
        if (Sabitli(u)) Sabit.RemoveAll(x => Ayni(x, u));
        else Sabit.Add(Ogeden(u.Ad, u.Yol));
        Yaz(Sabit);
        SabitDegisti?.Invoke();
    }

    static readonly Dictionary<string, Uyg> calisanlar = new(StringComparer.OrdinalIgnoreCase);

    /// Sabitlenmemiş ama açık bir program için rıhtım öğesi.
    public static Uyg Calisan(string exe, IntPtr pencere)
    {
        if (!calisanlar.TryGetValue(exe, out var u))
        {
            string? ad = null;
            try { ad = FileVersionInfo.GetVersionInfo(exe).FileDescription; } catch { }
            calisanlar[exe] = u = new Uyg(string.IsNullOrWhiteSpace(ad) ? Path.GetFileNameWithoutExtension(exe) : ad, exe, Sistem.Simge(exe, 96), exe);
        }
        return u with { Pencere = pencere };
    }

    /// Başlat menüsündeki tüm uygulamalar (mağaza uygulamaları dahil); arka planda yükler.
    public static void TumuYukle(Action<List<Uyg>> bitti)
    {
        var t = new Thread(() =>
        {
            var l = new List<Uyg>();
            try
            {
                dynamic kabuk = Activator.CreateInstance(Type.GetTypeFromProgID("Shell.Application")!)!;
                foreach (dynamic o in kabuk.NameSpace("shell:AppsFolder").Items())
                {
                    string ad = o.Name, yol = "shell:AppsFolder\\" + (string)o.Path;
                    l.Add(new Uyg(ad, yol, Sistem.Simge(yol, 96)));
                }
            }
            catch { }
            l.Sort((a, b) => string.Compare(a.Ad, b.Ad, StringComparison.CurrentCultureIgnoreCase));
            Application.Current.Dispatcher.Invoke(() => bitti(l));
        });
        t.SetApartmentState(ApartmentState.STA);
        t.IsBackground = true;
        t.Start();
    }

    public static List<Uyg> SonDosyalar()
    {
        try
        {
            return new DirectoryInfo(Environment.GetFolderPath(Environment.SpecialFolder.Recent)).GetFiles("*.lnk")
                .Where(f => Path.HasExtension(Path.GetFileNameWithoutExtension(f.Name))) // klasör kısayollarını ele
                .OrderByDescending(f => f.LastWriteTime).Take(4)
                .Select(f => new Uyg(Path.GetFileNameWithoutExtension(f.Name), f.FullName, Sistem.Simge(f.FullName, 64), Alt: f.LastWriteTime.ToString("d MMM HH:mm", Bicim.Tr))).ToList();
        }
        catch { return new(); }
    }

    static readonly string SonDosya = Path.Combine(Sistem.Klasor, "son.txt");
    /// En son çalıştırılan komut (uygulama, dosya ya da kısayol); "tekrarla" bunu yeniden açar. Açılışlar arasında son.txt'de durur.
    public static string? Son = File.Exists(SonDosya) ? File.ReadAllText(SonDosya).Trim() is { Length: > 0 } y ? y : null : null;

    public static void Ac(string yol)
    {
        if (yol != Kisayol.On + "tekrar" && yol != Son) { Son = yol; try { File.WriteAllText(SonDosya, yol); } catch { } }
        if (Kisayol.Mi(yol)) { Kisayol.Ac(yol); return; }
        try
        {
            if (yol.StartsWith("shell:")) Process.Start("explorer.exe", yol);
            else Process.Start(new ProcessStartInfo(yol) { UseShellExecute = true });
        }
        catch { }
    }
}

/// Sistemde o an çalan parça (Spotify, tarayıcı, ...).
static class Medya
{
    static GlobalSystemMediaTransportControlsSessionManager? y;
    public static bool Var, Caliyor;
    public static string Baslik = "", Sanatci = "";
    public static ImageSource? Kapak;
    public static TimeSpan Konum, Sure;

    static GlobalSystemMediaTransportControlsSession? oturum;
    static volatile bool oturumDegisti = true, parcaDegisti;

    /// Her saniye çağrılır. Parça bilgisi (ad, sanatçı, kapak) yalnız Windows "değişti" dediğinde istenir:
    /// her istek kapak resmini bu işleme paylaşımlı bellek olarak eşliyor ve bu bellek çöp toplayıcı çalışana
    /// kadar geri verilmiyor; saniyede bir istemek müzik çalarken yüzlerce MB biriktiriyordu.
    public static async Task Yenile()
    {
        if (App.Tanitim) return;
        try
        {
            if (y == null)
            {
                y = await GlobalSystemMediaTransportControlsSessionManager.RequestAsync();
                y.CurrentSessionChanged += (_, _) => oturumDegisti = true;
            }
            if (oturumDegisti)
            {
                oturumDegisti = false;
                oturum = y.GetCurrentSession();
                if (oturum != null) oturum.MediaPropertiesChanged += (_, _) => parcaDegisti = true;
                parcaDegisti = true;
            }
            var o = oturum;
            if (o == null) { Var = false; Baslik = ""; return; }
            Caliyor = o.GetPlaybackInfo().PlaybackStatus == GlobalSystemMediaTransportControlsSessionPlaybackStatus.Playing;
            var z = o.GetTimelineProperties();
            Sure = z.EndTime - z.StartTime;
            // Uygulamalar konumu seyrek bildirir; çalıyorsa son bildirimden bu yana geçen süreyi ekle.
            Konum = z.Position + (Caliyor && Sure > TimeSpan.Zero ? DateTimeOffset.Now - z.LastUpdatedTime : TimeSpan.Zero);
            if (Konum > Sure) Konum = Sure;
            if (!parcaDegisti) return;
            parcaDegisti = false;
            var p = await o.TryGetMediaPropertiesAsync();
            Var = !string.IsNullOrEmpty(p.Title);
            (Baslik, Sanatci) = (p.Title, p.Artist);
            Kapak = null;
            if (p.Thumbnail != null)
            {
                using var akis = (await p.Thumbnail.OpenReadAsync()).AsStreamForRead();
                var ms = new MemoryStream();
                await akis.CopyToAsync(ms);
                ms.Position = 0;
                var b = new BitmapImage();
                b.BeginInit(); b.CacheOption = BitmapCacheOption.OnLoad; b.DecodePixelWidth = 96; b.StreamSource = ms; b.EndInit();
                b.Freeze();
                Kapak = b;
            }
            GC.Collect(); // parça başına bir kez: eşlenen kapak belleğini hemen geri ver
        }
        catch { oturumDegisti = true; } // oturum kapanmış olabilir; sonraki saniyede yeniden al
    }

    /// -1 önceki, 0 çal/duraklat, 1 sonraki
    public static async void Komut(int k)
    {
        try
        {
            var o = y?.GetCurrentSession();
            if (o == null) return;
            if (k == 0) await o.TryTogglePlayPauseAsync();
            else if (k > 0) await o.TrySkipNextAsync();
            else await o.TrySkipPreviousAsync();
        }
        catch { }
    }
}

/// Open-Meteo'dan hava durumu (anahtar gerektirmez). Konum sırası: exe yanındaki sehir.txt, Windows konum servisi, İstanbul.
static class HavaVeri
{
    static readonly HttpClient ag = new() { Timeout = TimeSpan.FromSeconds(10) };
    static string? konum; // "latitude=..&longitude=.."
    public static bool Hazir;
    public static string Sehir = "İstanbul";
    public static double Sicaklik, Min, Max;
    public static int Kod;
    public static (int Saat, double Derece)[] Saatlik = [];
    public static List<(DateTime Gun, int Kod, double Min, double Max, int Yagis)> Gunler = new();

    static string SehirDosya => Path.Combine(Sistem.Klasor, "sehir.txt");
    /// Elle yazılmış şehir; boşsa konum servisi kullanılıyor.
    public static string SehirAyari { get { try { return File.ReadAllText(SehirDosya).Trim(); } catch { return ""; } } }

    public static Task SehirAyarla(string ad)
    {
        try { if (ad == "") File.Delete(SehirDosya); else File.WriteAllText(SehirDosya, ad); } catch { }
        konum = null; // yeniden çöz
        return Yenile();
    }

    public static async Task Yenile()
    {
        try
        {
            if (konum == null)
            {
                var dosya = Path.Combine(Sistem.Klasor, "sehir.txt");
                if (File.Exists(dosya)) await AdIle(File.ReadAllText(dosya).Trim());
                else if (!await Cihazdan()) await AdIle("Istanbul");
            }
            Coz(await ag.GetStringAsync("https://api.open-meteo.com/v1/forecast?" + konum +
                "&current=temperature_2m,weather_code&hourly=temperature_2m&daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max&timezone=auto&forecast_days=14"));
        }
        catch { }
    }

    static async Task AdIle(string ad)
    {
        var j = await ag.GetStringAsync("https://geocoding-api.open-meteo.com/v1/search?count=1&language=tr&name=" + Uri.EscapeDataString(ad));
        var s = JsonDocument.Parse(j).RootElement.GetProperty("results")[0];
        Sehir = s.GetProperty("name").GetString() ?? ad;
        konum = string.Create(CultureInfo.InvariantCulture, $"latitude={s.GetProperty("latitude").GetDouble()}&longitude={s.GetProperty("longitude").GetDouble()}");
    }

    /// Windows konum servisinden (Ayarlar > Gizlilik > Konum açık olmalı). Kapalıysa false.
    public static async Task<bool> Cihazdan()
    {
        try
        {
            if (await Geolocator.RequestAccessAsync() != GeolocationAccessStatus.Allowed) return false;
            var p = (await new Geolocator().GetGeopositionAsync()).Coordinate.Point.Position;
            // Hava için ~1 km yeter; tam konumu dışarı gönderme.
            konum = string.Create(CultureInfo.InvariantCulture, $"latitude={p.Latitude:0.00}&longitude={p.Longitude:0.00}");
            Sehir = "Konumum";
            try
            {
                // Windows'un kendi adres servisi anahtar istiyor; koordinattan şehir adını BigDataCloud verir (anahtarsız).
                var a = JsonDocument.Parse(await ag.GetStringAsync("https://api.bigdatacloud.net/data/reverse-geocode-client?localityLanguage=tr&" + konum)).RootElement;
                Sehir = new[] { "city", "locality", "principalSubdivision" }.Select(k => a.GetProperty(k).GetString()).First(x => !string.IsNullOrEmpty(x))!;
            }
            catch { }
            return true;
        }
        catch { return false; }
    }

    public static void Coz(string json)
    {
        var k = JsonDocument.Parse(json).RootElement;
        var c = k.GetProperty("current");
        Sicaklik = c.GetProperty("temperature_2m").GetDouble();
        Kod = c.GetProperty("weather_code").GetInt32();
        // Sınama kancası: KABUK_HAVA=63 gibi bir WMO koduyla animasyonu zorla.
        if (int.TryParse(Environment.GetEnvironmentVariable("KABUK_HAVA"), out int zorla)) Kod = zorla;
        var simdi = c.GetProperty("time").GetString()![..13]; // yyyy-MM-ddTHH
        var z = k.GetProperty("hourly").GetProperty("time").EnumerateArray().Select(e => e.GetString()!).ToList();
        var t = k.GetProperty("hourly").GetProperty("temperature_2m").EnumerateArray().Select(e => e.GetDouble()).ToList();
        int i = Math.Max(0, z.FindIndex(s => s.StartsWith(simdi)));
        Saatlik = Enumerable.Range(i, Math.Min(5, z.Count - i)).Select(n => (int.Parse(z[n].Substring(11, 2)), t[n])).ToArray();
        var g = k.GetProperty("daily");
        Max = g.GetProperty("temperature_2m_max")[0].GetDouble();
        Min = g.GetProperty("temperature_2m_min")[0].GetDouble();
        Gunler = new();
        if (g.TryGetProperty("time", out var gt) && g.TryGetProperty("weather_code", out var gk))
            for (int n = 0; n < gt.GetArrayLength(); n++)
            {
                // yağış olasılığı uzak günlerde null gelebiliyor
                int yagis = g.TryGetProperty("precipitation_probability_max", out var gy) && gy[n].ValueKind == JsonValueKind.Number ? gy[n].GetInt32() : 0;
                Gunler.Add((DateTime.Parse(gt[n].GetString()!, CultureInfo.InvariantCulture), gk[n].GetInt32(),
                    g.GetProperty("temperature_2m_min")[n].GetDouble(), g.GetProperty("temperature_2m_max")[n].GetDouble(), yagis));
            }
        Hazir = true;
    }

    public static string Metin(int kod) => kod switch
    {
        0 => "Açık",
        1 or 2 => "Parçalı bulutlu",
        3 => "Bulutlu",
        45 or 48 => "Sisli",
        >= 51 and <= 57 => "Çiseleme",
        >= 61 and <= 67 => "Yağmurlu",
        >= 71 and <= 77 => "Karlı",
        >= 80 and <= 82 => "Sağanak",
        85 or 86 => "Kar sağanağı",
        >= 95 => "Fırtına",
        _ => "",
    };
}
