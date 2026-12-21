using System.Windows;
using System.Windows.Media;
using System.Windows.Threading;

namespace WinBarDesktop;

public partial class App : Application
{
    Saat saat = null!; HavaKarti hava = null!; Ada ada = null!; Rihtim rihtim = null!;
    Mutex? tek;
    int cubukAsil;
    public bool CubukGizli { get; private set; }

    protected override async void OnStartup(StartupEventArgs e)
    {
        Tanitim = e.Args.Contains("--tanitim");
        if (e.Args.Contains("--test")) { Environment.Exit(Sinama()); }
        // Kurtarma: WinBarDesktop zorla kapatıldıysa görev çubuğunu geri getirir.
        if (e.Args.Contains("--geri")) { Sistem.CubukAyarla(false, 0); Environment.Exit(0); }
        if (e.Args.Contains("--denetim"))
        {
            // Salt okuma + aynı değeri geri yazma: hiçbir şeyi değiştirmeden yolların çalıştığını gösterir.
            double s = Sistem.Ses; bool m = Sistem.Sessiz; int p = Sistem.Parlaklik();
            Sistem.Ses = s; Sistem.Sessiz = m;
            // Parlaklık: 1 puan oynatıp geri al (göze görünmez), yazmanın gerçekten işlediğini gör.
            int ara = -1;
            if (p >= 0) { Sistem.ParlaklikAyarla(p - 1); await Task.Delay(700); ara = Sistem.Parlaklik(); Sistem.ParlaklikAyarla(p); await Task.Delay(700); }
            var r = await global::Windows.Devices.Radios.Radio.GetRadiosAsync();
            Console.WriteLine($"ses={s:0.00} sessiz={m} sonra={Sistem.Ses:0.00} parlaklik={p} ara={ara} sonra={Sistem.Parlaklik()} radyo={string.Join(",", r.Select(x => x.Kind + ":" + x.State))}");
            Environment.Exit(0);
        }
        if (e.Args.Contains("--simge"))
        {
            var l = Uygulamalar.Sabit.ToList();
            // gruplar.txt'deki Başlat menüsü öğelerini de çiz (baş aşağı gelenler bunlardı)
            var gt = System.IO.Path.Combine(Sistem.Klasor, "gruplar.txt");
            if (System.IO.File.Exists(gt))
                foreach (var y in System.IO.File.ReadAllLines(gt).SelectMany(x => x.Split('=', 2).Last().Split('|')).Distinct().Take(24))
                    l.Add(new Uyg(y, y, Sistem.Simge(y, 96)));
            Console.WriteLine($"simge={l.Count} duzAlfa={Sistem.DuzSayisi} oncedenCarpilmis={Sistem.CarpilmisSayisi}");
            // Simgeleri bardaki boyutta (60 piksel) gri zemine çizip simge-tani.png'ye yazar: kenarlara gözle bakmak için.
            var g = new System.Windows.Media.DrawingVisual();
            using (var c = g.RenderOpen())
            {
                c.DrawRectangle(new SolidColorBrush(Color.FromRgb(0x66, 0x7A, 0x70)), null, new Rect(0, 0, 80 * l.Count, 80));
                for (int n = 0; n < l.Count; n++) c.DrawImage(l[n].Simge, new Rect(n * 80 + 10, 10, 60, 60));
            }
            System.Windows.Media.RenderOptions.SetBitmapScalingMode(g, BitmapScalingMode.HighQuality);
            var r = new System.Windows.Media.Imaging.RenderTargetBitmap(80 * l.Count, 80, 96, 96, PixelFormats.Pbgra32);
            r.Render(g);
            var k = new System.Windows.Media.Imaging.PngBitmapEncoder();
            k.Frames.Add(System.Windows.Media.Imaging.BitmapFrame.Create(r));
            using (var f = System.IO.File.Create(System.IO.Path.Combine(Sistem.Klasor, "simge-tani.png"))) k.Save(f);
            Environment.Exit(0);
        }
        // Tanı: dosya işlemleri (geçici klasörde) ve verilen FTP sunucusunda uçtan uca sınama.
        if (e.Args.Contains("--ag-sinama")) { Dosya.AgSina().ForEach(Console.WriteLine); Environment.Exit(0); }
        if (e.Args.Contains("--geri-sinama")) { var c = Dosya.GeriSina(); c.ForEach(Console.WriteLine); Environment.Exit(c[^1] == "GEÇTİ" ? 0 : 1); }
        if (Array.IndexOf(e.Args, "--ftp-sinama") is >= 0 and var fi) { var c = await Task.Run(() => Ftp.Sina(e.Args[fi + 1])); c.ForEach(Console.WriteLine); Environment.Exit(c[^1] == "GEÇTİ" ? 0 : 1); }
        if (Array.IndexOf(e.Args, "--dosya") is >= 0 and var di)
        {
            // Klasör aç: çalışan kopya varsa ona iletilir (onda sekme açılır); yoksa yalnız gezgin penceresi açılır, kapanınca çıkar.
            string? yol = e.Args.Skip(di + 1).FirstOrDefault(a => !a.StartsWith("--"));
            if (yol != null && yol.EndsWith('"')) yol = yol.TrimEnd('"') + "\\"; // "C:\" kabukta C:" diye gelir
            if (!e.Args.Contains("--tek") && Sistem.DosyaIlet(yol ?? "")) Environment.Exit(0);
            Dosya.Ac(yol);
            if (e.Args.Contains("--sec") || e.Args.Contains("--son")) Dosya.TaniSec(e.Args.Contains("--menu"), e.Args.Contains("--son"), e.Args.Contains("--kapla"), e.Args.Contains("--cift")); // tanı
            if (Array.IndexOf(e.Args, "--islem") is >= 0 and var ii) Dosya.TaniIslem(e.Args.ElementAtOrDefault(ii + 1)); // tanı
            Windows[0].Closed += (_, _) => Shutdown();
            return;
        }
        if (e.Args.Contains("--hesap"))
        {
            // Yalnız hesap makinesi: WinBarDesktop çalışmasa da (ya da ikinci kez) açılır; pencere kapanınca çıkar.
            Tema.Yukle();
            Hesap.Ac();
            Windows[0].Closed += (_, _) => Shutdown();
            return;
        }
        if (e.Args.Contains("--yakala"))
        {
            // Ekranı yakalar, bir bölgeyi kırpıp üstüne kutu ve ok çizer, yakala-tani.png'ye yazar. Pencere açmaz.
            var ek = Sistem.EkranYakala();
            double o = ek.PixelWidth / SystemParameters.PrimaryScreenWidth;
            var c = new System.Windows.Ink.StrokeCollection
            {
                Yakala.Sekil("Kutu", new Point(20, 20), new Point(200, 120), Colors.Red),
                Yakala.Sekil("Ok", new Point(380, 200), new Point(230, 130), Colors.Yellow),
            };
            var b = Yakala.Birlestir(ek, new Rect(300, 200, 400, 240), c, o);
            Yakala.Yaz(b, System.IO.Path.Combine(Sistem.Klasor, "yakala-tani.png"));
            bool tamam = ek.PixelWidth > 0 && b.PixelWidth == (int)(400 * o) && b.PixelHeight == (int)(240 * o) && c[1].StylusPoints.Count == 5;
            Console.WriteLine($"ekran={ek.PixelWidth}x{ek.PixelHeight} olcek={o} cikti={b.PixelWidth}x{b.PixelHeight} {(tamam ? "GEÇTİ" : "KALDI")}");
            Environment.Exit(tamam ? 0 : 1);
        }
        if (e.Args.Contains("--sekme"))
        {
            // Sekmeli programların her penceresi için sekme sayısı ve okuma süresi (adları yazmaz).
            foreach (var (h, exe) in Sistem.Pencereler().Where(x => SekmeOku.Sekmeli(x.Exe)))
            {
                var sw = System.Diagnostics.Stopwatch.StartNew();
                int n = SekmeOku.Oku(h).Count;
                Console.WriteLine($"{System.IO.Path.GetFileName(exe)} sekme={n} {sw.ElapsedMilliseconds} ms");
            }
            Environment.Exit(0);
        }
        if (e.Args.Contains("--wifi"))
        {
            // Yalnızca tarar ve sayar; hiçbir ağa bağlanmaz.
            var erisim = await global::Windows.Devices.WiFi.WiFiAdapter.RequestAccessAsync();
            var ad = await global::Windows.Devices.WiFi.WiFiAdapter.FindAllAdaptersAsync();
            int ag = -1;
            if (ad.Count > 0) { await ad[0].ScanAsync(); ag = ad[0].NetworkReport.AvailableNetworks.Select(n => n.Ssid).Where(x => x != "").Distinct().Count(); }
            var bt = await global::Windows.Devices.Enumeration.DeviceInformation.FindAllAsync(global::Windows.Devices.Bluetooth.BluetoothDevice.GetDeviceSelectorFromPairingState(true));
            Console.WriteLine($"wifiErisim={erisim} bagdastirici={ad.Count} ag={ag} btEslesmis={bt.Count}");
            Environment.Exit(0);
        }
        if (Array.IndexOf(e.Args, "--gezgin") is >= 0 and var gi) { Sistem.GezginYerine = e.Args.ElementAtOrDefault(gi + 1) == "1"; Console.WriteLine("gezgin=" + Sistem.GezginYerine); Environment.Exit(0); } // tanı / elle aç-kapa
        if (e.Args.Contains("--acilis")) { Console.WriteLine("acilis=" + Sistem.AcilisOnar()); Environment.Exit(0); }
        if (Array.IndexOf(e.Args, "--bar-goruntu") is >= 0 and var bi)
        {
            // Tanı: barı ekrana açmadan bar-tani.png'ye çizer. İsteğe bağlı: konum (0-3) ve bar kipi (0-2); "medya" örnek parça kartını da gösterir.
            Tema.Yukle();
            if (int.TryParse(e.Args.ElementAtOrDefault(bi + 1), out int konum)) Tema.Konum = konum;
            if (int.TryParse(e.Args.ElementAtOrDefault(bi + 2), out int kip)) { Tema.Bar = kip; Tema.Uygula(false); }
            var bar = new Rihtim();
            bar.Duzenle();
            bar.Guncelle();
            // İçerik pencereden ayrılıp duvar kâğıdı yerine geçen bir zeminin üstünde çizilir (gösterilmeyen pencere kendi boyutunu dayatmasın).
            var ic = (FrameworkElement)bar.Content;
            bar.Content = null;
            System.Windows.Documents.TextElement.SetForeground(ic, bar.Foreground); System.Windows.Documents.TextElement.SetFontFamily(ic, bar.FontFamily); // pencereden miras kalanlar
            var kutu = new System.Windows.Controls.Border { Child = ic, Padding = new Thickness(40), Background = new LinearGradientBrush(Color.FromRgb(0x4A, 0x2A, 0x5E), Color.FromRgb(0xD9, 0x7A, 0x4A), 20) };
            for (int tur = 0; tur < 3; tur++) // sonraki turlar: bağlamalar çözülsün, halka ölçülen boyuta göre çizilsin
            {
                kutu.InvalidateMeasure();
                kutu.Measure(new Size(4000, 4000)); kutu.Arrange(new Rect(kutu.DesiredSize));
                bar.Guncelle();
                if (e.Args.Contains("medya"))
                {
                    (bar.MedyaKutu.Visibility, bar.SureKutu.Visibility, bar.Ilerleme.Width) = (Visibility.Visible, Visibility.Visible, 40);
                    (bar.Baslik.Text, bar.Sanatci.Text, bar.Gecen.Text, bar.Toplam.Text, bar.Oynat.Content) = ("Örnek parça adı", "Sanatçı", "1:03", "3:20", "\uE769");
                }
                Dispatcher.Invoke(() => { }, System.Windows.Threading.DispatcherPriority.ApplicationIdle);
            }
            kutu.Measure(new Size(4000, 4000)); kutu.Arrange(new Rect(kutu.DesiredSize));
            var bmp = new System.Windows.Media.Imaging.RenderTargetBitmap((int)kutu.ActualWidth * 2, (int)kutu.ActualHeight * 2, 192, 192, PixelFormats.Pbgra32);
            bmp.Render(kutu);
            Yakala.Yaz(bmp, System.IO.Path.Combine(Sistem.Klasor, "bar-tani.png"));
            Console.WriteLine($"bar {ic.ActualWidth:0} x {ic.ActualHeight:0}");
            Environment.Exit(0);
        }
        if (e.Args.Contains("--saat"))
        {
            // Tanı: bütün saat tasarımlarını yan yana saat-tani.png'ye çizer (ekrana bir şey açmaz).
            var kok = new System.Windows.Controls.WrapPanel { Width = 1500, Background = new SolidColorBrush(Color.FromRgb(0x2A, 0x2D, 0x4A)) };
            foreach (int st in new[] { 0, 1, 3, 4, 5, 6 }) { Tema.SaatStil = st; kok.Children.Add(new System.Windows.Controls.Border { Padding = new Thickness(30), Child = Saat.Cizim(st, new DateTime(2026, 12, 21, 10, 9, 37)) }); }
            kok.Measure(new Size(1500, 4000)); kok.Arrange(new Rect(kok.DesiredSize)); kok.UpdateLayout();
            var bmp = new System.Windows.Media.Imaging.RenderTargetBitmap(1500, (int)kok.ActualHeight, 96, 96, PixelFormats.Pbgra32);
            bmp.Render(kok);
            Yakala.Yaz(bmp, System.IO.Path.Combine(Sistem.Klasor, "saat-tani.png"));
            Environment.Exit(0);
        }
        if (e.Args.Contains("--konum")) { Console.WriteLine(await HavaVeri.Cihazdan() ? "konum alındı: " + HavaVeri.Sehir : "konum alınamadı"); Environment.Exit(0); }
        tek = new Mutex(true, "WinBarDesktop.TekOrnek", out bool ilk);
        if (!ilk) { Shutdown(); return; }

        // Açılmama nedenini bulabilmek için: beklenmeyen hata exe yanındaki hata.txt'ye yazılır.
        AppDomain.CurrentDomain.UnhandledException += (_, h) => Sistem.HataYaz(h.ExceptionObject);
        await Sistem.KabukBekle();
        _ = Task.Run(Sistem.AcilisOnar);
        cubukAsil = Sistem.CubukDurumu();
        DispatcherUnhandledException += (_, h) => { Sistem.HataYaz(h.Exception); Sistem.CubukAyarla(false, cubukAsil); };
        Exit += (_, _) => { if (CubukGizli) Sistem.CubukAyarla(false, cubukAsil); };
        CubukDegis();

        Tema.Yukle();
        saat = new Saat(); hava = new HavaKarti(); ada = new Ada(); rihtim = new Rihtim();
        saat.Show(); hava.Show(); ada.Show(); rihtim.Show();

        var sn = new DispatcherTimer { Interval = TimeSpan.FromSeconds(1) };
        sn.Tick += async (_, _) =>
        {
            // Explorer yeniden başlarsa masaüstüyle birlikte içine gömülü pencereler de yok olur; yeniden kur.
            if (PresentationSource.FromVisual(saat) == null) { saat = new Saat(); saat.Show(); }
            if (PresentationSource.FromVisual(hava) == null) { hava = new HavaKarti(); hava.Show(); }
            await Medya.Yenile();
            Ciz();
        };
        sn.Start();
        var gor = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(250) };
        gor.Tick += (_, _) => Gorunurluk();
        gor.Start();
        var hv = new DispatcherTimer { Interval = TimeSpan.FromMinutes(30) };
        hv.Tick += async (_, _) => { await HavaVeri.Yenile(); Ciz(); };
        hv.Start();

