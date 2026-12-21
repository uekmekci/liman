using System.Collections.Concurrent;
using System.Collections.Specialized;
using System.ComponentModel;
using System.IO;
using System.IO.Compression;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Imaging;

namespace WinBarDesktop;

/// Kendi dosya gezginimiz: sekmeler, çift bölme, önizleme, karo görünümü, yan panelde yerler / sürücüler / sık
/// kullanılanlar, anında süzme ve alt klasörlerde arama. Kopyalama, taşıma ve silmeyi Windows'un kendi işlemi yapar
/// (ilerleme penceresi, çakışma sorusu, geri dönüşüm kutusu).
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
        public ImageSource? Simge => SimgeAl(this); // satır göründüğünde istenir

        // Karo görünümünün küçük resmi: arka planda yüklenir, gelene kadar simge görünür.
        ImageSource? kucuk;
        bool istendi;
        public ImageSource? Kucuk
        {
            get
            {
                if (kucuk == null && !istendi) { istendi = true; KucukKuyruk.Add(this); }
                return kucuk ?? Simge;
            }
        }
        public void KucukYukle() { kucuk = Sistem.Simge(Yol, 192, true); Bildir(nameof(Kucuk)); }

        public event PropertyChangedEventHandler? PropertyChanged;
        public void Bildir(string ad) => PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(ad));
    }

    // Son istenen önce: yeni açılan klasörün resimleri, eskisinin kuyruğunu beklemez.
    static readonly BlockingCollection<Oge> KucukKuyruk = KuyrukBaslat();
    static BlockingCollection<Oge> KuyrukBaslat()
    {
        var k = new BlockingCollection<Oge>(new ConcurrentStack<Oge>());
        var t = new Thread(() => { foreach (var o in k.GetConsumingEnumerable()) try { o.KucukYukle(); } catch { } }) { IsBackground = true };
        t.SetApartmentState(ApartmentState.STA); // kabuğun küçük resim arayüzü
        t.Start();
        return k;
    }

    public record Yer(string Ad, string Yol, string Glif, string Alt = "", bool Sik = false) { public bool AltVar => Alt != ""; }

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
        public string Ad => KlasorAd(Yol);
    }

    static string KlasorAd(string yol) => yol == Bilgisayar ? "Bu bilgisayar" : Path.GetFileName(yol.TrimEnd('\\')) is { Length: > 0 } a ? a : yol;

    public static string BoyutYaz(long b) => b < 1024 ? b + " B" : b < 1048576 ? $"{b / 1024.0:0.#} KB" : b < 1073741824 ? $"{b / 1048576.0:0.#} MB" : $"{b / 1073741824.0:0.##} GB";

    // Simgeler: klasör ve uzantı başına bir kez; sürücü / exe / kısayol / simge dosyaları kendi simgesiyle.
    static readonly Dictionary<string, ImageSource?> simgeler = new(StringComparer.OrdinalIgnoreCase);
    static ImageSource? SimgeAl(Oge o)
    {
        string uz = Path.GetExtension(o.Yol);
        string anahtar = o.Surucu || !o.Klasor && uz is ".exe" or ".lnk" or ".ico" or ".url" ? o.Yol : o.Klasor ? "<klasor>" : uz;
        if (!simgeler.TryGetValue(anahtar, out var s)) simgeler[anahtar] = s = Sistem.Simge(o.Yol, 40);
        return s;
    }

    static readonly List<Dosya> aciklar = new();

    /// Klasörü açar: pencere yoksa yeni pencerede, varsa onda yeni sekmede. Yol verilmezse son oturumun sekmeleri gelir.
    public static void Ac(string? yol = null)
    {
        yol = yol != null && Directory.Exists(yol) ? Path.GetFullPath(yol) : null;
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

    public static async void TaniSec(bool menu)
    {
        await Task.Delay(1500);
        var l = aciklar[^1].L1;
        l.SelectedItem = l.Items.Cast<Oge>().FirstOrDefault(o => !o.Klasor);
        if (menu) { await Task.Delay(500); if (aciklar[^1].MenuKur(l)) { l.ContextMenu!.PlacementTarget = l; l.ContextMenu.IsOpen = true; await Task.Delay(700); ((MenuItem)l.ContextMenu.Items[^1]).IsSubmenuOpen = true; } } // tanı: menüyü ve eklenti alt menüsünü açar
    }

    readonly Bolme ikinci = new();
    readonly ItemsPanelTemplate listePaneli;
    readonly Style? satirStil;
    ListView aktif;
    static string SikDosya => Path.Combine(Sistem.Klasor, "sik.txt");
    static string DurumDosya => Path.Combine(Sistem.Klasor, "dosya.txt");

    Dosya(string? yol)
    {
#pragma warning disable WPF0001 // Fluent koyu tema: liste, kaydırma çubuğu, menüler hazır gelir
        ThemeMode = ThemeMode.Dark;
#pragma warning restore WPF0001
        InitializeComponent();
        aktif = L1;
        L2.Tag = ikinci;
        listePaneli = L1.ItemsPanel;
        // Sıkı satırlar: temanın satır stili üstüne (bulunamazsa temanınki kalır).
        if (TryFindResource(GridView.GridViewItemContainerStyleKey) is Style temel)
        {
            satirStil = new Style(typeof(ListViewItem), temel);
            satirStil.Setters.Add(new Setter(MinHeightProperty, 0.0));
            satirStil.Setters.Add(new Setter(PaddingProperty, new Thickness(4, 0, 4, 0)));
            satirStil.Setters.Add(new Setter(MarginProperty, new Thickness(0)));
        }
        aciklar.Add(this);
        Closed += (_, _) =>
        {
            aciklar.Remove(this);
            Medya.Close();
            DurumKaydet();
            foreach (var b in Sekmeler.Items.Cast<Bolme>().Append(ikinci)) { b.Izle?.Dispose(); b.Ara?.Cancel(); }
        };
        YerleriDoldur();
        var d = DurumOku();
        if (d.TryGetValue("en", out var en) && double.TryParse(en.LastOrDefault(), out double w) && double.TryParse(d.GetValueOrDefault("boy")?.LastOrDefault(), out double h) && w >= MinWidth && h >= MinHeight)
            (Width, Height) = (Math.Min(w, SystemParameters.WorkArea.Width), Math.Min(h, SystemParameters.WorkArea.Height));
        KaroDugme.IsChecked = d.ContainsKey("karo");
        OnizDugme.IsChecked = d.ContainsKey("oniz");
        GorunumUygula();
        OnizDegis(null, null);
        // Belirli bir klasör istendiyse yalnız o; yoksa son oturumun sekmeleri.
        var sekmeler = yol != null ? new List<string> { yol } : d.GetValueOrDefault("sekme")?.Where(Directory.Exists).ToList() ?? new();
        if (sekmeler.Count == 0) sekmeler.Add(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile));
        foreach (var s in sekmeler) SekmeAc(s);
        if (yol == null && d.GetValueOrDefault("cift")?.LastOrDefault() is { } iki && Directory.Exists(iki))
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
        if (OnizDugme.IsChecked == true) l.Add("oniz=1");
        if (CiftDugme.IsChecked == true && ikinci.Yol != Bilgisayar) l.Add("cift=" + ikinci.Yol);
        l.AddRange(Sekmeler.Items.Cast<Bolme>().Where(b => b.Yol != Bilgisayar).Select(b => "sekme=" + b.Yol));
        try { File.WriteAllLines(DurumDosya, l); } catch { }
    }

    // ---------- yan panel
    void YerleriDoldur()
    {
        var l = new List<Yer> { new("Bu bilgisayar", Bilgisayar, "\uE7F4") };
        void Ekle(string ad, string yol, string glif) { if (Directory.Exists(yol)) l.Add(new Yer(ad, yol, glif)); }
        Ekle("Masaüstü", Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory), "\uE8FC");
        Ekle("İndirilenler", Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile), "Downloads"), "\uE896");
        Ekle("Belgeler", Environment.GetFolderPath(Environment.SpecialFolder.MyDocuments), "\uE8A5");
        Ekle("Resimler", Environment.GetFolderPath(Environment.SpecialFolder.MyPictures), "\uE8B9");
        Ekle("Müzik", Environment.GetFolderPath(Environment.SpecialFolder.MyMusic), "\uE8D6");
        Ekle("Videolar", Environment.GetFolderPath(Environment.SpecialFolder.MyVideos), "\uE714");
        foreach (var d in DriveInfo.GetDrives().Where(d => d.IsReady))
            l.Add(new Yer(SurucuAd(d), d.Name, "\uEDA2", $"{BoyutYaz(d.AvailableFreeSpace)} boş / {BoyutYaz(d.TotalSize)}"));
        try { l.AddRange(File.ReadAllLines(SikDosya).Where(Directory.Exists).Select(y => new Yer(KlasorAd(y), y, "\uE734", Sik: true))); } catch { }
        Yerler.ItemsSource = l;
    }

    static string SurucuAd(DriveInfo d) => $"{(string.IsNullOrEmpty(d.VolumeLabel) ? "Yerel Disk" : d.VolumeLabel)} ({d.Name.TrimEnd('\\')})";

    void YerSecildi(object s, SelectionChangedEventArgs e)
    {
        if (Yerler.SelectedItem is not Yer y) return;
        Git(aktif, y.Yol);
        Yerler.SelectedItem = null;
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
        if (e.Data.GetData(DataFormats.FileDrop) is string[] yollar) foreach (var y in yollar.Where(Directory.Exists)) SikDegistir(y, true);
        e.Handled = true;
    }

    void YerMenu(object s, ContextMenuEventArgs e)
    {
        var p = (FrameworkElement)s;
        var y = (Yer)p.DataContext;
        p.ContextMenu!.Items.Clear();
        p.ContextMenu.Items.Add(MenuOge("Yeni sekmede aç", () => SekmeAc(y.Yol)));
        if (y.Yol != Bilgisayar) p.ContextMenu.Items.Add(MenuOge("Özellikler", () => Ozellikler(y.Yol)));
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
        if (cift && ikinci.Hepsi.Count == 0) Git(L2, B(L1).Yol, false);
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
            l.ItemContainerStyle = karo ? null : satirStil;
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
        string yol = B(l).Yol;
        var k = new List<Yer> { new("Bu bilgisayar", Bilgisayar, "") };
        if (yol != Bilgisayar)
        {
            string kok = Path.GetPathRoot(yol) ?? yol, birikim = kok;
            k.Add(new Yer(kok.TrimEnd('\\'), kok, ""));
            foreach (var p in yol[kok.Length..].Split('\\', StringSplitOptions.RemoveEmptyEntries)) k.Add(new Yer(p, birikim = Path.Combine(birikim, p), ""));
        }
        Kirintilar.ItemsSource = k;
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
        (KirintiKutu.Visibility, Adres.Visibility, Adres.Text) = (Visibility.Hidden, Visibility.Visible, B(aktif).Yol);
        Dispatcher.BeginInvoke(() => { Adres.Focus(); Adres.SelectAll(); });
    }

    void AdresBitti(object s, KeyboardFocusChangedEventArgs e) => (KirintiKutu.Visibility, Adres.Visibility) = (Visibility.Visible, Visibility.Collapsed);
    void AdresTus(object s, KeyEventArgs e) { if (e.Key == Key.Enter) { Git(aktif, Environment.ExpandEnvironmentVariables(Adres.Text.Trim().Trim('"'))); aktif.Focus(); } }

    // ---------- gezinme
    async void Git(ListView l, string yol, bool gecmis = true)
    {
        var b = B(l);
        if (yol != Bilgisayar && File.Exists(yol)) yol = Path.GetDirectoryName(yol)!; // dosya yolu yazıldıysa klasörüne
        if (yol != Bilgisayar && !Directory.Exists(yol)) { Durum.Text = "Klasör bulunamadı: " + yol; return; }
        if (gecmis && yol != b.Yol) { b.Geri.Push(b.Yol); b.Ileri.Clear(); }
        bool ayni = b.Yol == yol;
        b.Yol = yol;
        b.Ara?.Cancel();
        b.Aranan = null;
        if (!ayni && l == aktif) Suz.Text = "";
        bool gizli = GizliDugme.IsChecked == true;
        string? hata = null;
        var liste = await Task.Run(() => { try { return Oku(yol, gizli); } catch (Exception h) { hata = h.Message; return new List<Oge>(); } });
        if (b.Yol != yol || b.Aranan != null) return; // bu arada başka yere gidildi ya da arama başladı
        b.Hepsi = liste;
        if (!ayni || b.Izle == null) Izle(b);
        Sekmeler.Items.Refresh();
        if (B(l) == b) { Goster(l); if (l == aktif) Odakla(l, false); }
        if (hata != null) Durum.Text = hata;
    }

    static Oge OgeYap(FileSystemInfo f, string? ad = null, string? tur = null)
    {
        bool k = (f.Attributes & FileAttributes.Directory) != 0;
        string uz = k ? "" : f.Extension.TrimStart('.').ToUpperInvariant();
        return new Oge { Yol = f.FullName, Ad = ad ?? f.Name, Klasor = k, Tarih = f.LastWriteTime, Boyut = k ? -1 : ((FileInfo)f).Length, Tur = tur ?? (k ? "Klasör" : uz == "" ? "Dosya" : uz + " dosyası") };
    }

    static List<Oge> Oku(string yol, bool gizli)
    {
        if (yol == Bilgisayar)
            return DriveInfo.GetDrives().Where(d => d.IsReady).Select(d => new Oge
            {
                Yol = d.Name, Ad = SurucuAd(d), Klasor = true, Surucu = true, Boyut = d.TotalSize, Tur = BoyutYaz(d.AvailableFreeSpace) + " boş",
            }).ToList();
        return new DirectoryInfo(yol).EnumerateFileSystemInfos()
            .Where(f => gizli || (f.Attributes & (FileAttributes.Hidden | FileAttributes.System)) == 0).Select(f => OgeYap(f)).ToList();
    }

    // Klasör değişince (başka programdan da) liste yenilenir; art arda olaylar tek yenilemede toplanır.
    void Izle(Bolme b)
    {
        b.Izle?.Dispose();
        b.Izle = null;
        if (b.Yol == Bilgisayar) return;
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
        try { if (b.Yol != Bilgisayar && Path.GetPathRoot(b.Yol) is { Length: > 0 } kok && !kok.StartsWith(@"\\")) m += $"  ·  {kok.TrimEnd('\\')} {BoyutYaz(new DriveInfo(kok).AvailableFreeSpace)} boş"; } catch { }
        Durum.Text = m;
    }

    void SiraDegis(ListView l, string a)
    {
        var b = B(l);
        (b.Azalan, b.Sira) = (b.Sira == a && !b.Azalan, a);
        Goster(l);
    }

    void BaslikTikla(object s, RoutedEventArgs e) { if (e.OriginalSource is GridViewColumnHeader { Tag: string a }) SiraDegis((ListView)s, a); }

    void GeriTikla(object? s, RoutedEventArgs? e) { var b = B(aktif); if (b.Geri.Count > 0) { b.Ileri.Push(b.Yol); Git(aktif, b.Geri.Pop(), false); } }
    void IleriTikla(object? s, RoutedEventArgs? e) { var b = B(aktif); if (b.Ileri.Count > 0) { b.Geri.Push(b.Yol); Git(aktif, b.Ileri.Pop(), false); } }
    void YukariTikla(object? s, RoutedEventArgs? e) { var b = B(aktif); if (b.Aranan != null) Git(aktif, b.Yol, false); else if (b.Yol != Bilgisayar) Git(aktif, Path.GetDirectoryName(b.Yol.TrimEnd('\\')) ?? Bilgisayar); }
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
        if (b.Yol == Bilgisayar || terim == "") return;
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
        OnizSutun.Width = OnizDugme.IsChecked == true ? new GridLength(340) : new GridLength(0);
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
    async void Onizle()
    {
        int sira = ++onizSira;
        Medya.Close();
        (oynuyor, OynatDugme.Content, OnizResim.Source, OnizMetin.Text) = (false, "\uE768", null, "");
        (OnizResim.Visibility, OnizMetin.Visibility, OnizMedya.Visibility) = (Visibility.Visible, Visibility.Collapsed, Visibility.Collapsed);
        if (OnizDugme.IsChecked != true) return;
        if (aktif.SelectedItems.Count != 1) { OnizBilgi.Text = aktif.SelectedItems.Count > 1 ? $"{aktif.SelectedItems.Count} öğe seçili" : "Önizleme için bir öğe seç"; return; }
        var o = (Oge)aktif.SelectedItem;
        string uz = Path.GetExtension(o.Yol), bilgi = Path.GetFileName(o.Yol.TrimEnd('\\')) is { Length: > 0 } a ? a : o.Ad;
        bilgi += "\n" + o.Tur + (o.Boyut >= 0 && !o.Surucu ? "  ·  " + BoyutYaz(o.Boyut) : "") + (o.Tarih == default ? "" : "\n" + o.TarihYazi);
        OnizBilgi.Text = bilgi;
        try
        {
            if (o.Klasor)
            {
                var (resim, adet) = await Task.Run(() => (Sistem.Simge(o.Yol, 256), o.Surucu ? -1 : Directory.EnumerateFileSystemEntries(o.Yol).Take(100000).Count()));
                if (sira != onizSira) return;
                OnizResim.Source = resim;
                if (adet >= 0) OnizBilgi.Text = bilgi + $"\n{adet} öğe";
            }
            else if (ResimUz.Contains(uz))
            {
                var (resim, en, boy) = await Task.Run(() =>
                {
                    int w, h;
                    using (var akis = File.OpenRead(o.Yol)) { var kare = BitmapDecoder.Create(akis, BitmapCreateOptions.DelayCreation, BitmapCacheOption.None).Frames[0]; (w, h) = (kare.PixelWidth, kare.PixelHeight); }
                    var r = new BitmapImage();
                    r.BeginInit();
                    r.CacheOption = BitmapCacheOption.OnLoad; // dosya kilitli kalmasın
                    r.UriSource = new Uri(o.Yol);
                    if (w > 1400) r.DecodePixelWidth = 1400; // dev fotoğrafı küçülterek çöz
                    r.EndInit();
                    r.Freeze();
                    return ((ImageSource)r, w, h);
                });
                if (sira != onizSira) return;
                OnizResim.Source = resim;
                OnizBilgi.Text = bilgi + $"\n{en} × {boy} piksel";
            }
            else if (MetinUz.Contains(uz) || uz == "" && o.Boyut < 65536)
            {
                string metin = await Task.Run(() =>
                {
                    using var okur = new StreamReader(o.Yol, true);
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
                Medya.Source = new Uri(o.Yol);
                Medya.Play(); Medya.Pause(); // ilk kareyi göster, oynatmayı kullanıcı başlatsın
            }
            else
            {
                var resim = await Task.Run(() => Sistem.Simge(o.Yol, 512, true));
                if (sira != onizSira) return;
                OnizResim.Source = resim;
            }
        }
        catch { if (sira == onizSira) { OnizResim.Source = o.Simge; OnizResim.Visibility = Visibility.Visible; OnizMetin.Visibility = OnizMedya.Visibility = Visibility.Collapsed; OnizBilgi.Text = bilgi + "\nÖnizlenemedi"; } }
    }

    // ---------- işlemler
    List<Oge> Secili => aktif.SelectedItems.Cast<Oge>().ToList();
    bool Kokte => B(aktif).Yol == Bilgisayar;

    void CiftTik(object s, MouseButtonEventArgs e)
    {
        if (e.ChangedButton == MouseButton.Left && e.OriginalSource is DependencyObject d && ItemsControl.ContainerFromElement((ListView)s, d) is ListViewItem { DataContext: Oge o }) Calistir(o);
    }

    void Calistir(Oge o) { if (o.Klasor) Git(aktif, o.Yol); else Uygulamalar.Ac(o.Yol); }

    static readonly Dictionary<string, string> menuSimge = new()
    {
        ["Aç"] = "\uE8E5", ["Yeni sekmede aç"] = "\uE8A7", ["Kes"] = "\uE8C6", ["Kopyala"] = "\uE8C8", ["Yapıştır"] = "\uE77F",
        ["Yeniden adlandır"] = "\uE8AC", ["Toplu yeniden adlandır\u2026"] = "\uE8AC", ["Sil (geri dönüşüm kutusu)"] = "\uE74D",
        ["Zip'e sıkıştır"] = "\uF012", ["Klasöre çıkar"] = "\uF012", ["Özellikler"] = "\uE946", ["Yeni klasör"] = "\uE8F4", ["Yeni metin belgesi"] = "\uE7C3",
        ["Burada PowerShell aç"] = "\uE756", ["Yolu kopyala"] = "\uE71B", ["Tümünü seç"] = "\uE8B3", ["Sırala"] = "\uE8CB",
        ["Sık kullanılanlara ekle"] = "\uE734", ["Sık kullanılanlardan kaldır"] = "\uE8D9", ["Diğer seçenekler"] = "\uE712",
    };

    static MenuItem MenuOge(string baslik, Action is_, string kisayol = "")
    {
        var m = new MenuItem { Header = baslik, InputGestureText = kisayol };
        if (menuSimge.TryGetValue(baslik, out var g)) m.Icon = new TextBlock { Text = g, FontFamily = (FontFamily)Application.Current.FindResource("Simge"), FontSize = 14 };
        m.Click += (_, _) => is_();
        return m;
    }

    /// Windows kabuk eklentilerinin komutları (WinRAR, antivirüs, Gönder…) kendi menümüzün içinde: alt menü ilk açıldığında yüklenir,
    /// böylece sağ tık anında açılır. Shift+sağ tık kabuğun ek komutlarını da getirir.
    MenuItem KabukAltMenu(ContextMenu menu, List<string> yollar, string klasor)
    {
        var ust = MenuOge("Diğer seçenekler", () => { });
        ust.Items.Add(new MenuItem { Header = "Yükleniyor\u2026", IsEnabled = false });
        KabukMenu.Oturum? oturum = null;
        bool genis = Keyboard.Modifiers.HasFlag(ModifierKeys.Shift);
        ust.SubmenuOpened += (_, e) =>
        {
            if (e.OriginalSource != ust || oturum != null) return;
            oturum = KabukMenu.Ac(this, yollar, klasor, genis);
            ust.Items.Clear();
            if (oturum == null || oturum.Kalemler.Count == 0) ust.Items.Add(new MenuItem { Header = "Başka komut yok", IsEnabled = false });
            else KabukDoldur(ust.Items, oturum.Kalemler, oturum);
        };
        RoutedEventHandler? kapandi = null;
        // Tıklama, menü kapandıktan sonra (Render önceliğinde) çalışır: kabuk nesnesini ondan sonra bırak.
        kapandi = (_, _) => { menu.Closed -= kapandi; var o = oturum; Dispatcher.BeginInvoke(() => o?.Dispose(), System.Windows.Threading.DispatcherPriority.ApplicationIdle); };
        menu.Closed += kapandi;
        return ust;
    }

    static void KabukDoldur(ItemCollection hedef, List<KabukMenu.Kalem> kalemler, KabukMenu.Oturum oturum)
    {
        foreach (var k in kalemler)
        {
            if (k.Ayrac) { hedef.Add(new Separator()); continue; }
            var m = new MenuItem { Header = k.Ad, IsEnabled = k.Etkin, IsChecked = k.Isaretli };
            if (k.Simge != null) m.Icon = new Image { Source = k.Simge, Width = 16, Height = 16 };
            if (k.Alt != null) KabukDoldur(m.Items, k.Alt, oturum); else m.Click += (_, _) => oturum.Calistir(k.Komut);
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
        bool kok = yol == Bilgisayar;
        if (sec.Count > 0)
        {
            m.Add(MenuOge("Aç", () => sec.ForEach(Calistir), "Enter"));
            if (sec.Count == 1 && !sec[0].Klasor) m.Add(MenuOge("Birlikte aç\u2026", () => System.Diagnostics.Process.Start("rundll32.exe", $"shell32.dll,OpenAs_RunDLL {sec[0].Yol}")));
            if (sec.Count == 1 && sec[0].Klasor)
            {
                m.Add(MenuOge("Yeni sekmede aç", () => SekmeAc(sec[0].Yol)));
                if (CiftDugme.IsChecked == true) m.Add(MenuOge("Diğer bölmede aç", () => Git(Diger, sec[0].Yol)));
                m.Add(MenuOge(SikOku().Contains(sec[0].Yol) ? "Sık kullanılanlardan kaldır" : "Sık kullanılanlara ekle", () => SikDegistir(sec[0].Yol)));
            }
            if (b.Aranan != null && sec.Count == 1) m.Add(MenuOge("Bulunduğu klasöre git", () => Git(aktif, Path.GetDirectoryName(sec[0].Yol)!)));
            if (!kok)
            {
                m.Add(new Separator());
                m.Add(MenuOge("Kes", () => Panoya(true), "Ctrl+X"));
                m.Add(MenuOge("Kopyala", () => Panoya(false), "Ctrl+C"));
            }
        }
        if (!kok && b.Aranan == null && Clipboard.ContainsFileDropList()) m.Add(MenuOge("Yapıştır", Yapistir, "Ctrl+V"));
        if (sec.Count > 0 && !kok)
        {
            if (CiftDugme.IsChecked == true && B(Diger).Yol != Bilgisayar)
            {
                m.Add(MenuOge("Diğer bölmeye kopyala", () => Islem(2, sec.Select(o => o.Yol), B(Diger).Yol)));
                m.Add(MenuOge("Diğer bölmeye taşı", () => Islem(1, sec.Select(o => o.Yol), B(Diger).Yol)));
            }
            m.Add(new Separator());
            m.Add(MenuOge(sec.Count == 1 ? "Yeniden adlandır" : "Toplu yeniden adlandır\u2026", YenidenAdlandir, "F2"));
            m.Add(MenuOge("Sil (geri dönüşüm kutusu)", () => Sil(false), "Del"));
            m.Add(MenuOge("Kalıcı olarak sil", () => Sil(true), "Shift+Del"));
            m.Add(new Separator());
            m.Add(MenuOge("Zip'e sıkıştır", () => Sikistir(sec)));
            if (sec.Count == 1 && Path.GetExtension(sec[0].Yol).Equals(".zip", StringComparison.OrdinalIgnoreCase)) m.Add(MenuOge("Klasöre çıkar", () => Cikar(sec[0])));
            if (sec.Any(o => o.Klasor)) m.Add(MenuOge("Klasör boyutunu hesapla", () => BoyutHesapla(sec.Where(o => o.Klasor).ToList())));
            m.Add(new Separator());
            m.Add(MenuOge("Yolu kopyala", () => Clipboard.SetText(string.Join("\r\n", sec.Select(o => o.Yol))), "Ctrl+Shift+C"));
            m.Add(MenuOge("Adı kopyala", () => Clipboard.SetText(string.Join("\r\n", sec.Select(o => Path.GetFileName(o.Yol))))));
            m.Add(MenuOge("Windows Gezgini'nde göster", () => System.Diagnostics.Process.Start("explorer.exe", $"/select,\"{sec[0].Yol}\"")));
        }
        if (sec.Count == 1) m.Add(MenuOge("Özellikler", () => Ozellikler(sec[0].Yol), "Alt+Enter"));
        if (sec.Count == 0)
        {
            if (!kok && b.Aranan == null)
            {
                m.Add(MenuOge("Yeni klasör", () => YeniKlasorTikla(null, null), "Ctrl+Shift+N"));
                m.Add(MenuOge("Yeni metin belgesi", YeniDosya));
                m.Add(new Separator());
                m.Add(MenuOge("Burada PowerShell aç", () => System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo("powershell.exe") { WorkingDirectory = yol, UseShellExecute = true })));
                m.Add(MenuOge("Yolu kopyala", () => Clipboard.SetText(yol), "Ctrl+Shift+C"));
                m.Add(MenuOge("Özellikler", () => Ozellikler(yol)));
            }
            var sira = new MenuItem { Header = "Sırala" };
            foreach (var (ad, anahtar) in new[] { ("Ad", "Ad"), ("Değiştirilme", "Tarih"), ("Tür", "Tur"), ("Boyut", "Boyut") })
            {
                var oge = MenuOge(ad + (b.Sira == anahtar ? b.Azalan ? "  \u2193" : "  \u2191" : ""), () => SiraDegis(l, anahtar));
                sira.Items.Add(oge);
            }
            m.Add(sira);
            m.Add(MenuOge("Tümünü seç", l.SelectAll, "Ctrl+A"));
        }
        else m.Add(MenuOge("Seçimi ters çevir", SecimiCevir, "Ctrl+I"));
        if (sec.Count > 0 || !kok && b.Aranan == null)
        {
            m.Add(new Separator());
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
    void Panoya(bool kes)
    {
        var sec = Secili;
        if (sec.Count == 0 || Kokte) return;
        var d = new DataObject();
        var l = new StringCollection();
        l.AddRange(sec.Select(o => o.Yol).ToArray());
        d.SetFileDropList(l);
        d.SetData("Preferred DropEffect", new MemoryStream(BitConverter.GetBytes(kes ? 2 : 5)));
        Clipboard.SetDataObject(d, true);
        Durum.Text = $"{sec.Count} öğe {(kes ? "kesildi" : "kopyalandı")}";
    }

    void Yapistir()
    {
        if (Kokte || B(aktif).Aranan != null || !Clipboard.ContainsFileDropList()) return;
        bool tasi = Clipboard.GetData("Preferred DropEffect") is MemoryStream m && m.Length >= 4 && (m.ToArray()[0] & 2) != 0;
        Islem(tasi ? 1 : 2, Clipboard.GetFileDropList().Cast<string>(), B(aktif).Yol);
    }

    void Sil(bool kalici) { var sec = Secili; if (sec.Count > 0 && !Kokte) Islem(3, sec.Select(o => o.Yol), null, kalici); }

    static void Tasi(Oge o, string yeniAd)
    {
        string yeni = Path.Combine(Path.GetDirectoryName(o.Yol)!, yeniAd);
        if (o.Klasor) Directory.Move(o.Yol, yeni); else File.Move(o.Yol, yeni);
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
        try
        {
            if (sec.Count == 1)
            {
                string eski = Path.GetFileName(sec[0].Yol);
                if (Ayarlar.Sor("Yeni ad", eski) is { } ad && ad != eski) Tasi(sec[0], ad);
            }
            else if (Ayarlar.Sor($"{sec.Count} öğe için ad (# = sıra numarası)", Path.GetFileNameWithoutExtension(sec[0].Yol) + " #") is { } desen)
            {
                var yeni = TopluAd(desen, sec.Select(o => o.Yol).ToList(), sec.Select(o => o.Klasor).ToList());
                for (int i = 0; i < sec.Count; i++) Tasi(sec[i], yeni[i]);
            }
        }
        catch (Exception h) { MessageBox.Show(this, h.Message, "Yeniden adlandırılamadı"); }
        if (B(aktif).Aranan != null) YenileTikla(null, null);
    }

    void YeniKlasorTikla(object? s, RoutedEventArgs? e)
    {
        if (Kokte || Ayarlar.Sor("Yeni klasör", "Yeni klasör") is not { } ad) return;
        try { Directory.CreateDirectory(Path.Combine(B(aktif).Yol, ad)); }
        catch (Exception h) { MessageBox.Show(this, h.Message, "Klasör oluşturulamadı"); }
    }

    void YeniDosya()
    {
        if (Kokte || Ayarlar.Sor("Yeni metin belgesi", "Yeni metin belgesi.txt") is not { } ad) return;
        try { using var _ = new FileStream(Path.Combine(B(aktif).Yol, ad), FileMode.CreateNew); } // var olanın üstüne yazmaz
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
            Durum.Text = "Sıkıştırıldı: " + Path.GetFileName(hedef);
        }
        catch (Exception h) { try { File.Delete(hedef); } catch { } MessageBox.Show(this, h.Message, "Sıkıştırılamadı"); }
    }

    async void Cikar(Oge o)
    {
        string hedef = Benzersiz(Path.Combine(Path.GetDirectoryName(o.Yol)!, Path.GetFileNameWithoutExtension(o.Yol)));
        Durum.Text = "Çıkarılıyor\u2026";
        try { await Task.Run(() => ZipFile.ExtractToDirectory(o.Yol, hedef)); Durum.Text = "Çıkarıldı: " + Path.GetFileName(hedef); }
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
        if (e.LeftButton != MouseButtonState.Pressed || (e.GetPosition(this) - surukBas).Length < 12 || B(l).Yol == Bilgisayar) return;
        if (e.OriginalSource is not DependencyObject d || ItemsControl.ContainerFromElement(l, d) is not ListViewItem { IsSelected: true }) return; // kaydırma çubuğu, başlık, boş alan değil
        var yollar = l.SelectedItems.Cast<Oge>().Select(o => o.Yol).ToArray();
        DragDrop.DoDragDrop(l, new DataObject(DataFormats.FileDrop, yollar), DragDropEffects.Copy | DragDropEffects.Move);
    }

    void Birak(object s, DragEventArgs e)
    {
        var l = (ListView)s;
        string hedef = B(l).Yol;
        // Klasörün üstüne bırakılan onun içine gider.
        if (e.OriginalSource is DependencyObject d && ItemsControl.ContainerFromElement(l, d) is ListViewItem { DataContext: Oge { Klasor: true } k }) hedef = k.Yol;
        else if (B(l).Aranan != null) return;
        if (hedef == Bilgisayar || e.Data.GetData(DataFormats.FileDrop) is not string[] yollar || yollar.Length == 0) return;
        if (yollar.Any(y => string.Equals(Path.GetDirectoryName(y), hedef.TrimEnd('\\'), StringComparison.OrdinalIgnoreCase) || string.Equals(y, hedef, StringComparison.OrdinalIgnoreCase))) return; // aynı yere ya da kendi içine
        // Gezgin'deki kural: Ctrl kopyalar, Shift taşır; yoksa aynı sürücüde taşı, başka sürücüye kopyala.
        bool tasi = (e.KeyStates & DragDropKeyStates.ShiftKey) != 0 || (e.KeyStates & DragDropKeyStates.ControlKey) == 0 && string.Equals(Path.GetPathRoot(yollar[0]), Path.GetPathRoot(hedef), StringComparison.OrdinalIgnoreCase);
        e.Effects = tasi ? DragDropEffects.Move : DragDropEffects.Copy;
        Dispatcher.BeginInvoke(() => Islem(tasi ? 1 : 2, yollar, hedef)); // bırakma bitsin, sonra işlem penceresi
    }

    // ---------- Windows'un dosya işlemi: 1 taşı, 2 kopyala, 3 sil
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct SHFILEOPSTRUCT
    {
        public IntPtr hwnd; public uint wFunc; public string pFrom; public string? pTo; public ushort fFlags;
        public int fAnyOperationsAborted; public IntPtr hNameMappings; public string? lpszProgressTitle;
    }
    [DllImport("shell32", CharSet = CharSet.Unicode)] static extern int SHFileOperation(ref SHFILEOPSTRUCT op);

    void Islem(int tur, IEnumerable<string> yollar, string? hedef, bool kalici = false)
    {
        var op = new SHFILEOPSTRUCT
        {
            hwnd = new System.Windows.Interop.WindowInteropHelper(this).Handle, wFunc = (uint)tur,
            pFrom = string.Join("\0", yollar) + "\0\0", pTo = hedef == null ? null : hedef + "\0\0",
            fFlags = (ushort)(kalici ? 0 : 0x40), // FOF_ALLOWUNDO: silinen geri dönüşüm kutusuna. Onay ve çakışma sorularını Windows sorar.
        };
        SHFileOperation(ref op);
        YenileTikla(null, null);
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
        else if (k == Key.Escape && yazi) { if (Keyboard.FocusedElement == Suz) Suz.Text = ""; aktif.Focus(); }
        else if (yazi) islendi = false; // metin kutusundayken gerisi yazıya ait
        else if (k == Key.Escape && B(aktif).Aranan != null) Git(aktif, B(aktif).Yol, false);
        else if (alt && k == Key.Enter) { if (Secili is [var o]) Ozellikler(o.Yol); else if (!Kokte) Ozellikler(B(aktif).Yol); }
        else if (k == Key.Enter) Secili.ForEach(Calistir);
        else if (k == Key.Back) YukariTikla(null, null);
        else if (k == Key.Delete) Sil(shift);
        else if (k == Key.F2) YenidenAdlandir();
        else if (ctrl && shift && k == Key.C) { if (Secili is { Count: > 0 } sec) Clipboard.SetText(string.Join("\r\n", sec.Select(o => o.Yol))); else if (!Kokte) Clipboard.SetText(B(aktif).Yol); }
        else if (ctrl && k == Key.C) Panoya(false);
        else if (ctrl && k == Key.X) Panoya(true);
        else if (ctrl && k == Key.V) Yapistir();
        else if (ctrl && k == Key.I) SecimiCevir();
        else if (k == Key.Tab && CiftDugme.IsChecked == true) Odakla(Diger);
        else islendi = false;
        e.Handled = islendi;
    }
}
