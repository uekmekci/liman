using System.Collections.Concurrent;
using System.Collections.Specialized;
using System.ComponentModel;
using System.IO;
using System.IO.Compression;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Imaging;

namespace WinBarDesktop;

/// Kendi dosya gezginimiz: sekmeler, çift bölme, önizleme, karo görünümü, yan panelde yerler / sürücüler / sık
/// kullanılanlar, anında süzme ve alt klasörlerde arama. Kopyalama, taşıma ve silmeyi Windows'un kendi işlemi yapar
/// (ilerleme penceresi, çakışma sorusu, geri dönüşüm kutusu). Ağ ve FTP: DosyaAg.cs; geri al ve dosya işlemleri: DosyaGeri.cs.
public partial class Dosya : Window
{
    public const string Yol = Kisayol.On + "dosya";
    const string Bilgisayar = ""; // kök: sürücü listesi

    public class Oge : INotifyPropertyChanged
    {
        public string Yol = "";
        public bool Klasor, Surucu;
        public DateTime Tarih;
        public long Boyut = -1;
        public string Ad { get; init; } = "";
        public string Tur { get; init; } = "";
        public string TarihYazi => Tarih == default ? "" : Tarih.ToString("d MMM yyyy HH:mm", Bicim.Tr);
        public string BoyutYazi => Boyut < 0 ? "" : BoyutYaz(Boyut);

        // Simge ve küçük resim arka planda yüklenir: buluttaki ya da ağdaki bir dosyada kabuk saniyelerce bekletebilir,
        // pencere o sırada donmamalı. Satır / karo göründüğünde istenir, gelince bağlama haber verilir.
        bool simgeIstendi, kucukIstendi;
        ImageSource? kucuk;
        public ImageSource? Simge
        {
            get
            {
                if (simgeler.TryGetValue(SimgeAnahtar(this), out var s)) return s;
                if (!simgeIstendi) { simgeIstendi = true; SimgeKuyruk.Add(this); }
                return null;
            }
        }
        public ImageSource? Kucuk
        {
            get
            {
                if (kucuk == null && !kucukIstendi) { kucukIstendi = true; KucukKuyruk.Add(this); }
                return kucuk ?? Simge;
            }
        }
        public void SimgeYukle()
        {
            simgeler.GetOrAdd(SimgeAnahtar(this), _ => Sistem.Simge(SimgeKaynak(this), SimgePx));
            Bildir(nameof(Simge));
            if (kucuk == null) Bildir(nameof(Kucuk));
        }
        public void KucukYukle() { kucuk = Sistem.Simge(SimgeKaynak(this), KaroPx, !Sanal(Yol)); Bildir(nameof(Kucuk)); }