        Sistem.DosyaDinle(yol => Dosya.Ac(yol == "" ? null : yol));
        Sistem.PrtScKaydet();
        Sistem.TekrarKaydet();
        System.Windows.Interop.ComponentDispatcher.ThreadFilterMessage += (ref System.Windows.Interop.MSG m, ref bool islendi) =>
        {
            if (m.message != 0x312) return; // WM_HOTKEY
            if (m.wParam == 1) Yakala.Baslat(); else if (m.wParam == 2) Uygulamalar.Ac(Kisayol.On + "tekrar");
            islendi = true;
        };

        // Yazılımsal çizim: pencereler küçük ve saydam (zaten bellekte birleştiriliyor); ölçümde özel bellek ~20 MB az,
        // işlemci yükü aynı. Ekran kartıyla çizmek için: WinBarDesktop.exe --gpu
        if (!e.Args.Contains("--gpu")) System.Windows.Media.RenderOptions.ProcessRenderMode = System.Windows.Interop.RenderMode.SoftwareOnly;
        if (Tanitim) TanitimCek();
        if (e.Args.Contains("--bellek"))
        {
            // Tanı: 30 saniyede bir exe yanındaki bellek.txt'ye bir satır yazar.
            var bz = new DispatcherTimer { Interval = TimeSpan.FromSeconds(30) };
            bz.Tick += (_, _) => { try { System.IO.File.AppendAllText(System.IO.Path.Combine(Sistem.Klasor, "bellek.txt"), Sistem.BellekSatiri() + "\n"); } catch { } };
            bz.Start();
        }

        // Öndeki pencere değişince bar anında gizlensin/çıksın.
        Sistem.OnPencereDegisince(Gorunurluk);

        Ciz();
        await HavaVeri.Yenile();
        Ciz();
    }

    /// Windows görev çubuğunu sakla / geri getir (rıhtım onun yerine geçer).
    public void CubukDegis()
    {
        CubukGizli = !CubukGizli;
        Sistem.CubukAyarla(CubukGizli, cubukAsil);
    }

    void Ciz() { saat.Guncelle(); hava.Guncelle(); ada.Guncelle(); rihtim.Guncelle(); }

    // Masaüstünde hep açık; büyütülmüş pencerede yalnızca fare kenara gelince; tam ekranda (film, oyun) hiç.
    void Gorunurluk()
    {
        if (CubukGizli) Sistem.CubukGizliTut();
        int d = Sistem.OnPencere();
        hava.Canli(d == 0); // kart büyütülmüş pencerenin altındayken animasyon çizme
        double s = VisualTreeHelper.GetDpi(saat).DpiScaleX;
        Sistem.GetCursorPos(out var p);
        double x = p.X / s, y = p.Y / s;
        bool aUst = x >= ada.Left && x <= ada.Left + ada.ActualWidth && y <= ada.Top + ada.GovdeYukseklik + 10;
        Ayarla(rihtim, d == 0 || rihtim.PanelAcik || d == 1 && rihtim.FareYakin(x, y));
        // üst bar yalnız bir şey çalarken var
        Ayarla(ada, Medya.Var && (d == 0 || d == 1 && (y <= 1 || ada.IsVisible && aUst)));
    }

    static void Ayarla(Window w, bool goster)
    {
        if (goster && !w.IsVisible) w.Show();
        else if (!goster && w.IsVisible) w.Hide();
    }

    /// --tanitim: README için ekran görüntüleri. Masaüstünü düz bir arka planla örter (kişisel simge ve duvar kâğıdı
    /// görünmesin), panelleri sırayla açıp exe yanına tanitim-N.png yazar ve çıkar. Son dosyalar ve çalan parça gösterilmez.
    public static bool Tanitim;
    Window? arka;

    void TanitimCek()
    {
        arka = new Window
        {
            WindowStyle = WindowStyle.None, ResizeMode = ResizeMode.NoResize, ShowInTaskbar = false, ShowActivated = false,
            Left = 0, Top = 0, Width = SystemParameters.PrimaryScreenWidth, Height = SystemParameters.PrimaryScreenHeight,
            Background = new LinearGradientBrush(new GradientStopCollection { new(Color.FromRgb(0x1F, 0x3F, 0x8F), 0), new(Color.FromRgb(0x8A, 0x5A, 0x9A), .6), new(Color.FromRgb(0xF2, 0x8F, 0x5C), 1) }, 90),
        };
        arka.Show();
        Sistem.TanitimZemin = new System.Windows.Interop.WindowInteropHelper(arka).Handle;
        int adim = 0;
        var z = new DispatcherTimer { Interval = TimeSpan.FromSeconds(2.5) };
        void Cek(int n) => Yakala.Yaz(Sistem.EkranYakala(), System.IO.Path.Combine(Sistem.Klasor, $"tanitim-{n}.png"));
        z.Tick += (_, _) =>
        {
            switch (++adim)
            {
                case 4: Cek(1); rihtim.TanitimAc(1); break;      // masaüstü → başlatıcı
                case 5: Cek(2); rihtim.TanitimAc(2); break;      // → denetim merkezi
                case 6: Cek(3); rihtim.TanitimAc(0); Hesap.TanitimAc(); break;
                case 7: Cek(4); Windows.OfType<Hesap>().FirstOrDefault()?.Close(); hava.TanitimTahmin(); break;
                case 8: Cek(5); Shutdown(); break;
            }
        };
        z.Start();
    }

    // Gezgin: ağ / FTP adresleri, yol zinciri, FTP listesi çözümü, geri dönüşüm kaydı, karo aralığı.
    static bool DosyaSinamasi()
    {
        var l = Ftp.Coz(new[]
        {
            "total 12",
            "drwxr-xr-x    2 ftp      ftp          4096 Jan 05  2023 pub",
            "-rw-r--r--    1 0        0         1048576 Feb 19 12:34 1 MB dosya.zip",
            "lrwxrwxrwx    1 0 0 8 Aug 20 2004 hosgeldin -> README",
            "-rw-r--r-- 1 kim grup 42 2024-03-09 08:15 iso.txt",
            "01-05-23  12:34PM       <DIR>          Belgeler",
            "12-31-2023  09:05AM                12345 rapor son.pdf",
        }, new DateTime(2026, 6, 1));
        var kayit = new byte[28 + 14];
        BitConverter.GetBytes(2L).CopyTo(kayit, 0);
        BitConverter.GetBytes(99L).CopyTo(kayit, 16);
        BitConverter.GetBytes(7).CopyTo(kayit, 24); // 6 karakter + sondaki 0
        System.Text.Encoding.Unicode.GetBytes(@"C:\a\b").CopyTo(kayit, 28);
        return l.Count == 6
            && l[0] == new Ftp.Girdi("pub", true, 4096, new DateTime(2023, 1, 5))
            && l[1] == new Ftp.Girdi("1 MB dosya.zip", false, 1048576, new DateTime(2026, 2, 19, 12, 34, 0))
            && l[2] is { Ad: "hosgeldin", Bag: true, Klasor: false } && l[3] is { Ad: "iso.txt", Boyut: 42 } && l[3].Tarih == new DateTime(2024, 3, 9, 8, 15, 0)
            && l[4] is { Ad: "Belgeler", Klasor: true } && l[4].Tarih == new DateTime(2023, 1, 5, 12, 34, 0)
            && l[5] is { Ad: "rapor son.pdf", Boyut: 12345 } && l[5].Tarih == new DateTime(2023, 12, 31, 9, 5, 0)
            && Ftp.Coz(new[] { "-rw-r--r-- 1 a b 5 Dec 30 10:00 gecen yil.txt" }, new DateTime(2026, 6, 1))[0].Tarih.Year == 2025
            && Ftp.Coz(new[] { "anlasilmaz satir" }, DateTime.Now) is [{ Ad: "anlasilmaz satir", Klasor: false }]
            && Ftp.Duzelt("FTP://Ali:gizli@Sunucu.Com:2121/a/b/") == "ftp://Ali@sunucu.com:2121/a/b"
            && Ftp.Ayir("ftp://ali@s:21/a/b") == ("ftp://ali@s:21", "/a/b") && Ftp.Ayir("ftp://s") == ("ftp://s", "")
            && Ftp.Ad("ftp://ali@s:2121") == "ali@s:2121" && Ftp.Ad("ftp://s/a/b c.txt") == "b c.txt" && Ftp.Ust("ftp://s/a") == "ftp://s" && Ftp.Ust("ftp://s") == ""
            && string.Join("|", Dosya.Zincir("ftp://s/a/b")) == "|::ag|ftp://s|ftp://s/a|ftp://s/a/b"
            && string.Join("|", Dosya.Zincir(@"\\pc\ortak\x")) == @"|::ag|\\pc|\\pc\ortak|\\pc\ortak\x"
            && string.Join("|", Dosya.Zincir(@"C:\a\b")) == @"|C:\|C:\a|C:\a\b"
            && Dosya.Sunucu(@"\\pc") && !Dosya.Sunucu(@"\\pc\ortak") && !Dosya.Sunucu(@"C:\")
            && Dosya.AdresCoz(@"\\pc\") == @"\\pc" && Dosya.AdresCoz("//pc/ortak/") == @"\\pc\ortak" && Dosya.AdresCoz("ftp.ornek.org/pub/") == "ftp://ftp.ornek.org/pub" && Dosya.AdresCoz(@"\\") == "::ag"
            && Dosya.CopKaydi(kayit) == (@"C:\a\b", 99L) && Dosya.CopKaydi(new byte[4]) == null
            && KaroPanel.Aralik(0, KaroPanel.Boy * 2, 5, 1000) == (0, 19) && KaroPanel.Aralik(KaroPanel.Boy * 10, KaroPanel.Boy * 2, 5, 58) == (45, 57) && KaroPanel.Aralik(0, 500, 5, 0) == (0, -1);
    }

    // İçerikte arama: metinde satır numarasıyla bulur (harf büyüklüğü fark etmez), ikili dosyayı atlar.
    static bool IcerikSinamasi()
    {
        string m = System.IO.Path.GetTempFileName(), ik = System.IO.Path.GetTempFileName();
        try
        {
            System.IO.File.WriteAllText(m, "alfa\nBeta gamma\n");
            System.IO.File.WriteAllBytes(ik, new byte[] { 1, 0, (byte)'g', (byte)'a', (byte)'m', (byte)'m', (byte)'a' });
            return Dosya.IcerikteBul(m, "GAMMA") == "2: Beta gamma" && Dosya.IcerikteBul(m, "delta") == null && Dosya.IcerikteBul(ik, "gamma") == null;
        }
        finally { System.IO.File.Delete(m); System.IO.File.Delete(ik); }
    }

    // Bar klasörü: satırlardan çöz → yaz aynı çıkmalı; boş klasör satırı atılmalı.
    static bool KlasorSinamasi()
    {
        string k = Uygulamalar.KlasorOn + "sinama";
        var satir = new[] { "Kilitle|wbd:kilit", "Klasör|" + k, ">Ekran görüntüsü|wbd:ekran", ">Hesap Makinesi|wbd:hesap", "Ayarlar|wbd:ayar" };
        var l = Uygulamalar.Coz(satir);
        bool t1 = l.Count == 3 && Uygulamalar.Klasor[k].Count == 2 && l[1].Simge != null && Uygulamalar.Satirlar(l).SequenceEqual(satir);
        bool t2 = Uygulamalar.Coz(new[] { "Boş|" + k, "Ayarlar|wbd:ayar" }).Count == 1;
        Uygulamalar.Klasor.Remove(k);
        return t1 && t2;
    }

    // Sürükle-bırak sıralaması: a b c → c'yi a'nın yerine; a'yı c'nin yerine; yeni öğeyi b'nin yerine; hedefsiz sona
    static bool SiraSinamasi()
    {
        Uyg a = new("a", "a", null), b = new("b", "b", null), c = new("c", "c", null), d = new("d", "d", null);
        var l = new List<Uyg> { a, b, c };
        string Dizi() => string.Concat(l.Select(x => x.Ad));
        Uygulamalar.Tasi(l, c, a); bool t1 = Dizi() == "cab";
        Uygulamalar.Tasi(l, c, b); bool t2 = Dizi() == "abc";
        Uygulamalar.Tasi(l, d, c); bool t3 = Dizi() == "abdc";
        Uygulamalar.Tasi(l, a, null); bool t4 = Dizi() == "bdca";
        return t1 && t2 && t3 && t4;
    }

    // WinBarDesktop.exe --test : ağ ve ekran gerektirmeyen öz denetim, çıkış kodu 0 = geçti
    static int Sinama()
    {
        const string j = """{"current":{"time":"2026-12-19T15:15","temperature_2m":12.4,"weather_code":61},"hourly":{"time":["2026-12-19T14:00","2026-12-19T15:00","2026-12-19T16:00","2026-12-19T17:00"],"temperature_2m":[13.0,12.0,11.0,10.0]},"daily":{"time":["2026-12-19","2026-12-20"],"weather_code":[61,3],"temperature_2m_max":[14.2,10.0],"temperature_2m_min":[8.1,4.5],"precipitation_probability_max":[80,null]}}""";
        HavaVeri.Coz(j);
        bool tamam = HavaVeri.Hazir && HavaVeri.Sicaklik == 12.4 && HavaVeri.Max == 14.2 && HavaVeri.Min == 8.1
            && HavaVeri.Saatlik.Length == 3 && HavaVeri.Saatlik[0] == (15, 12.0) && HavaVeri.Saatlik[2] == (17, 10.0)
            && HavaVeri.Gunler.Count == 2 && HavaVeri.Gunler[1] == (new DateTime(2026, 12, 20), 3, 4.5, 10.0, 0) && HavaVeri.Gunler[0].Yagis == 80
            && Sistem.Ram(out double kul, out double top) is > 0 and <= 100 && kul > 0 && kul < top && Sistem.Islemci() is >= 0 and <= 100
            && Hesap.Hesapla("2+3×4") == 14 && Hesap.Hesapla("(1+2)^2") == 9 && Hesap.Hesapla("0,1+0,2") == 0.3m && Hesap.Hesapla("50%") == 0.5m
            && Hesap.Hesapla("200+10%") == 220 && Hesap.Hesapla("10/4") == 2.5m && Hesap.Hesapla("√16") == 4 && Hesap.Hesapla("-3+5") == 2
            && Math.Round(Hesap.Hesapla("2×π") ?? 0, 4) == 6.2832m && SiraSinamasi()
            && Sistem.EnCok(false) is { Count: 5 } ram && ram[0].Deger >= ram[4].Deger && ram[4].Deger > 0
            && Sistem.EnCok(true).Count == 0 && Sistem.EnCok(true).All(x => x.Deger is >= 0 and <= 100)
            && string.Join("|", Dosya.TopluAd("Tatil #", new[] { @"C:\a\x.JPG", @"C:\a\y.png", @"C:\a\k" }, new[] { false, false, true })) == "Tatil 01.JPG|Tatil 02.png|Tatil 03"
            && Dosya.TopluAd("Ad", new[] { "a.txt" }, new[] { false })[0] == "Ad 01.txt"
            && string.Join("", KabukMenu.Derle(new[] { "-", "a", "-", "-", "b", "-" }.Select(x => new KabukMenu.Kalem(x, null, 0, null, x == "-", true, false)).ToList()).Select(k => k.Ad)) == "a-b"
            && DosyaSinamasi()
            && IcerikSinamasi()
            && KlasorSinamasi()
            && Hesap.Hesapla("2+") == null && Hesap.Hesapla("1÷0") == null && Hesap.Hesapla("") == null && Hesap.Bicimle(1234567.5m) == "1.234.567,5"
            && HavaVeri.Metin(61) == "Yağmurlu" && HavaVeri.Metin(0) == "Açık";
        Console.WriteLine(tamam ? "GEÇTİ" : "KALDI");
        return tamam ? 0 : 1;
    }
}