        public event PropertyChangedEventHandler? PropertyChanged;
        public void Bildir(string ad) => PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(ad));
    }

    // Simgeler: klasör ve uzantı başına bir kez; sürücü / exe / kısayol / simge dosyaları kendi simgesiyle.
    static readonly ConcurrentDictionary<string, ImageSource?> simgeler = new(StringComparer.OrdinalIgnoreCase);
    // Ekran ölçeğine göre: simge, ekran pikseline birebir düşen hazır bir boyutta istenir (yeniden örneklenip bulanmaz).
    public static int SimgePx = 20, KaroPx = 96;
    public static double SimgeDip { get; private set; } = 20;

    static string SimgeAnahtar(Oge o)
    {
        string uz = Path.GetExtension(o.Yol);
        if (Sanal(o.Yol)) return o.Klasor ? "<klasor>" : uz;
        return o.Surucu || !o.Klasor && uz is ".exe" or ".lnk" or ".ico" or ".url" ? o.Yol : o.Klasor ? "<klasor>" : uz;
    }

    /// Simgenin isteneceği yol: FTP / ağ listesi öğelerinde diske dokunmadan, türün genel simgesi için örnek bir yol.
    static string SimgeKaynak(Oge o)
    {
        if (!Sanal(o.Yol)) return o.Yol;
        if (o.Klasor) return Environment.SystemDirectory;
        string ornek = Path.Combine(Path.GetTempPath(), "WinBarDesktop-simge" + Path.GetExtension(o.Yol));
        try { if (!File.Exists(ornek)) File.WriteAllBytes(ornek, Array.Empty<byte>()); } catch { }
        return ornek;
    }

    // Son istenen önce: yeni açılan klasörün resimleri, eskisinin kuyruğunu beklemez. Simgeler ve küçük resimler ayrı
    // kuyrukta: yavaş bir küçük resim simgeleri bekletmez.
    static readonly BlockingCollection<Oge> SimgeKuyruk = KuyrukBaslat(o => o.SimgeYukle()), KucukKuyruk = KuyrukBaslat(o => o.KucukYukle());
    static BlockingCollection<Oge> KuyrukBaslat(Action<Oge> yukle)
    {
        var k = new BlockingCollection<Oge>(new ConcurrentStack<Oge>());
        var t = new Thread(() => { foreach (var o in k.GetConsumingEnumerable()) try { yukle(o); } catch { } }) { IsBackground = true };
        t.SetApartmentState(ApartmentState.STA); // kabuğun resim arayüzü
        t.Start();
        return k;
    }

    public record Yer(string Ad, string Yol, string Glif, string Alt = "", bool Sik = false, string Baslik = "", double Doluluk = -1, bool Kalin = false)
    {
        public bool AltVar => Alt != "";
        public bool BaslikVar => Baslik != "";
        public bool DolulukVar => Doluluk >= 0;
        public bool Dolu => Doluluk > .9;
        public string Ipucu => Yol is Bilgisayar or Ag ? Ad : Yol;
    }

    /// Bir bölmenin durumu (sekme): yol, geçmiş, sıralama, varsa süren arama.
    public class Bolme
    {
        public string Yol = Bilgisayar, Sira = "Ad";
        public bool Azalan;
        public readonly Stack<string> Geri = new(), Ileri = new();
        public List<Oge> Hepsi = new();
        public FileSystemWatcher? Izle;
        public string? Aranan; // alt klasör araması sonuçları gösteriliyorsa aranan
        public CancellationTokenSource? Ara;
        public int Istek;        // son gezinme / arama isteği: eski bir okumanın sonucu yenisinin üstüne yazmasın
        public bool Yuklendi;    // ilk klasör okundu mu
        public string? Bekleyen; // ilk klasör okunurken sekmede görünecek yol
        public string Bos = "";  // durum çubuğu için sürücüdeki boş alan (okuma sırasında alınır)
        public string Ad => KlasorAd(Yuklendi || Bekleyen == null ? Yol : Bekleyen);
    }

    static string KlasorAd(string yol) => yol == Bilgisayar ? "Bu bilgisayar" : yol == Ag ? "Ağ" : Ftp.Mi(yol) ? Ftp.Ad(yol) : Path.GetFileName(yol.TrimEnd('\\')) is { Length: > 0 } a ? a : yol;

    public static string BoyutYaz(long b) => b < 1024 ? b + " B" : b < 1048576 ? $"{b / 1024.0:0.#} KB" : b < 1073741824 ? $"{b / 1048576.0:0.#} MB" : $"{b / 1073741824.0:0.##} GB";

    static readonly List<Dosya> aciklar = new();

    /// Klasörü açar: pencere yoksa yeni pencerede, varsa onda yeni sekmede. Yol verilmezse son oturumun sekmeleri gelir.
    public static void Ac(string? yol = null)
    {
        // Yolun varlığına burada bakılmaz (ağ yolu pencereyi bekletmesin): Git arka planda dener, açılamazsa bildirir.
        if (string.IsNullOrWhiteSpace(yol)) yol = null;
        else { yol = AdresCoz(yol); if (!Sanal(yol)) try { yol = Path.GetFullPath(yol); } catch { yol = null; } }
        if (aciklar.Count > 0)
        {
            var w = aciklar[^1];
            if (yol != null) w.SekmeAc(yol);
            if (w.WindowState == WindowState.Minimized) w.WindowState = WindowState.Normal;
            w.Activate();
            return;
        }
        new Dosya(yol).Show();
    }

    /// Tanı: önizlemeyi görmek için ilk dosyayı seçer; istenirse sağ tık menüsünü açar ya da son öğeye kaydırır.
    public static async void TaniSec(bool menu, bool son, bool kapla = false, bool cift = false)
    {
        if (kapla) aciklar[^1].WindowState = WindowState.Maximized;
        if (cift) { aciklar[^1].CiftDugme.IsChecked = true; aciklar[^1].CiftDegis(null, null); }
        await Task.Delay(1800);
        var l = aciklar[^1].L1;
        l.SelectedItem = son ? l.Items.Cast<Oge>().LastOrDefault() : l.Items.Cast<Oge>().FirstOrDefault(o => !o.Klasor);
        if (son && l.SelectedItem != null) l.ScrollIntoView(l.SelectedItem);
        if (menu)
        {
            await Task.Delay(500);
            if (!aciklar[^1].MenuKur(l)) return;
            l.ContextMenu!.PlacementTarget = l;
            l.ContextMenu.IsOpen = true;
            await Task.Delay(700);
            ((MenuItem)l.ContextMenu.Items[^1]).IsSubmenuOpen = true;
        }
    }

    readonly Bolme ikinci = new();
    readonly ItemsPanelTemplate listePaneli;
    readonly Style satirStil, karoStil;
    IntPtr Hwnd => new System.Windows.Interop.WindowInteropHelper(this).Handle;
    ListView aktif;
    static string SikDosya => Path.Combine(Sistem.Klasor, "sik.txt");
    static string DurumDosya => Path.Combine(Sistem.Klasor, "dosya.txt");

    Dosya(string? yol)
    {
#pragma warning disable WPF0001 // Fluent koyu tema: liste, kaydırma çubuğu, menüler hazır gelir
        ThemeMode = ThemeMode.Dark;
#pragma warning restore WPF0001
        double olcek = VisualTreeHelper.GetDpi(this).DpiScaleX;
        SimgePx = new[] { 16, 20, 24, 32, 40, 48, 64 }.MinBy(p => Math.Abs(p - 20 * olcek));
        (SimgeDip, KaroPx) = (SimgePx / olcek, (int)Math.Round(96 * olcek));
        InitializeComponent();
        aktif = L1;
        L2.Tag = ikinci;
        listePaneli = L1.ItemsPanel;
        (satirStil, karoStil) = ((Style)FindResource("Satir"), (Style)FindResource("KaroOge"));
        if (aciklar.Count == 0) Task.Run(() => { try { Directory.Delete(FtpGeciciKok, true); } catch { } }); // önceki oturumun geçici FTP kopyaları
        aciklar.Add(this);
        Closed += (_, _) =>
        {
            aciklar.Remove(this);
            Medya.Close();
            DurumKaydet();
            ftpIptal?.Cancel();
            foreach (var b in Sekmeler.Items.Cast<Bolme>().Append(ikinci)) { b.Izle?.Dispose(); b.Ara?.Cancel(); }
        };
        YerleriDoldur();
        var d = DurumOku();
        if (d.TryGetValue("en", out var en) && double.TryParse(en.LastOrDefault(), out double w) && double.TryParse(d.GetValueOrDefault("boy")?.LastOrDefault(), out double h) && w >= MinWidth && h >= MinHeight)
            (Width, Height) = (Math.Min(w, SystemParameters.WorkArea.Width), Math.Min(h, SystemParameters.WorkArea.Height));
        KaroDugme.IsChecked = d.ContainsKey("karo");
        YanDugme.IsChecked = !d.ContainsKey("yankapali");
        YanDegis(null, null);
        OnizDugme.IsChecked = !d.ContainsKey("onizkapali"); // önizleme varsayılan olarak açık: dosyaya tıklayınca sağda görünür
        GorunumUygula();
        OnizDegis(null, null);
        // Belirli bir klasör istendiyse yalnız o; yoksa son oturumun sekmeleri.
        var sekmeler = yol != null ? new List<string> { yol } : d.GetValueOrDefault("sekme")?.ToList() ?? new();
        if (sekmeler.Count == 0) sekmeler.Add(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile));
        foreach (var s in sekmeler) SekmeAc(s);
        if (yol == null && d.GetValueOrDefault("cift")?.LastOrDefault() is { } iki)
        {
            CiftDugme.IsChecked = true;
            Git(L2, iki, false);
            CiftDegis(null, null);
            Odakla(L1);
        }
    }

    // ---------- kalıcı durum: pencere boyutu, görünüm, açık sekmeler (dosya.txt, satır başına "anahtar=değer")
    static Dictionary<string, List<string>> DurumOku()
    {
        var d = new Dictionary<string, List<string>>();
        try
        {
            foreach (var p in File.ReadAllLines(DurumDosya).Select(x => x.Split('=', 2)).Where(p => p.Length == 2))
                (d.TryGetValue(p[0], out var l) ? l : d[p[0]] = new()).Add(p[1]);
        }
        catch { }
        return d;
    }

    void DurumKaydet()
    {
        var l = new List<string> { $"en={(int)RestoreBounds.Width}", $"boy={(int)RestoreBounds.Height}" };
        if (KaroDugme.IsChecked == true) l.Add("karo=1");
        if (OnizDugme.IsChecked != true) l.Add("onizkapali=1");
        if (YanDugme.IsChecked != true) l.Add("yankapali=1");
        // FTP sekmeleri saklanmaz: açılışta parola sorulmasın.
        static bool Saklanir(string y) => y != Bilgisayar && y != Ag && !Ftp.Mi(y);
        if (CiftDugme.IsChecked == true && Saklanir(ikinci.Yol)) l.Add("cift=" + ikinci.Yol);
        l.AddRange(Sekmeler.Items.Cast<Bolme>().Select(b => b.Yuklendi ? b.Yol : b.Bekleyen ?? b.Yol).Where(Saklanir).Select(y => "sekme=" + y));
        try { File.WriteAllLines(DurumDosya, l); } catch { }
    }

    // ---------- yan panel
    // Arka planda: hazır olmayan ağ sürücüsü ya da bulut sürücüsü pencereyi bekletmesin.
    async void YerleriDoldur()
    {
        Yerler.ItemsSource = await Task.Run(() =>
        {
            var l = new List<Yer> { new("Bu bilgisayar", Bilgisayar, "\uE80F"), new("Ağ", Ag, "\uE968") };
            string baslik = "Hızlı erişim"; // grubun ilk öğesi başlığı taşır
            void Ekle(Yer y) { l.Add(y with { Baslik = baslik }); baslik = ""; }
            void Klasor(string ad, string yol, string glif) { if (Directory.Exists(yol)) Ekle(new Yer(ad, yol, glif)); }
            Klasor("Masaüstü", Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory), "\uE8FC");
            Klasor("İndirilenler", Indirilenler, "\uE896");
            Klasor("Belgeler", Environment.GetFolderPath(Environment.SpecialFolder.MyDocuments), "\uE8A5");
            Klasor("Resimler", Environment.GetFolderPath(Environment.SpecialFolder.MyPictures), "\uE8B9");
            Klasor("Müzik", Environment.GetFolderPath(Environment.SpecialFolder.MyMusic), "\uE8D6");
            Klasor("Videolar", Environment.GetFolderPath(Environment.SpecialFolder.MyVideos), "\uE714");
            baslik = "Sürücüler";
            try
            {
                foreach (var d in DriveInfo.GetDrives())
                    try
                    {
                        if (!d.IsReady) continue;
                        double dolu = d.TotalSize > 0 ? 1 - (double)d.AvailableFreeSpace / d.TotalSize : -1;
                        Ekle(new Yer(SurucuAd(d), d.Name, "\uEDA2", $"{BoyutYaz(d.AvailableFreeSpace)} boş / {BoyutYaz(d.TotalSize)}", Doluluk: dolu));
                    }
                    catch { }
            }
            catch { }
            baslik = "Sık kullanılanlar";
            foreach (var y in SikOku().Where(y => Sanal(y) || Directory.Exists(y))) Ekle(new Yer(KlasorAd(y), y, Sanal(y) ? "\uE968" : "\uE734", Sik: true));
            return l;
        });
        YerIsaretle();
    }

    /// Bulunulan klasör yan panelde varsa onu seçili gösterir (gezinme başlatmadan).
    bool yerIsaret;
    void YerIsaretle()
    {
        if (aktif.Tag is not Bolme b) return;
        string yol = b.Yol.TrimEnd('\\');
        yerIsaret = true;
        Yerler.SelectedItem = (Yerler.ItemsSource as List<Yer>)?.FirstOrDefault(y => y.Yol.TrimEnd('\\').Equals(yol, StringComparison.OrdinalIgnoreCase));
        yerIsaret = false;
    }

    static string SurucuAd(DriveInfo d) => $"{(string.IsNullOrEmpty(d.VolumeLabel) ? "Yerel Disk" : d.VolumeLabel)} ({d.Name.TrimEnd('\\')})";

    void YerSecildi(object s, SelectionChangedEventArgs e)
    {
        if (yerIsaret || Yerler.SelectedItem is not Yer y) return;
        Git(aktif, y.Yol);
        YerIsaretle(); // seçim, klasör gerçekten açılınca oraya geçer
    }

    static List<string> SikOku() { try { return File.ReadAllLines(SikDosya).ToList(); } catch { return new(); } }

    void SikDegistir(string yol, bool yalnizEkle = false)
    {
        var l = SikOku();
        if (l.Contains(yol)) { if (yalnizEkle) return; l.Remove(yol); } else l.Add(yol);
        try { File.WriteAllLines(SikDosya, l); } catch { }
        YerleriDoldur();
    }

    // Yan panele bırakılan klasör sık kullanılanlara eklenir.
    void YerBirak(object s, DragEventArgs e)
    {
        if ((e.Data.GetData(FtpBicim) ?? e.Data.GetData(DataFormats.FileDrop)) is string[] yollar) foreach (var y in yollar.Where(y => Ftp.Mi(y) || Directory.Exists(y))) SikDegistir(y, true);
        e.Handled = true;
    }

    void YerMenu(object s, ContextMenuEventArgs e)
    {
        var p = (FrameworkElement)s;
        var y = (Yer)p.DataContext;
        p.ContextMenu!.Items.Clear();
        p.ContextMenu.Items.Add(MenuOge("Yeni sekmede aç", () => SekmeAc(y.Yol)));
        if (y.Yol != Bilgisayar && !Sanal(y.Yol)) p.ContextMenu.Items.Add(MenuOge("Özellikler", () => Ozellikler(y.Yol)));
        if (y.Yol == Ag) p.ContextMenu.Items.Add(MenuOge("Sunucuya bağlan\u2026", SunucuyaBaglan));
        if (y.Sik) p.ContextMenu.Items.Add(MenuOge("Sık kullanılanlardan kaldır", () => SikDegistir(y.Yol)));
    }

    // ---------- sekmeler, bölmeler, görünüm
    static Bolme B(ListView l) => (Bolme)l.Tag;

    void SekmeAc(string yol)
    {
        var b = new Bolme();
        Sekmeler.Items.Add(b);
        Sekmeler.SelectedItem = b; // SekmeSecildi L1'e bağlar
        Git(L1, yol, false);
    }

    void SekmeSecildi(object s, SelectionChangedEventArgs e)
    {
        if (Sekmeler.SelectedItem is not Bolme b) return;
        L1.Tag = b;
        Goster(L1);
        Odakla(L1);
    }

    void SekmeKapat(object s, RoutedEventArgs e) => SekmeKapat((Bolme)((FrameworkElement)s).DataContext);
    void SekmeFare(object s, MouseButtonEventArgs e) { if (e.ChangedButton == MouseButton.Middle) SekmeKapat((Bolme)((FrameworkElement)s).DataContext); }

    void SekmeKapat(Bolme b)
    {
        if (Sekmeler.Items.Count == 1) { Close(); return; }
        int i = Sekmeler.Items.IndexOf(b);
        b.Izle?.Dispose();
        b.Ara?.Cancel();
        Sekmeler.Items.Remove(b);
        if (Sekmeler.SelectedItem == null) Sekmeler.SelectedIndex = Math.Min(i, Sekmeler.Items.Count - 1);
    }

    void YeniSekmeTikla(object? s, RoutedEventArgs? e) => SekmeAc(B(aktif).Yol);

    void CiftDegis(object? s, RoutedEventArgs? e)
    {
        bool cift = CiftDugme.IsChecked == true;
        IkinciSutun.Width = cift ? new GridLength(1, GridUnitType.Star) : new GridLength(0);
        if (cift && ikinci.Istek == 0) Git(L2, B(L1).Yol, false); // ikinci bölme hiç açılmadıysa birincinin klasörüyle başlar
        Odakla(cift ? L2 : L1);
    }

    void KaroDegis(object? s, RoutedEventArgs? e) => GorunumUygula();

    void GorunumUygula()
    {
        bool karo = KaroDugme.IsChecked == true;
        foreach (var l in new[] { L1, L2 })
        {
            l.View = karo ? null : (GridView)FindResource("Sutunlar");
            l.ItemTemplate = karo ? (DataTemplate)FindResource("Karo") : null;
            l.ItemsPanel = karo ? (ItemsPanelTemplate)FindResource("KaroPanel") : listePaneli;
            l.ItemContainerStyle = karo ? karoStil : satirStil;
            ScrollViewer.SetHorizontalScrollBarVisibility(l, karo ? ScrollBarVisibility.Disabled : ScrollBarVisibility.Auto); // karolar alt satıra geçsin
        }
    }

    void BolmeOdak(object s, KeyboardFocusChangedEventArgs e) => Odakla((ListView)s, false);
    void SecimDegisti(object s, SelectionChangedEventArgs e) { if (s == aktif) { DurumYaz(); Onizle(); } }

    void Odakla(ListView l, bool klavye = true)
    {
        bool degisti = aktif != l;
        aktif = l;
        (L1.Opacity, L2.Opacity) = (l == L1 ? 1 : .72, l == L2 ? 1 : .72); // etkin bölme belli olsun
        var zincir = Zincir(B(l).Yol);
        Kirintilar.ItemsSource = zincir.Select((y, n) => new Yer(KlasorAd(y).TrimEnd('\\'), y, "", Kalin: n == zincir.Count - 1)).ToList();
        YerIsaretle();
        Dispatcher.BeginInvoke(KirintiKaydir.ScrollToRightEnd, System.Windows.Threading.DispatcherPriority.Loaded); // uzun yolda son klasör görünsün
        Title = B(l).Ad + " \u2013 Dosyalar";
        DurumYaz();
        if (degisti) Onizle();
        if (klavye && !l.IsKeyboardFocusWithin) l.Focus();
    }

    // ---------- yol çubuğu
    void KirintiTikla(object s, RoutedEventArgs e) => Git(aktif, ((Yer)((FrameworkElement)s).DataContext).Yol);

    void AdresDuzenle(object? s, MouseButtonEventArgs? e)
    {
        (KirintiKutu.Visibility, Adres.Visibility, Adres.Text) = (Visibility.Hidden, Visibility.Visible, B(aktif).Yol == Ag ? "" : B(aktif).Yol);
        Dispatcher.BeginInvoke(() => { Adres.Focus(); Adres.SelectAll(); });
    }

    void AdresBitti(object s, KeyboardFocusChangedEventArgs e) => (KirintiKutu.Visibility, Adres.Visibility) = (Visibility.Visible, Visibility.Collapsed);
    void AdresTus(object s, KeyEventArgs e) { if (e.Key == Key.Enter) { Git(aktif, AdresCoz(Adres.Text)); aktif.Focus(); } }

    // ---------- gezinme
    /// Klasörü (ya da ağ / FTP konumunu) açar. Varlık denetimi ve okuma arka planda yapılır: yavaş ya da kopuk bir ağ
    /// yolu pencereyi dondurmaz. Oturum gerekiyorsa sorar (FTP: kendi penceremiz, ağ paylaşımı: Windows'unki) ve yeniden dener.
    async void Git(ListView l, string yol, bool gecmis = true, bool girisDenendi = false)
    {
        var b = B(l);
        int istek = ++b.Istek;
        if (!b.Yuklendi) { b.Bekleyen = yol; Sekmeler.Items.Refresh(); }
        if (l == aktif && (!b.Yuklendi || yol != b.Yol)) Durum.Text = "Açılıyor: " + KlasorAd(yol) + "\u2026";
        bool gizli = GizliDugme.IsChecked == true;
        Exception? hata = null;
        string bos = "";
        var liste = await Task.Run(() =>
        {
            try
            {
                if (yol != Bilgisayar && !Sanal(yol))
                {
                    if (File.Exists(yol)) yol = Path.GetDirectoryName(yol)!; // dosya yolu yazıldıysa klasörüne
                    // Ağ yolunda "yok" yanıtı oturum gerektiği anlamına gelebilir: asıl hatayı okuma versin.
                    else if (!Directory.Exists(yol) && !yol.StartsWith(@"\\")) throw new DirectoryNotFoundException("Klasör bulunamadı: " + yol);
                }
                var okunan = Oku(yol, gizli);
                bos = BosAlan(yol);
                return okunan;
            }
            catch (Exception h) { hata = h; return null; }
        });
        if (istek != b.Istek) return; // bu arada başka yere gidildi ya da arama başladı
        if (liste == null)
        {
            if (hata is Ftp.GirisGerek g)
            {
                if (Ftp.GirisSor(this, Ftp.Kok(yol), g.Reddedildi) is { } yeniKok) { Git(l, yeniKok + Ftp.Ayir(yol).Yol, gecmis, true); return; }
            }
            else if (!girisDenendi && yol.StartsWith(@"\\") && GirisHatasi(hata!))
            {
                IntPtr hwnd = Hwnd;
                if (await Sistem.Sta(() => AgBaglan(hwnd, yol)) == 0 && istek == b.Istek) { Git(l, yol, gecmis, true); return; }
                if (istek != b.Istek) return;
            }
            if (!b.Yuklendi) Git(l, Bilgisayar, false); // yeni sekme açılamadıysa boş kalmasın
            if (l == aktif) Bildir(hata is Ftp.GirisGerek ? "Oturum açılmadı: " + Ftp.Ad(Ftp.Kok(yol)) : hata!.Message.Trim().TrimEnd('.'));
            return;
        }
        bool ayni = b.Yuklendi && b.Yol == yol;
        if (gecmis && !ayni && b.Yuklendi) { b.Geri.Push(b.Yol); b.Ileri.Clear(); }
        b.Ara?.Cancel();
        (b.Yol, b.Yuklendi, b.Bekleyen, b.Hepsi, b.Bos, b.Aranan) = (yol, true, null, liste, bos, null);
        if (!ayni && l == aktif && B(l) == b && Suz.Text != "") Suz.Text = "";
        if (!ayni || b.Izle == null) Izle(b);
        Sekmeler.Items.Refresh();
        if (B(l) == b)
        {
            Goster(l);
            if (!ayni) Kaydirici(l)?.ScrollToTop(); // yeni klasör baştan görünsün
            if (l == aktif) Odakla(l, false);
        }
        if (!ayni && (Ftp.Mi(yol) || yol.StartsWith(@"\\"))) _ = Task.Run(() => AgHatirla(yol));
        if (yol == Ag) AgKesfiEkle(l, b, istek);
    }

    static ScrollViewer? Kaydirici(DependencyObject d)
    {
        for (int i = 0; i < VisualTreeHelper.GetChildrenCount(d); i++)
        {
            var c = VisualTreeHelper.GetChild(d, i);
            if (c is ScrollViewer s) return s;
            if (Kaydirici(c) is { } alt) return alt;
        }
        return null;
    }

    static string BosAlan(string yol)
    {
        try { if (yol != Bilgisayar && !Sanal(yol) && Path.GetPathRoot(yol) is { Length: > 0 } kok && !kok.StartsWith(@"\\")) return $"{kok.TrimEnd('\\')} {BoyutYaz(new DriveInfo(kok).AvailableFreeSpace)} boş"; } catch { }
        return "";
    }

    static string TurAd(string ad) => Path.GetExtension(ad).TrimStart('.').ToUpperInvariant() is { Length: > 0 } uz ? uz + " dosyası" : "Dosya";
    const string BagTur = "Bağlantı"; // FTP'de sembolik bağlantı: dosyayı da klasörü de gösterebilir

    static Oge OgeYap(FileSystemInfo f, string? ad = null, string? tur = null)
    {
        bool k = (f.Attributes & FileAttributes.Directory) != 0;
        return new Oge { Yol = f.FullName, Ad = ad ?? f.Name, Klasor = k, Tarih = f.LastWriteTime, Boyut = k ? -1 : ((FileInfo)f).Length, Tur = tur ?? (k ? "Klasör" : TurAd(f.Name)) };
    }

    static List<Oge> Oku(string yol, bool gizli)
    {
        if (yol == Bilgisayar)
            return DriveInfo.GetDrives().Where(d => d.IsReady).Select(d => new Oge
            {
                Yol = d.Name, Ad = SurucuAd(d), Klasor = true, Surucu = true, Boyut = d.TotalSize, Tur = BoyutYaz(d.AvailableFreeSpace) + " boş",
            }).ToList();
        if (yol == Ag) return AgOku();
        if (Sunucu(yol)) return Paylasimlar(yol, gizli);
        if (Ftp.Mi(yol))
            return Ftp.Listele(yol).Where(g => gizli || !g.Ad.StartsWith('.')).Select(g => new Oge
            {
                Yol = Ftp.Birlestir(yol, g.Ad), Ad = g.Ad, Klasor = g.Klasor, Tarih = g.Tarih, Boyut = g.Klasor ? -1 : g.Boyut, Tur = g.Bag ? BagTur : g.Klasor ? "Klasör" : TurAd(g.Ad),
            }).ToList();
        return new DirectoryInfo(yol).EnumerateFileSystemInfos()
            .Where(f => gizli || (f.Attributes & (FileAttributes.Hidden | FileAttributes.System)) == 0).Select(f => OgeYap(f)).ToList();
    }

    // Klasör değişince (başka programdan da) liste yenilenir; art arda olaylar tek yenilemede toplanır.
    void Izle(Bolme b)
    {
        b.Izle?.Dispose();
        b.Izle = null;
        if (b.Yol == Bilgisayar || Sanal(b.Yol)) return;
        try
        {
            var w = b.Izle = new FileSystemWatcher(b.Yol) { NotifyFilter = NotifyFilters.FileName | NotifyFilters.DirectoryName | NotifyFilters.Size | NotifyFilters.LastWrite, EnableRaisingEvents = true };
            bool bekliyor = false;
            void Degisti(object? s, EventArgs e)
            {
                if (bekliyor) return;
                bekliyor = true;
                Dispatcher.BeginInvoke(async () =>
                {
                    await Task.Delay(500);
                    bekliyor = false;
                    if (b.Izle == w && b.Aranan == null && (B(L1) == b || ikinci == b)) Git(ikinci == b ? L2 : L1, b.Yol, false);
                });
            }
            w.Created += Degisti; w.Deleted += Degisti; w.Renamed += Degisti; w.Changed += Degisti;
        }
        catch { } // ağ yolu vb.: izleme yoksa F5
    }

    void Goster(ListView l)
    {
        var b = B(l);
        IEnumerable<Oge> q = b.Hepsi;
        if (l == aktif && b.Aranan == null && Suz.Text.Trim() is { Length: > 0 } s) q = q.Where(o => o.Ad.Contains(s, StringComparison.CurrentCultureIgnoreCase));
        var ad = StringComparer.Create(Bicim.Tr, true);
        var sirali = q.OrderByDescending(o => o.Klasor); // klasörler hep üstte
        bool az = b.Azalan;
        var secili = l.SelectedItems.Cast<Oge>().Select(o => o.Yol).ToHashSet();
        l.ItemsSource = (b.Sira switch
        {
            "Tarih" => az ? sirali.ThenByDescending(o => o.Tarih) : sirali.ThenBy(o => o.Tarih),
            "Boyut" => az ? sirali.ThenByDescending(o => o.Boyut) : sirali.ThenBy(o => o.Boyut),
            "Tur" => az ? sirali.ThenByDescending(o => o.Tur, ad) : sirali.ThenBy(o => o.Tur, ad),
            _ => az ? sirali.ThenByDescending(o => o.Ad, ad) : sirali.ThenBy(o => o.Ad, ad),
        }).ToList();
        if (secili.Count > 0) foreach (Oge o in l.Items) if (secili.Contains(o.Yol)) l.SelectedItems.Add(o); // yenilemede seçim kalsın
        if (l == aktif) DurumYaz();
    }

    void DurumYaz()
    {
        var b = B(aktif);
        int n = aktif.Items.Count, sec = aktif.SelectedItems.Count;
        long boyut = aktif.SelectedItems.Cast<Oge>().Where(o => !o.Klasor && o.Boyut > 0).Sum(o => o.Boyut);
        string m = b.Aranan != null ? $"\u201C{b.Aranan}\u201D için {n} sonuç" + (n >= AramaSiniri ? $" (ilk {AramaSiniri})" : "") + "  ·  Esc: klasöre dön"
            : $"{n} öğe" + (n != b.Hepsi.Count ? $" (toplam {b.Hepsi.Count})" : "");
        if (sec > 0) m += $"  ·  {sec} seçili" + (boyut > 0 ? ", " + BoyutYaz(boyut) : "");
        if (b.Bos != "") m += "  ·  " + b.Bos;
        if (bildirim is var (yazi, bitis) && DateTime.Now < bitis) m = yazi + "   ·   " + m;
        Durum.Text = m;
        bool secili = sec > 0 && !Kokte;
        foreach (var d in Komutlar.Children.OfType<Button>())
            d.IsEnabled = (string)d.Tag switch { "yapistir" => !Kokte && b.Aranan == null, "ozellik" => sec == 1 ? !Sanal(((Oge)aktif.SelectedItem).Yol) : sec == 0 && !Kokte && !Ftp.Mi(b.Yol), _ => secili };
    }

    /// Durum çubuğunda birkaç saniye öne çıkan bildirim (işlem sonucu, hata).
    (string Yazi, DateTime Bitis)? bildirim;
    void Bildir(string yazi) { bildirim = (yazi, DateTime.Now.AddSeconds(8)); DurumYaz(); }

    void SiraDegis(ListView l, string a)
    {
        var b = B(l);
        (b.Azalan, b.Sira) = (b.Sira == a && !b.Azalan, a);
        Goster(l);
    }

    void BaslikTikla(object s, RoutedEventArgs e) { if (e.OriginalSource is GridViewColumnHeader { Tag: string a }) SiraDegis((ListView)s, a); }

    void GeriTikla(object? s, RoutedEventArgs? e) { var b = B(aktif); if (b.Geri.Count > 0) { b.Ileri.Push(b.Yol); Git(aktif, b.Geri.Pop(), false); } }
    void IleriTikla(object? s, RoutedEventArgs? e) { var b = B(aktif); if (b.Ileri.Count > 0) { b.Geri.Push(b.Yol); Git(aktif, b.Ileri.Pop(), false); } }
    void YukariTikla(object? s, RoutedEventArgs? e) { var b = B(aktif); if (b.Aranan != null) Git(aktif, b.Yol, false); else if (b.Yol != Bilgisayar) Git(aktif, Ust(b.Yol)); }
    void YenileTikla(object? s, RoutedEventArgs? e) { Git(L1, B(L1).Yol, false); if (CiftDugme.IsChecked == true) Git(L2, ikinci.Yol, false); YerleriDoldur(); }

    // ---------- süzme ve alt klasörlerde arama
    const int AramaSiniri = 5000;

    void SuzDegis(object s, TextChangedEventArgs e)
    {
        if (!IsLoaded) return;
        SuzIpucu.Visibility = Suz.Text == "" ? Visibility.Visible : Visibility.Collapsed;
        var b = B(aktif);
        if (b.Aranan == null) Goster(aktif);
        else if (Suz.Text == "") Git(aktif, b.Yol, false); // arama kutusu boşaldı: klasöre dön
    }

    void SuzTus(object s, KeyEventArgs e) { if (e.Key == Key.Enter) { Ara(aktif, Suz.Text.Trim()); e.Handled = true; } }

    void IcerikDegis(object s, RoutedEventArgs e)
    {
        SuzIpucu.Text = IcerikDugme.IsChecked == true ? "Enter: dosya içeriğinde ara" : "Süz  ·  Enter: alt klasörlerde ara";
        Suz.Focus();
    }

    const long IcerikSiniri = 20 * 1024 * 1024; // daha büyük dosyalar içerik aramasında atlanır

    /// Metin dosyasında terimi arar (büyük-küçük harf ayırmaz); bulursa "satır no: satır", ikili dosyada ya da bulunamazsa null.
    public static string? IcerikteBul(string yol, string terim)
    {
        try
        {
            using var akis = new FileStream(yol, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete);
            var bas = new byte[4096];
            int n = akis.Read(bas, 0, bas.Length);
            bool utf16 = n >= 2 && (bas[0] == 0xFF && bas[1] == 0xFE || bas[0] == 0xFE && bas[1] == 0xFF);
            if (!utf16 && Array.IndexOf(bas, (byte)0, 0, n) >= 0) return null; // ikili dosya
            akis.Position = 0;
            using var okur = new StreamReader(akis, true);
            for (int no = 1; okur.ReadLine() is { } satir; no++)
                if (satir.Contains(terim, StringComparison.CurrentCultureIgnoreCase))
                {
                    satir = satir.Trim();
                    return $"{no}: {(satir.Length > 90 ? satir[..90] + "\u2026" : satir)}";
                }
        }
        catch { } // kilitli / erişilemeyen dosya
        return null;
    }

    /// Etkin klasörün altındaki her şeyde adı arar; sonuçlar göreli yolla listelenir.
    async void Ara(ListView l, string terim)
    {
        var b = B(l);
        if (terim == "") return;
        if (Islemsiz(b.Yol) || Ftp.Mi(b.Yol)) { Bildir("Alt klasör araması yalnız yerel ve ağ klasörlerinde yapılır; burada yazdıkça süzebilirsin"); return; }
        b.Istek++; // süren bir klasör okuması sonuçların üstüne yazmasın
        b.Ara?.Cancel();
        var iptal = b.Ara = new CancellationTokenSource();
        b.Aranan = terim;
        Durum.Text = "Alt klasörlerde aranıyor\u2026";
        string kok = b.Yol, desen = terim.Contains('*') || terim.Contains('?') ? terim : "*" + terim + "*";
        bool gizli = GizliDugme.IsChecked == true, icerik = IcerikDugme.IsChecked == true;
        if (icerik) Durum.Text = "Dosya içeriklerinde aranıyor\u2026";
        var sonuc = await Task.Run(() =>
        {
            var bulunan = new List<Oge>();
            var secenek = new EnumerationOptions { RecurseSubdirectories = true, IgnoreInaccessible = true, MatchCasing = MatchCasing.CaseInsensitive, AttributesToSkip = gizli ? 0 : FileAttributes.Hidden | FileAttributes.System };
            try
            {
                if (icerik)
                {
                    int taranan = 0;
                    foreach (var f in new DirectoryInfo(kok).EnumerateFiles("*", secenek))
                    {
                        if (iptal.IsCancellationRequested || bulunan.Count >= AramaSiniri) break;
                        if (++taranan % 200 == 0) { int t = taranan, bl = bulunan.Count; Dispatcher.BeginInvoke(() => { if (b.Ara == iptal && B(aktif) == b) Durum.Text = $"Dosya içeriklerinde aranıyor\u2026 {t} dosya tarandı, {bl} bulundu  ·  Esc: durdur"; }); }
                        if (f.Length <= IcerikSiniri && IcerikteBul(f.FullName, terim) is { } satir) bulunan.Add(OgeYap(f, Path.GetRelativePath(kok, f.FullName), satir));
                    }
                }
                else foreach (var f in new DirectoryInfo(kok).EnumerateFileSystemInfos(desen, secenek))
                {
                    if (iptal.IsCancellationRequested || bulunan.Count >= AramaSiniri) break;
                    bulunan.Add(OgeYap(f, Path.GetRelativePath(kok, f.FullName)));
                }
            }
            catch { }
            return bulunan;
        });
        if (iptal.IsCancellationRequested || b.Ara != iptal) return;
        b.Hepsi = sonuc;
        if (B(l) == b) Goster(l);
    }

    // ---------- önizleme
    static readonly HashSet<string> ResimUz = new(StringComparer.OrdinalIgnoreCase) { ".png", ".jpg", ".jpeg", ".gif", ".bmp", ".tif", ".tiff", ".ico", ".webp", ".jfif", ".heic" };
    static readonly HashSet<string> MedyaUz = new(StringComparer.OrdinalIgnoreCase) { ".mp3", ".wav", ".wma", ".m4a", ".aac", ".flac", ".mp4", ".m4v", ".mov", ".avi", ".wmv", ".mkv", ".webm" };
    static readonly HashSet<string> MetinUz = new(StringComparer.OrdinalIgnoreCase)
    {
        ".txt", ".md", ".log", ".ini", ".cfg", ".conf", ".csv", ".tsv", ".json", ".xml", ".xaml", ".yml", ".yaml", ".toml", ".html", ".htm", ".css", ".js", ".ts", ".jsx", ".tsx",
        ".cs", ".csproj", ".sln", ".props", ".c", ".h", ".cpp", ".hpp", ".java", ".kt", ".gradle", ".py", ".rb", ".go", ".rs", ".php", ".sql", ".sh", ".bat", ".cmd", ".ps1", ".reg", ".gitignore", ".srt", ".svg",
    };
    int onizSira;
    bool oynuyor;

    void OnizDegis(object? s, RoutedEventArgs? e)
    {
        OnizSutun.Width = OnizDugme.IsChecked == true ? new GridLength(330) : new GridLength(0);
        Onizle();
    }

    void OynatTikla(object s, RoutedEventArgs e)
    {
        if (oynuyor) Medya.Pause(); else Medya.Play();
        oynuyor = !oynuyor;
        OynatDugme.Content = oynuyor ? "\uE769" : "\uE768";
    }

    void MedyaBitti(object s, RoutedEventArgs e) { Medya.Stop(); oynuyor = false; OynatDugme.Content = "\uE768"; }

    /// Seçili tek öğeyi gösterir: resim, metin (ilk 200 KB), ses / video; diğerlerinde Windows'un küçük resmi (PDF, Office…) ya da simgesi.
    /// FTP'deki resim ve metin dosyaları (8 MB'a kadar) önce geçici klasöre indirilir.
    async void Onizle()
    {
        int sira = ++onizSira;
        Medya.Close();
        (oynuyor, OynatDugme.Content, OnizResim.Source, OnizMetin.Text) = (false, "\uE768", null, "");
        (OnizResim.Visibility, OnizMetin.Visibility, OnizMedya.Visibility) = (Visibility.Visible, Visibility.Collapsed, Visibility.Collapsed);
        if (OnizDugme.IsChecked != true) return;
        OnizAd.Opacity = aktif.SelectedItems.Count == 1 ? 1 : .55; // ipucu yazısı dosya adı gibi öne çıkmasın
        if (aktif.SelectedItems.Count != 1)
        {
            (OnizAd.Text, OnizBilgi.ItemsSource) = (aktif.SelectedItems.Count > 1 ? $"{aktif.SelectedItems.Count} öğe seçili" : "Önizleme için bir dosyaya tıkla", null);
            return;
        }
        var o = (Oge)aktif.SelectedItem;
        string uz = Path.GetExtension(o.Yol), yol = o.Yol;
        var bilgi = new List<KeyValuePair<string, string>> { new("Tür", o.Tur) };
        if (o.Boyut >= 0 && !o.Surucu) bilgi.Add(new("Boyut", BoyutYaz(o.Boyut)));
        if (o.Tarih != default) bilgi.Add(new("Değiştirilme", o.TarihYazi));
        if (!o.Surucu && Ust(o.Yol) is var konum && konum != Bilgisayar && konum != Ag) bilgi.Add(new("Konum", konum));
        // Sonradan öğrenilen ayrıntı (piksel boyutu, öğe sayısı, durum) listenin sonuna eklenir.
        void Yaz(string? anahtar = null, string deger = "") => OnizBilgi.ItemsSource = anahtar == null ? bilgi : bilgi.Append(new KeyValuePair<string, string>(anahtar, deger)).ToList();
        OnizAd.Text = AdAl(o.Yol) is { Length: > 0 } a ? a : o.Ad;
        Yaz();
        try
        {
            if (Sanal(yol))
            {
                bool inebilir = Ftp.Mi(yol) && !o.Klasor && o.Boyut is >= 0 and <= 8 * 1024 * 1024 && (ResimUz.Contains(uz) || MetinUz.Contains(uz));
                if (!inebilir)
                {
                    var simge = await Task.Run(() => Sistem.Simge(SimgeKaynak(o), 256));
                    if (sira == onizSira) OnizResim.Source = simge;
                    return;
                }
                await Task.Delay(250); // seçim hızla değişirken her dosya inmesin
                if (sira != onizSira) return;
                Yaz("Durum", "İndiriliyor\u2026");
                yol = await FtpGecici(o);
                if (sira != onizSira) return;
                Yaz();
            }
            if (o.Klasor)
            {
                var (resim, adet) = await Task.Run(() => (Sistem.Simge(yol, 256), o.Surucu ? -1 : Directory.EnumerateFileSystemEntries(yol).Take(100000).Count()));
                if (sira != onizSira) return;
                OnizResim.Source = resim;
                if (adet >= 0) Yaz("İçerik", $"{adet} öğe");
            }
            else if (ResimUz.Contains(uz))
            {
                var (resim, en, boy) = await Task.Run(() =>
                {
                    int w, h;
                    using (var akis = File.OpenRead(yol)) { var kare = BitmapDecoder.Create(akis, BitmapCreateOptions.DelayCreation, BitmapCacheOption.None).Frames[0]; (w, h) = (kare.PixelWidth, kare.PixelHeight); }
                    var r = new BitmapImage();
                    r.BeginInit();
                    r.CacheOption = BitmapCacheOption.OnLoad; // dosya kilitli kalmasın
                    r.UriSource = new Uri(yol);
                    if (w > 1400) r.DecodePixelWidth = 1400; // dev fotoğrafı küçülterek çöz
                    r.EndInit();
                    r.Freeze();
                    return ((ImageSource)r, w, h);
                });
                if (sira != onizSira) return;
                OnizResim.Source = resim;
                Yaz("Boyutlar", $"{en} × {boy} piksel");
            }
            else if (MetinUz.Contains(uz) || uz == "" && o.Boyut < 65536)
            {
                string metin = await Task.Run(() =>
                {
                    using var okur = new StreamReader(yol, true);
                    var tampon = new char[200_000];
                    int n = okur.ReadBlock(tampon, 0, tampon.Length);
                    return new string(tampon, 0, n) + (okur.EndOfStream ? "" : "\n\u2026");
                });
                if (sira != onizSira) return;
                if (metin.Contains('\0')) throw new InvalidDataException(); // ikili dosya
                (OnizMetin.Text, OnizMetin.Visibility, OnizResim.Visibility) = (metin, Visibility.Visible, Visibility.Collapsed);
            }
            else if (MedyaUz.Contains(uz))
            {
                (OnizMedya.Visibility, OnizResim.Visibility) = (Visibility.Visible, Visibility.Collapsed);
                Medya.Source = new Uri(yol);
                Medya.Play(); Medya.Pause(); // ilk kareyi göster, oynatmayı kullanıcı başlatsın
            }
            else
            {
                var resim = await Task.Run(() => Sistem.Simge(yol, 512, true));
                if (sira != onizSira) return;
                OnizResim.Source = resim;
            }
        }
        catch { if (sira == onizSira) { OnizResim.Source = o.Simge; OnizResim.Visibility = Visibility.Visible; OnizMetin.Visibility = OnizMedya.Visibility = Visibility.Collapsed; Yaz("Durum", "Önizlenemedi"); } }
    }

    // ---------- işlemler
    List<Oge> Secili => aktif.SelectedItems.Cast<Oge>().ToList();
    bool Kokte => Islemsiz(B(aktif).Yol);

    void CiftTik(object s, MouseButtonEventArgs e)
    {
        if (e.ChangedButton != MouseButton.Left || e.OriginalSource is not DependencyObject d) return;
        if (ItemsControl.ContainerFromElement((ListView)s, d) is ListViewItem { DataContext: Oge o }) { Calistir(o); return; }
        // Boş alana çift tık: geri (geçmiş yoksa üst klasör). Sütun başlığı ve kaydırma çubuğu boş alan sayılmaz.
        for (var u = d; u != null && u != s; u = u is Visual ? VisualTreeHelper.GetParent(u) : LogicalTreeHelper.GetParent(u))
            if (u is GridViewColumnHeader or ScrollBar) return;
        Odakla((ListView)s, false);
        if (B(aktif).Geri.Count > 0) GeriTikla(null, null); else YukariTikla(null, null);
    }

    async void Calistir(Oge o)
    {
        if (o.Klasor) { Git(aktif, o.Yol); return; }
        if (!Ftp.Mi(o.Yol)) { Uygulamalar.Ac(o.Yol); return; }
        var l = aktif;
        // FTP bağlantısı klasörü de gösterebilir: listelenebiliyorsa klasör gibi aç.
        if (o.Tur == BagTur && await Task.Run(() => { try { Ftp.Listele(o.Yol); return true; } catch { return false; } })) { Git(l, o.Yol); return; }
        FtpAc(o);
    }

    void GeriAlTikla(object s, RoutedEventArgs e) => GeriAl();

    // ---------- kendi başlık çubuğumuz ve komut çubuğu
    // Ekranı kaplayan pencere, çerçeve kalınlığı kadar ekranın dışına taşar: içerik o kadar içeri alınır.
    void PencereDurumu(object? s, EventArgs e)
    {
        var k = SystemParameters.WindowResizeBorderThickness;
        Kok.Margin = WindowState == WindowState.Maximized ? new Thickness(k.Left + 4, k.Top + 4, k.Right + 4, k.Bottom + 4) : default;
    }

    // Sekmeler çoğalınca pencere düğmelerinin ve sürükleme alanının üstüne taşmasın (fazlası kaydırılır).
    void SekmeAlanBoyut(object s, SizeChangedEventArgs e) => Sekmeler.MaxWidth = Math.Max(140, e.NewSize.Width - 300);

    void YanDegis(object? s, RoutedEventArgs? e) => YanSutun.Width = new GridLength(YanDugme.IsChecked == true ? 214 : 0);

    void AyarTikla(object s, RoutedEventArgs e) => Ayarlar.Ac();

    void MenuAc(object dugme, params MenuItem[] ogeler)
    {
        var m = new ContextMenu { PlacementTarget = (UIElement)dugme, Placement = PlacementMode.Bottom, VerticalOffset = 4, BorderBrush = new SolidColorBrush(Color.FromArgb(0x40, 255, 255, 255)), BorderThickness = new Thickness(1) };
        foreach (var o in ogeler) m.Items.Add(o);
        m.IsOpen = true;
    }

    void YeniTikla(object s, RoutedEventArgs e) =>
        MenuAc(s, MenuOge("Yeni klasör", () => YeniKlasorTikla(null, null), "Ctrl+Shift+N"), MenuOge("Yeni metin belgesi", YeniDosya));

    void SiraTikla(object s, RoutedEventArgs e)
    {
        var (l, b) = (aktif, B(aktif));
        MenuAc(s, new[] { ("Ad", "Ad"), ("Değiştirilme", "Tarih"), ("Tür", "Tur"), ("Boyut", "Boyut") }
            .Select(p => MenuOge(p.Item1 + (b.Sira == p.Item2 ? b.Azalan ? "  \u2193" : "  \u2191" : ""), () => SiraDegis(l, p.Item2))).ToArray());
    }

    void KomutTikla(object s, RoutedEventArgs e)
    {
        switch (((FrameworkElement)s).Tag)
        {
            case "kes": Panoya(true); break;
            case "kopyala": Panoya(false); break;
            case "yapistir": Yapistir(); break;
            case "adlandir": YenidenAdlandir(); break;
            case "sil": Sil(false); break;
            case "ozellik": OzellikGoster(); break;
        }
    }

    void OzellikGoster() { if (Secili is [var o]) { if (!Sanal(o.Yol)) Ozellikler(o.Yol); } else if (!Kokte && !Ftp.Mi(B(aktif).Yol)) Ozellikler(B(aktif).Yol); }

    static readonly Dictionary<string, string> menuSimge = new()
    {
        ["Aç"] = "\uE8E5", ["Yeni sekmede aç"] = "\uE8A7", ["Kes"] = "\uE8C6", ["Kopyala"] = "\uE8C8", ["Yapıştır"] = "\uE77F",
        ["Yeniden adlandır"] = "\uE8AC", ["Toplu yeniden adlandır\u2026"] = "\uE8AC", ["Sil (geri dönüşüm kutusu)"] = "\uE74D", ["Sil"] = "\uE74D",
        ["Zip'e sıkıştır"] = "\uF012", ["Klasöre çıkar"] = "\uF012", ["Özellikler"] = "\uE946", ["Yeni klasör"] = "\uE8F4", ["Yeni metin belgesi"] = "\uE7C3",
        ["Burada PowerShell aç"] = "\uE756", ["Yolu kopyala"] = "\uE71B", ["Tümünü seç"] = "\uE8B3", ["Sırala"] = "\uE8CB",
        ["Sık kullanılanlara ekle"] = "\uE734", ["Sık kullanılanlardan kaldır"] = "\uE8D9", ["Diğer seçenekler"] = "\uE712",
        ["İndirilenler'e indir"] = "\uE896", ["Sunucuya bağlan\u2026"] = "\uE968", ["Ağ sürücüsü bağla\u2026"] = "\uE8CE", ["Geri al"] = "\uE7A7", ["Yinele"] = "\uE7A6",
    };

    static MenuItem MenuOge(string baslik, Action is_, string kisayol = "")
    {
        var m = new MenuItem { Header = baslik, InputGestureText = kisayol };
        if (menuSimge.TryGetValue(baslik.Split(':')[0], out var g)) m.Icon = new TextBlock { Text = g, FontFamily = (FontFamily)Application.Current.FindResource("Simge"), FontSize = 14 };
        m.Click += (_, _) => is_();
        return m;
    }

    /// Windows kabuk eklentilerinin komutları (WinRAR, antivirüs, Gönder…) kendi menümüzün içinde. Alt menü ilk açıldığında,
    /// kabuğun kendi iş parçacığında yüklenir: sağ tık anında açılır ve yavaş bir eklenti pencereyi dondurmaz.
    /// Shift+sağ tık kabuğun ek komutlarını da getirir.
    MenuItem KabukAltMenu(ContextMenu menu, List<string> yollar, string klasor)
    {
        var ust = MenuOge("Diğer seçenekler", () => { });
        ust.Items.Add(new MenuItem { Header = "Yükleniyor\u2026", IsEnabled = false });
        KabukMenu.Oturum? oturum = null;
        bool genis = Keyboard.Modifiers.HasFlag(ModifierKeys.Shift), istendi = false, kapandi = false;
        IntPtr hwnd = Hwnd;
        ust.SubmenuOpened += async (_, e) =>
        {
            if (e.OriginalSource != ust || istendi) return;
            istendi = true;
            var o = await Sistem.Kabukta(() => KabukMenu.Ac(hwnd, yollar, klasor, genis));
            if (kapandi) { if (o != null) _ = Sistem.Kabukta(() => { o.Dispose(); return 0; }); return; } // yüklenirken menü kapandı
            oturum = o;
            ust.Items.Clear();
            if (o == null || o.Kalemler.Count == 0) ust.Items.Add(new MenuItem { Header = "Başka komut yok", IsEnabled = false });
            else KabukDoldur(ust.Items, o.Kalemler, o);
        };
        RoutedEventHandler? kapat = null;
        // Tıklanan komut menü kapandıktan sonra çalışır: kabuk nesnesi ondan sonra, aynı iş parçacığının sırasında bırakılır.
        kapat = (_, _) =>
        {
            menu.Closed -= kapat;
            kapandi = true;
            Dispatcher.BeginInvoke(() => { if (oturum is { } o) _ = Sistem.Kabukta(() => { o.Dispose(); return 0; }); }, System.Windows.Threading.DispatcherPriority.ApplicationIdle);
        };
        menu.Closed += kapat;
        return ust;
    }

    /// Menü gruplarını ayıran ince çizgi (temanınkinden biraz belirgin).
    Separator Cizgi() => new() { Template = (ControlTemplate)FindResource("CizgiSablon") };

    void KabukDoldur(ItemCollection hedef, List<KabukMenu.Kalem> kalemler, KabukMenu.Oturum oturum)
    {
        foreach (var k in kalemler)
        {
            if (k.Ayrac) { hedef.Add(Cizgi()); continue; }
            var m = new MenuItem { Header = k.Ad, IsEnabled = k.Etkin, IsChecked = k.Isaretli };
            if (k.Simge != null) m.Icon = new Image { Source = k.Simge, Width = 16, Height = 16 };
            if (k.Alt != null) KabukDoldur(m.Items, k.Alt, oturum);
            else m.Click += (_, _) => _ = Sistem.Kabukta(() => { oturum.Calistir(k.Komut); return 0; });
            hedef.Add(m);
        }
    }

    void ListeMenu(object s, ContextMenuEventArgs e) { if (!MenuKur((ListView)s)) e.Handled = true; }

    bool MenuKur(ListView l)
    {
        Odakla(l, false);
        var m = l.ContextMenu!.Items;
        m.Clear();
        var sec = Secili;
        var b = B(l);
        string yol = b.Yol;
        // liste: içinde dosya işlemi olmayan görünüm (sürücüler, ağ, paylaşımlar)
        bool liste = Islemsiz(yol), ftp = Ftp.Mi(yol), ara = b.Aranan != null, cift = CiftDugme.IsChecked == true, yazilir = !liste && !ara;
        if (sec.Count > 0)
        {
            m.Add(MenuOge("Aç", () => sec.ForEach(Calistir), "Enter"));
            if (sec.Count == 1 && !sec[0].Klasor && !ftp) m.Add(MenuOge("Birlikte aç\u2026", () => System.Diagnostics.Process.Start("rundll32.exe", $"shell32.dll,OpenAs_RunDLL {sec[0].Yol}")));
            if (sec.Count == 1 && sec[0].Klasor)
            {
                m.Add(MenuOge("Yeni sekmede aç", () => SekmeAc(sec[0].Yol)));
                if (cift) m.Add(MenuOge("Diğer bölmede aç", () => Git(Diger, sec[0].Yol)));
                m.Add(MenuOge(SikOku().Contains(sec[0].Yol) ? "Sık kullanılanlardan kaldır" : "Sık kullanılanlara ekle", () => SikDegistir(sec[0].Yol)));
                if (yol == Ag && AgKayitli().Contains(sec[0].Yol, StringComparer.OrdinalIgnoreCase))
                    m.Add(MenuOge(Ftp.Mi(sec[0].Yol) ? "Listeden kaldır ve parolayı unut" : "Listeden kaldır", () => { AgUnut(sec[0].Yol); YenileTikla(null, null); }));
                if (sec[0].Surucu && AgSurucuHedef(sec[0].Yol) != "") m.Add(MenuOge("Ağ sürücüsünün bağlantısını kes", () => SurucuKes(sec[0].Yol)));
            }
            if (ara && sec.Count == 1) m.Add(MenuOge("Bulunduğu klasöre git", () => Git(aktif, Path.GetDirectoryName(sec[0].Yol)!)));
            if (!liste)
            {
                m.Add(Cizgi());
                m.Add(MenuOge("Kes", () => Panoya(true), "Ctrl+X"));
                m.Add(MenuOge("Kopyala", () => Panoya(false), "Ctrl+C"));
            }
        }
        if (yazilir && (Clipboard.ContainsFileDropList() || ftpPano != null)) m.Add(MenuOge("Yapıştır", Yapistir, "Ctrl+V"));
        if (sec.Count > 0 && !liste)
        {
            if (ftp) m.Add(MenuOge("İndirilenler'e indir", () => Islem(2, sec.Select(o => o.Yol), Indirilenler)));
            if (cift && !Islemsiz(B(Diger).Yol))
            {
                m.Add(MenuOge("Diğer bölmeye kopyala", () => Islem(2, sec.Select(o => o.Yol), B(Diger).Yol)));
                m.Add(MenuOge("Diğer bölmeye taşı", () => Islem(1, sec.Select(o => o.Yol), B(Diger).Yol)));
            }
            m.Add(Cizgi());
            m.Add(MenuOge(sec.Count == 1 ? "Yeniden adlandır" : "Toplu yeniden adlandır\u2026", YenidenAdlandir, "F2"));
            if (ftp) m.Add(MenuOge("Sil", () => Sil(true), "Del"));
            else
            {
                m.Add(MenuOge("Sil (geri dönüşüm kutusu)", () => Sil(false), "Del"));
                m.Add(MenuOge("Kalıcı olarak sil", () => Sil(true), "Shift+Del"));
                m.Add(Cizgi());
                m.Add(MenuOge("Zip'e sıkıştır", () => Sikistir(sec)));
                if (sec.Count == 1 && Path.GetExtension(sec[0].Yol).Equals(".zip", StringComparison.OrdinalIgnoreCase)) m.Add(MenuOge("Klasöre çıkar", () => Cikar(sec[0])));
                if (sec.Any(o => o.Klasor)) m.Add(MenuOge("Klasör boyutunu hesapla", () => BoyutHesapla(sec.Where(o => o.Klasor).ToList())));
            }
            m.Add(Cizgi());
            m.Add(MenuOge("Yolu kopyala", () => Clipboard.SetText(string.Join("\r\n", sec.Select(o => o.Yol))), "Ctrl+Shift+C"));
            m.Add(MenuOge("Adı kopyala", () => Clipboard.SetText(string.Join("\r\n", sec.Select(o => AdAl(o.Yol))))));
            if (!ftp) m.Add(MenuOge("Windows Gezgini'nde göster", () => System.Diagnostics.Process.Start("explorer.exe", $"/select,\"{sec[0].Yol}\"")));
        }
        if (sec.Count == 1 && !Sanal(sec[0].Yol)) m.Add(MenuOge("Özellikler", () => Ozellikler(sec[0].Yol), "Alt+Enter"));
        if (sec.Count == 0)
        {
            if (yazilir)
            {
                m.Add(MenuOge("Yeni klasör", () => YeniKlasorTikla(null, null), "Ctrl+Shift+N"));
                if (!ftp)
                {
                    m.Add(MenuOge("Yeni metin belgesi", YeniDosya));
                    m.Add(Cizgi());
                    m.Add(MenuOge("Burada PowerShell aç", () => System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo("powershell.exe") { WorkingDirectory = yol, UseShellExecute = true })));
                }
                m.Add(MenuOge("Yolu kopyala", () => Clipboard.SetText(yol), "Ctrl+Shift+C"));
                if (!ftp) m.Add(MenuOge("Özellikler", () => Ozellikler(yol)));
            }
            if (liste)
            {
                m.Add(MenuOge("Sunucuya bağlan\u2026", SunucuyaBaglan));
                m.Add(MenuOge("Ağ sürücüsü bağla\u2026", SurucuBagla));
            }
            if (geriYigin.Count > 0) m.Add(MenuOge("Geri al: " + geriYigin.Peek().Ad, () => GeriAl(), "Ctrl+Z"));
            if (ileriYigin.Count > 0) m.Add(MenuOge("Yinele: " + ileriYigin.Peek().Ad, () => GeriAl(true), "Ctrl+Y"));
            var sira = new MenuItem { Header = "Sırala" };
            foreach (var (ad, anahtar) in new[] { ("Ad", "Ad"), ("Değiştirilme", "Tarih"), ("Tür", "Tur"), ("Boyut", "Boyut") })
                sira.Items.Add(MenuOge(ad + (b.Sira == anahtar ? b.Azalan ? "  \u2193" : "  \u2191" : ""), () => SiraDegis(l, anahtar)));
            m.Add(sira);
            m.Add(MenuOge("Tümünü seç", l.SelectAll, "Ctrl+A"));
        }
        else m.Add(MenuOge("Seçimi ters çevir", SecimiCevir, "Ctrl+I"));
        // Windows eklentilerinin komutları: gerçek dosya ve klasörler için (FTP ve "Ağ" listesinde yok).
        if (!ftp && yol != Ag && (sec.Count > 0 ? sec.All(o => !Ftp.Mi(o.Yol)) : yazilir))
        {
            m.Add(Cizgi());
            m.Add(KabukAltMenu(l.ContextMenu, sec.Select(o => o.Yol).ToList(), yol));
        }
        return m.Count > 0;
    }

    ListView Diger => aktif == L1 ? L2 : L1;

    void SecimiCevir()
    {
        var secili = aktif.SelectedItems.Cast<object>().ToHashSet();
        aktif.SelectedItems.Clear();
        foreach (var o in aktif.Items) if (!secili.Contains(o)) aktif.SelectedItems.Add(o);
    }

    // Pano Windows Gezgini ile ortak: dosya listesi + "kes mi kopyala mı" bilgisi.
    const string FtpBicim = "WinBarDesktop.Ftp"; // bölmeler arası sürüklenen FTP adresleri

    void Panoya(bool kes)
    {
        var sec = Secili;
        if (sec.Count == 0 || Kokte) return;
        if (Ftp.Mi(sec[0].Yol))
        {
            // Windows panosu FTP adresi taşıyamaz: kendi içimizde tutulur, panoya adresler yazı olarak konur.
            ftpPano = (sec.Select(o => o.Yol).ToList(), kes);
            Clipboard.SetText(string.Join("\r\n", sec.Select(o => o.Yol)));
        }
        else
        {
            ftpPano = null;
            var d = new DataObject();
            var l = new StringCollection();
            l.AddRange(sec.Select(o => o.Yol).ToArray());
            d.SetFileDropList(l);
            d.SetData("Preferred DropEffect", new MemoryStream(BitConverter.GetBytes(kes ? 2 : 5)));
            Clipboard.SetDataObject(d, true);
        }
        Bildir($"{sec.Count} öğe {(kes ? "kesildi" : "kopyalandı")}");
    }

    void Yapistir()
    {
        if (Kokte || B(aktif).Aranan != null) return;
        string hedef = B(aktif).Yol;
        if (Clipboard.ContainsFileDropList())
        {
            bool tasi = Clipboard.GetData("Preferred DropEffect") is MemoryStream m && m.Length >= 4 && (m.ToArray()[0] & 2) != 0;
            Islem(tasi ? 1 : 2, Clipboard.GetFileDropList().Cast<string>(), hedef);
        }
        else if (ftpPano is var (yollar, kes))
        {
            if (yollar.Any(y => Ftp.Ust(y).Equals(hedef, StringComparison.OrdinalIgnoreCase))) { Bildir("Öğeler zaten bu klasörde"); return; }
            if (kes) ftpPano = null;
            Islem(kes ? 1 : 2, yollar, hedef);
        }
    }

    void Sil(bool kalici) { var sec = Secili; if (sec.Count > 0 && !Kokte) Islem(3, sec.Select(o => o.Yol), null, kalici); }

    static (string, string) Tasi(Oge o, string yeniAd)
    {
        string yeni = Path.Combine(Path.GetDirectoryName(o.Yol)!, yeniAd);
        if (o.Klasor) Directory.Move(o.Yol, yeni); else File.Move(o.Yol, yeni);
        return (o.Yol, yeni);
    }

    /// Toplu ad: "#" sıra numarasıdır ("Tatil #" → Tatil 01, Tatil 02…); uzantılar korunur.
    public static List<string> TopluAd(string desen, IReadOnlyList<string> adlar, IReadOnlyList<bool> klasor)
    {
        if (!desen.Contains('#')) desen += " #";
        int hane = Math.Max(2, adlar.Count.ToString().Length);
        return adlar.Select((a, i) => desen.Replace("#", (i + 1).ToString("D" + hane)) + (klasor[i] ? "" : Path.GetExtension(a))).ToList();
    }

    void YenidenAdlandir()
    {
        var sec = Secili;
        if (sec.Count == 0 || Kokte) return;
        if (Ftp.Mi(sec[0].Yol)) { FtpAdlandir(sec); return; }
        var yapilan = new List<(string Kaynak, string Hedef)>(); // geri almak için
        try
        {
            if (sec.Count == 1)
            {
                string eski = Path.GetFileName(sec[0].Yol);
                if (Ayarlar.Sor("Yeni ad", eski) is { } ad && ad != eski) yapilan.Add(Tasi(sec[0], ad));
            }
            else if (Ayarlar.Sor($"{sec.Count} öğe için ad (# = sıra numarası)", Path.GetFileNameWithoutExtension(sec[0].Yol) + " #") is { } desen)
            {
                var yeni = TopluAd(desen, sec.Select(o => o.Yol).ToList(), sec.Select(o => o.Klasor).ToList());
                for (int i = 0; i < sec.Count; i++) yapilan.Add(Tasi(sec[i], yeni[i]));
            }
        }
        catch (Exception h) { MessageBox.Show(this, h.Message, "Yeniden adlandırılamadı"); }
        if (yapilan.Count > 0)
        {
            var ters = yapilan.Select(c => (c.Hedef, c.Kaynak)).Reverse().ToList();
            GeriEkle(yapilan.Count == 1 ? "yeniden adlandırma" : $"yeniden adlandırma ({yapilan.Count} öğe)", () => TasiHepsi(ters), () => TasiHepsi(yapilan));
        }
        if (B(aktif).Aranan != null) YenileTikla(null, null);
    }

    /// Yeni oluşturulan öğe: geri alınınca geri dönüşüm kutusuna gider, yinelenince oradan döner.
    void YeniyiKaydet(string ad, string yol) => GeriEkle(ad, () => Cop(new[] { yol }), () => CopGeri(new[] { yol }));

    async void YeniKlasorTikla(object? s, RoutedEventArgs? e)
    {
        if (Kokte || Ayarlar.Sor("Yeni klasör", "Yeni klasör") is not { } ad) return;
        string klasor = B(aktif).Yol;
        try
        {
            if (Ftp.Mi(klasor)) { await Task.Run(() => Ftp.KlasorYap(Ftp.Birlestir(klasor, ad))); YenileTikla(null, null); return; }
            string yol = Path.Combine(klasor, ad);
            if (Var(yol)) { MessageBox.Show(this, "Bu adda bir öğe zaten var.", "Klasör oluşturulamadı"); return; }
            Directory.CreateDirectory(yol);
            YeniyiKaydet("yeni klasör", yol);
        }
        catch (Exception h) { MessageBox.Show(this, h.Message, "Klasör oluşturulamadı"); }
    }

    void YeniDosya()
    {
        if (Kokte || Ftp.Mi(B(aktif).Yol) || Ayarlar.Sor("Yeni metin belgesi", "Yeni metin belgesi.txt") is not { } ad) return;
        string yol = Path.Combine(B(aktif).Yol, ad);
        try { using (new FileStream(yol, FileMode.CreateNew)) { } YeniyiKaydet("yeni dosya", yol); } // var olanın üstüne yazmaz
        catch (Exception h) { MessageBox.Show(this, h.Message, "Dosya oluşturulamadı"); }
    }

    static string Benzersiz(string yol)
    {
        if (!File.Exists(yol) && !Directory.Exists(yol)) return yol;
        string klasor = Path.GetDirectoryName(yol)!, ad = Path.GetFileNameWithoutExtension(yol), uz = Path.GetExtension(yol);
        for (int i = 2; ; i++)
        {
            string y = Path.Combine(klasor, $"{ad} ({i}){uz}");
            if (!File.Exists(y) && !Directory.Exists(y)) return y;
        }
    }

    async void Sikistir(List<Oge> sec)
    {
        string hedef = Benzersiz(Path.Combine(Path.GetDirectoryName(sec[0].Yol)!, Path.GetFileNameWithoutExtension(sec[0].Yol) + ".zip"));
        Durum.Text = "Sıkıştırılıyor\u2026";
        try
        {
            await Task.Run(() =>
            {
                using var z = ZipFile.Open(hedef, ZipArchiveMode.Create);
                foreach (var o in sec)
                    if (!o.Klasor) z.CreateEntryFromFile(o.Yol, Path.GetFileName(o.Yol));
                    else // shortcut: boş klasörler zip'e girmez; gerekirse klasör girdisi ekle
                        foreach (var f in Directory.EnumerateFiles(o.Yol, "*", SearchOption.AllDirectories))
                            z.CreateEntryFromFile(f, Path.GetRelativePath(Path.GetDirectoryName(o.Yol)!, f).Replace('\\', '/'));
            });
            YeniyiKaydet("zip", hedef);
            Bildir("Sıkıştırıldı: " + Path.GetFileName(hedef));
        }
        catch (Exception h) { try { File.Delete(hedef); } catch { } MessageBox.Show(this, h.Message, "Sıkıştırılamadı"); }
    }

    async void Cikar(Oge o)
    {
        string hedef = Benzersiz(Path.Combine(Path.GetDirectoryName(o.Yol)!, Path.GetFileNameWithoutExtension(o.Yol)));
        Durum.Text = "Çıkarılıyor\u2026";
        try { await Task.Run(() => ZipFile.ExtractToDirectory(o.Yol, hedef)); YeniyiKaydet("zip çıkarma", hedef); Bildir("Çıkarıldı: " + Path.GetFileName(hedef)); }
        catch (Exception h) { MessageBox.Show(this, h.Message, "Çıkarılamadı"); }
    }

    async void BoyutHesapla(List<Oge> klasorler)
    {
        Durum.Text = "Boyut hesaplanıyor\u2026";
        var secenek = new EnumerationOptions { RecurseSubdirectories = true, IgnoreInaccessible = true, AttributesToSkip = 0 };
        foreach (var o in klasorler)
        {
            o.Boyut = await Task.Run(() => { try { return new DirectoryInfo(o.Yol).EnumerateFiles("*", secenek).Sum(f => f.Length); } catch { return -1L; } });
            o.Bildir(nameof(Oge.BoyutYazi));
        }
        aktif.Items.Refresh(); // boyut sütunu metinle bağlı
        DurumYaz();
    }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct SHELLEXECUTEINFO
    {
        public int cbSize; public uint fMask; public IntPtr hwnd; public string lpVerb; public string lpFile; public string? lpParameters, lpDirectory;
        public int nShow; public IntPtr hInstApp, lpIDList; public string? lpClass; public IntPtr hkeyClass; public uint dwHotKey; public IntPtr hIcon, hProcess;
    }
    [DllImport("shell32", CharSet = CharSet.Unicode)] static extern bool ShellExecuteEx(ref SHELLEXECUTEINFO i);

    /// Windows'un kendi Özellikler penceresi.
    static void Ozellikler(string yol)
    {
        var i = new SHELLEXECUTEINFO { lpVerb = "properties", lpFile = yol, fMask = 0xC /* SEE_MASK_INVOKEIDLIST */, nShow = 5 };
        i.cbSize = Marshal.SizeOf(i);
        ShellExecuteEx(ref i);
    }

    // ---------- sürükle-bırak (bölmeler arası, Gezgin'den / Gezgin'e)
    Point surukBas;
    void SurukBas(object s, MouseButtonEventArgs e) => surukBas = e.GetPosition(this);

    void Suruk(object s, MouseEventArgs e)
    {
        var l = (ListView)s;
        if (e.LeftButton != MouseButtonState.Pressed || (e.GetPosition(this) - surukBas).Length < 12 || Islemsiz(B(l).Yol)) return;
        if (e.OriginalSource is not DependencyObject d || ItemsControl.ContainerFromElement(l, d) is not ListViewItem { IsSelected: true }) return; // kaydırma çubuğu, başlık, boş alan değil
        var yollar = l.SelectedItems.Cast<Oge>().Select(o => o.Yol).ToArray();
        // FTP öğeleri Windows'un dosya biçimiyle taşınamaz: yalnız gezginin kendi bölmeleri arasında sürüklenir.
        DragDrop.DoDragDrop(l, new DataObject(Ftp.Mi(yollar[0]) ? FtpBicim : DataFormats.FileDrop, yollar), DragDropEffects.Copy | DragDropEffects.Move);
    }

    void Birak(object s, DragEventArgs e)
    {
        var l = (ListView)s;
        string hedef = B(l).Yol;
        // Klasörün üstüne bırakılan onun içine gider.
        if (e.OriginalSource is DependencyObject d && ItemsControl.ContainerFromElement(l, d) is ListViewItem { DataContext: Oge { Klasor: true } k }) hedef = k.Yol;
        else if (B(l).Aranan != null) return;
        if (Islemsiz(hedef) || (e.Data.GetData(FtpBicim) ?? e.Data.GetData(DataFormats.FileDrop)) is not string[] yollar || yollar.Length == 0) return;
        if (yollar.Any(y => string.Equals(Ust(y).TrimEnd('\\'), hedef.TrimEnd('\\'), StringComparison.OrdinalIgnoreCase) || string.Equals(y, hedef, StringComparison.OrdinalIgnoreCase))) return; // aynı yere ya da kendi içine
        // Gezgin'deki kural: Ctrl kopyalar, Shift taşır; yoksa aynı sürücüde taşı, başka sürücüye (ve FTP'ye / FTP'den) kopyala.
        bool ftp = Ftp.Mi(hedef) || Ftp.Mi(yollar[0]);
        bool tasi = (e.KeyStates & DragDropKeyStates.ShiftKey) != 0 || (e.KeyStates & DragDropKeyStates.ControlKey) == 0 && !ftp && string.Equals(Path.GetPathRoot(yollar[0]), Path.GetPathRoot(hedef), StringComparison.OrdinalIgnoreCase);
        e.Effects = tasi ? DragDropEffects.Move : DragDropEffects.Copy;
        Dispatcher.BeginInvoke(() => Islem(tasi ? 1 : 2, yollar, hedef)); // bırakma bitsin, sonra işlem penceresi
    }

    // ---------- klavye ve fare
    void FareTus(object s, MouseButtonEventArgs e)
    {
        if (e.ChangedButton == MouseButton.XButton1) { GeriTikla(null, null); e.Handled = true; }
        else if (e.ChangedButton == MouseButton.XButton2) { IleriTikla(null, null); e.Handled = true; }
    }

    void Tus(object s, KeyEventArgs e)
    {
        bool ctrl = Keyboard.Modifiers.HasFlag(ModifierKeys.Control), alt = Keyboard.Modifiers.HasFlag(ModifierKeys.Alt), shift = Keyboard.Modifiers.HasFlag(ModifierKeys.Shift);
        bool yazi = Keyboard.FocusedElement is TextBox;
        Key k = e.Key == Key.System ? e.SystemKey : e.Key;
        bool islendi = true;
        if (ctrl && k == Key.L) AdresDuzenle(null, null);
        else if (ctrl && k == Key.F || k == Key.F3) { Suz.Focus(); Suz.SelectAll(); }
        else if (ctrl && k == Key.T) YeniSekmeTikla(null, null);
        else if (ctrl && k == Key.W) SekmeKapat(B(L1));
        else if (ctrl && k == Key.Tab) Sekmeler.SelectedIndex = (Sekmeler.SelectedIndex + (shift ? Sekmeler.Items.Count - 1 : 1)) % Sekmeler.Items.Count;
        else if (ctrl && shift && k == Key.N) YeniKlasorTikla(null, null);
        else if (ctrl && shift && k == Key.D2) { KaroDugme.IsChecked = KaroDugme.IsChecked != true; GorunumUygula(); }
        else if (ctrl && k == Key.H) { GizliDugme.IsChecked = GizliDugme.IsChecked != true; YenileTikla(null, null); }
        else if (alt && k == Key.P) { OnizDugme.IsChecked = OnizDugme.IsChecked != true; OnizDegis(null, null); }
        else if (alt && k == Key.Left) GeriTikla(null, null);
        else if (alt && k == Key.Right) IleriTikla(null, null);
        else if (alt && k == Key.Up) YukariTikla(null, null);
        else if (k == Key.F5) YenileTikla(null, null);
        else if (k == Key.F6) { CiftDugme.IsChecked = CiftDugme.IsChecked != true; CiftDegis(null, null); }
        else if (k == Key.Escape && ftpIptal != null) ftpIptal.Cancel();
        else if (k == Key.Escape && yazi) { if (Keyboard.FocusedElement == Suz) Suz.Text = ""; aktif.Focus(); }
        else if (yazi) islendi = false; // metin kutusundayken gerisi yazıya ait
        else if (k == Key.Escape && B(aktif).Aranan != null) Git(aktif, B(aktif).Yol, false);
        else if (ctrl && (k == Key.Y || shift && k == Key.Z)) GeriAl(true);
        else if (ctrl && k == Key.Z) GeriAl();
        else if (alt && k == Key.Enter) OzellikGoster();
        else if (k == Key.Enter) Secili.ForEach(Calistir);
        else if (k == Key.Back) YukariTikla(null, null);
        else if (k == Key.Delete) Sil(shift);
        else if (k == Key.F2) YenidenAdlandir();
        else if (ctrl && shift && k == Key.C) { if (Secili is { Count: > 0 } sec) Clipboard.SetText(string.Join("\r\n", sec.Select(o => o.Yol))); else if (B(aktif).Yol is not (Bilgisayar or Ag)) Clipboard.SetText(B(aktif).Yol); }
        else if (ctrl && k == Key.C) Panoya(false);
        else if (ctrl && k == Key.X) Panoya(true);
        else if (ctrl && k == Key.V) Yapistir();
        else if (ctrl && k == Key.I) SecimiCevir();
        else if (k == Key.Tab && CiftDugme.IsChecked == true) Odakla(Diger);
        else islendi = false;
        e.Handled = islendi;
    }
}
