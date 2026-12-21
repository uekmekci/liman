using System.Collections.Specialized;
using System.IO;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;

namespace WinBarDesktop;

/// Kendi dosya gezginimiz: sekmeler, çift bölme, yan panelde yerler / sürücüler / sık kullanılanlar, anında süzme.
/// Kopyalama, taşıma ve silmeyi Windows'un kendi işlemi yapar (ilerleme penceresi, çakışma sorusu, geri dönüşüm kutusu).
public partial class Dosya : Window
{
    public const string Yol = Kisayol.On + "dosya";
    const string Bilgisayar = ""; // kök: sürücü listesi

    public class Oge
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
    }

    public record Yer(string Ad, string Yol, string Glif, string Alt = "", bool Sik = false) { public bool AltVar => Alt != ""; }

    /// Bir bölmenin durumu (sekme): yol, geçmiş, sıralama.
    public class Bolme
    {
        public string Yol = Bilgisayar, Sira = "Ad";
        public bool Azalan;
        public readonly Stack<string> Geri = new(), Ileri = new();
        public List<Oge> Hepsi = new();
        public FileSystemWatcher? Izle;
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

    /// Klasörü açar: pencere yoksa yeni pencerede, varsa onda yeni sekmede.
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
        new Dosya(yol ?? Environment.GetFolderPath(Environment.SpecialFolder.UserProfile)).Show();
    }

    readonly Bolme ikinci = new();
    ListView aktif;
    static string SikDosya => Path.Combine(Sistem.Klasor, "sik.txt");

    Dosya(string yol)
    {
#pragma warning disable WPF0001 // Fluent koyu tema: liste, kaydırma çubuğu, menüler hazır gelir
        ThemeMode = ThemeMode.Dark;
#pragma warning restore WPF0001
        InitializeComponent();
        aktif = L1;
        L2.Tag = ikinci;
        aciklar.Add(this);
        Closed += (_, _) => { aciklar.Remove(this); foreach (var b in Sekmeler.Items.Cast<Bolme>().Append(ikinci)) b.Izle?.Dispose(); };
        YerleriDoldur();
        SekmeAc(yol);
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

    void SikDegistir(string yol)
    {
        var l = File.Exists(SikDosya) ? File.ReadAllLines(SikDosya).ToList() : new List<string>();
        if (!l.Remove(yol)) l.Add(yol);
        try { File.WriteAllLines(SikDosya, l); } catch { }
        YerleriDoldur();
    }

    void YerMenu(object s, ContextMenuEventArgs e)
    {
        var p = (FrameworkElement)s;
        var y = (Yer)p.DataContext;
        p.ContextMenu!.Items.Clear();
        p.ContextMenu.Items.Add(MenuOge("Yeni sekmede aç", () => SekmeAc(y.Yol)));
        if (y.Sik) p.ContextMenu.Items.Add(MenuOge("Sık kullanılanlardan kaldır", () => SikDegistir(y.Yol)));
    }

    // ---------- sekmeler ve bölmeler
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

    void BolmeOdak(object s, KeyboardFocusChangedEventArgs e) => Odakla((ListView)s, false);
    void SecimDegisti(object s, SelectionChangedEventArgs e) { if (s == aktif) DurumYaz(); }

    void Odakla(ListView l, bool klavye = true)
    {
        aktif = l;
        (L1.Opacity, L2.Opacity) = (l == L1 ? 1 : .72, l == L2 ? 1 : .72); // etkin bölme belli olsun
        Adres.Text = B(l).Yol == Bilgisayar ? "Bu bilgisayar" : B(l).Yol;
        Title = B(l).Ad + " \u2013 Dosyalar";
        DurumYaz();
        if (klavye && !l.IsKeyboardFocusWithin) l.Focus();
    }

    // ---------- gezinme
    async void Git(ListView l, string yol, bool gecmis = true)
    {
        var b = B(l);
        if (yol == "Bu bilgisayar") yol = Bilgisayar;
        if (yol != Bilgisayar && !Directory.Exists(yol)) { Durum.Text = "Klasör bulunamadı: " + yol; return; }
        if (gecmis && yol != b.Yol) { b.Geri.Push(b.Yol); b.Ileri.Clear(); }
        bool ayni = b.Yol == yol;
        b.Yol = yol;
        if (!ayni && l == aktif) Suz.Text = "";
        bool gizli = GizliDugme.IsChecked == true;
        string? hata = null;
        var liste = await Task.Run(() => { try { return Oku(yol, gizli); } catch (Exception h) { hata = h.Message; return new List<Oge>(); } });
        if (b.Yol != yol) return; // bu arada başka yere gidildi
        b.Hepsi = liste;
        if (!ayni || b.Izle == null) Izle(b);
        Sekmeler.Items.Refresh();
        if (B(l) == b) { Goster(l); if (l == aktif) Odakla(l, false); }
        if (hata != null) Durum.Text = hata;
    }

    static List<Oge> Oku(string yol, bool gizli)
    {
        if (yol == Bilgisayar)
            return DriveInfo.GetDrives().Where(d => d.IsReady).Select(d => new Oge
            {
                Yol = d.Name, Ad = SurucuAd(d), Klasor = true, Surucu = true, Boyut = d.TotalSize, Tur = BoyutYaz(d.AvailableFreeSpace) + " boş",
            }).ToList();
        var l = new List<Oge>();
        foreach (var f in new DirectoryInfo(yol).EnumerateFileSystemInfos())
        {
            if (!gizli && (f.Attributes & (FileAttributes.Hidden | FileAttributes.System)) != 0) continue;
            bool k = (f.Attributes & FileAttributes.Directory) != 0;
            string uz = k ? "" : f.Extension.TrimStart('.').ToUpperInvariant();
            l.Add(new Oge { Yol = f.FullName, Ad = f.Name, Klasor = k, Tarih = f.LastWriteTime, Boyut = k ? -1 : ((FileInfo)f).Length, Tur = k ? "Klasör" : uz == "" ? "Dosya" : uz + " dosyası" });
        }
        return l;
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
                    if (b.Izle == w && (B(L1) == b || ikinci == b)) Git(ikinci == b ? L2 : L1, b.Yol, false);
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
        if (l == aktif && Suz.Text.Trim() is { Length: > 0 } s) q = q.Where(o => o.Ad.Contains(s, StringComparison.CurrentCultureIgnoreCase));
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
        foreach (Oge o in l.Items) if (secili.Contains(o.Yol)) l.SelectedItems.Add(o); // yenilemede seçim kalsın
        if (l == aktif) DurumYaz();
    }

    void DurumYaz()
    {
        var b = B(aktif);
        int n = aktif.Items.Count, sec = aktif.SelectedItems.Count;
        long boyut = aktif.SelectedItems.Cast<Oge>().Where(o => !o.Klasor).Sum(o => o.Boyut);
        Durum.Text = $"{n} öğe" + (n != b.Hepsi.Count ? $" (toplam {b.Hepsi.Count})" : "") + (sec > 0 ? $"  ·  {sec} seçili" + (boyut > 0 ? ", " + BoyutYaz(boyut) : "") : "");
    }

    void BaslikTikla(object s, RoutedEventArgs e)
    {
        if (e.OriginalSource is not GridViewColumnHeader { Tag: string a }) return;
        var b = B((ListView)s);
        (b.Azalan, b.Sira) = (b.Sira == a && !b.Azalan, a);
        Goster((ListView)s);
    }

    void SuzDegis(object s, TextChangedEventArgs e) { if (IsLoaded) Goster(aktif); }
    void GeriTikla(object? s, RoutedEventArgs? e) { var b = B(aktif); if (b.Geri.Count > 0) { b.Ileri.Push(b.Yol); Git(aktif, b.Geri.Pop(), false); } }
    void IleriTikla(object? s, RoutedEventArgs? e) { var b = B(aktif); if (b.Ileri.Count > 0) { b.Geri.Push(b.Yol); Git(aktif, b.Ileri.Pop(), false); } }
    void YukariTikla(object? s, RoutedEventArgs? e) { var b = B(aktif); if (b.Yol != Bilgisayar) Git(aktif, Path.GetDirectoryName(b.Yol.TrimEnd('\\')) ?? Bilgisayar); }
    void YenileTikla(object? s, RoutedEventArgs? e) { Git(L1, B(L1).Yol, false); if (CiftDugme.IsChecked == true) Git(L2, ikinci.Yol, false); }
    void AdresTus(object s, KeyEventArgs e) { if (e.Key == Key.Enter) { Git(aktif, Environment.ExpandEnvironmentVariables(Adres.Text.Trim().Trim('"'))); aktif.Focus(); } }

    // ---------- işlemler
    List<Oge> Secili => aktif.SelectedItems.Cast<Oge>().ToList();

    void CiftTik(object s, MouseButtonEventArgs e)
    {
        if (e.OriginalSource is DependencyObject d && ItemsControl.ContainerFromElement((ListView)s, d) is ListViewItem { DataContext: Oge o }) Calistir(o);
    }

    void Calistir(Oge o) { if (o.Klasor) Git(aktif, o.Yol); else Uygulamalar.Ac(o.Yol); }

    static MenuItem MenuOge(string baslik, Action is_, string kisayol = "")
    {
        var m = new MenuItem { Header = baslik, InputGestureText = kisayol };
        m.Click += (_, _) => is_();
        return m;
    }

    void ListeMenu(object s, ContextMenuEventArgs e)
    {
        var l = (ListView)s;
        Odakla(l, false);
        var m = l.ContextMenu!.Items;
        m.Clear();
        var sec = Secili;
        string yol = B(l).Yol;
        bool kok = yol == Bilgisayar;
        if (sec.Count > 0)
        {
            m.Add(MenuOge("Aç", () => sec.ForEach(Calistir), "Enter"));
            if (sec.Count == 1 && sec[0].Klasor)
            {
                m.Add(MenuOge("Yeni sekmede aç", () => SekmeAc(sec[0].Yol)));
                m.Add(MenuOge("Sık kullanılanlara ekle / kaldır", () => SikDegistir(sec[0].Yol)));
            }
            if (!kok)
            {
                m.Add(new Separator());
                m.Add(MenuOge("Kes", () => Panoya(true), "Ctrl+X"));
                m.Add(MenuOge("Kopyala", () => Panoya(false), "Ctrl+C"));
            }
        }
        if (!kok && Clipboard.ContainsFileDropList()) m.Add(MenuOge("Yapıştır", Yapistir, "Ctrl+V"));
        if (sec.Count > 0 && !kok)
        {
            if (CiftDugme.IsChecked == true && B(Diger).Yol != Bilgisayar)
            {
                m.Add(MenuOge("Diğer bölmeye kopyala", () => Islem(2, sec.Select(o => o.Yol), B(Diger).Yol)));
                m.Add(MenuOge("Diğer bölmeye taşı", () => Islem(1, sec.Select(o => o.Yol), B(Diger).Yol)));
            }
            m.Add(new Separator());
            if (sec.Count == 1) m.Add(MenuOge("Yeniden adlandır", YenidenAdlandir, "F2"));
            m.Add(MenuOge("Sil (geri dönüşüm kutusu)", Sil, "Del"));
            m.Add(new Separator());
            m.Add(MenuOge("Yolu kopyala", () => Clipboard.SetText(string.Join("\r\n", sec.Select(o => o.Yol)))));
            m.Add(MenuOge("Windows Gezgini'nde göster", () => System.Diagnostics.Process.Start("explorer.exe", $"/select,\"{sec[0].Yol}\"")));
        }
        if (!kok)
        {
            if (sec.Count == 0) m.Add(MenuOge("Yolu kopyala", () => Clipboard.SetText(yol)));
            m.Add(MenuOge("Yeni klasör", () => YeniKlasorTikla(null, null), "Ctrl+Shift+N"));
        }
        if (m.Count == 0) e.Handled = true;
    }

    ListView Diger => aktif == L1 ? L2 : L1;

    // Pano Windows Gezgini ile ortak: dosya listesi + "kes mi kopyala mı" bilgisi.
    void Panoya(bool kes)
    {
        var sec = Secili;
        if (sec.Count == 0 || B(aktif).Yol == Bilgisayar) return;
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
        string hedef = B(aktif).Yol;
        if (hedef == Bilgisayar || !Clipboard.ContainsFileDropList()) return;
        bool tasi = Clipboard.GetData("Preferred DropEffect") is MemoryStream m && m.Length >= 4 && (m.ToArray()[0] & 2) != 0;
        Islem(tasi ? 1 : 2, Clipboard.GetFileDropList().Cast<string>(), hedef);
    }

    void Sil() { var sec = Secili; if (sec.Count > 0 && B(aktif).Yol != Bilgisayar) Islem(3, sec.Select(o => o.Yol), null); }

    void YenidenAdlandir()
    {
        if (Secili is not [var o] || B(aktif).Yol == Bilgisayar || Ayarlar.Sor("Yeni ad", o.Ad) is not { } ad || ad == o.Ad) return;
        try
        {
            string yeni = Path.Combine(Path.GetDirectoryName(o.Yol)!, ad);
            if (o.Klasor) Directory.Move(o.Yol, yeni); else File.Move(o.Yol, yeni);
        }
        catch (Exception h) { MessageBox.Show(this, h.Message, "Yeniden adlandırılamadı"); }
    }

    void YeniKlasorTikla(object? s, RoutedEventArgs? e)
    {
        string yol = B(aktif).Yol;
        if (yol == Bilgisayar || Ayarlar.Sor("Yeni klasör", "Yeni klasör") is not { } ad) return;
        try { Directory.CreateDirectory(Path.Combine(yol, ad)); }
        catch (Exception h) { MessageBox.Show(this, h.Message, "Klasör oluşturulamadı"); }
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
        string hedef = B((ListView)s).Yol;
        if (hedef == Bilgisayar || e.Data.GetData(DataFormats.FileDrop) is not string[] yollar || yollar.Length == 0) return;
        if (yollar.All(y => string.Equals(Path.GetDirectoryName(y), hedef.TrimEnd('\\'), StringComparison.OrdinalIgnoreCase))) return; // aynı klasöre bırakıldı
        // Gezgin'deki kural: Ctrl kopyalar, Shift taşır; yoksa aynı sürücüde taşı, başka sürücüye kopyala.
        bool tasi = (e.KeyStates & DragDropKeyStates.ShiftKey) != 0 || (e.KeyStates & DragDropKeyStates.ControlKey) == 0 && string.Equals(Path.GetPathRoot(yollar[0]), Path.GetPathRoot(hedef), StringComparison.OrdinalIgnoreCase);
        e.Effects = tasi ? DragDropEffects.Move : DragDropEffects.Copy;
        Dispatcher.BeginInvoke(() => Islem(tasi ? 1 : 2, yollar, hedef)); // bırakma bitsin, sonra işlem penceresi
    }

    // ---------- Windows'un dosya işlemi: 1 taşı, 2 kopyala, 3 sil (geri dönüşüm kutusuna)
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct SHFILEOPSTRUCT
    {
        public IntPtr hwnd; public uint wFunc; public string pFrom; public string? pTo; public ushort fFlags;
        public int fAnyOperationsAborted; public IntPtr hNameMappings; public string? lpszProgressTitle;
    }
    [DllImport("shell32", CharSet = CharSet.Unicode)] static extern int SHFileOperation(ref SHFILEOPSTRUCT op);

    void Islem(int tur, IEnumerable<string> yollar, string? hedef)
    {
        var op = new SHFILEOPSTRUCT
        {
            hwnd = new System.Windows.Interop.WindowInteropHelper(this).Handle, wFunc = (uint)tur,
            pFrom = string.Join("\0", yollar) + "\0\0", pTo = hedef == null ? null : hedef + "\0\0",
            fFlags = 0x40, // FOF_ALLOWUNDO: silinen geri dönüşüm kutusuna; onay ve çakışma sorularını Windows sorar
        };
        SHFileOperation(ref op);
        YenileTikla(null, null);
    }

    // ---------- klavye
    void Tus(object s, KeyEventArgs e)
    {
        bool ctrl = Keyboard.Modifiers.HasFlag(ModifierKeys.Control), alt = Keyboard.Modifiers.HasFlag(ModifierKeys.Alt), yazi = Keyboard.FocusedElement is TextBox;
        Key k = e.Key == Key.System ? e.SystemKey : e.Key;
        bool islendi = true;
        if (ctrl && k == Key.L) { Adres.Focus(); Adres.SelectAll(); }
        else if (ctrl && k == Key.F) Suz.Focus();
        else if (ctrl && k == Key.T) YeniSekmeTikla(null, null);
        else if (ctrl && k == Key.W) SekmeKapat(B(L1));
        else if (ctrl && Keyboard.Modifiers.HasFlag(ModifierKeys.Shift) && k == Key.N) YeniKlasorTikla(null, null);
        else if (alt && k == Key.Left) GeriTikla(null, null);
        else if (alt && k == Key.Right) IleriTikla(null, null);
        else if (k == Key.F5) YenileTikla(null, null);
        else if (k == Key.F6) { CiftDugme.IsChecked = CiftDugme.IsChecked != true; CiftDegis(null, null); }
        else if (k == Key.Escape && yazi) { Suz.Text = ""; aktif.Focus(); }
        else if (yazi) islendi = false; // metin kutusundayken gerisi yazıya ait
        else if (k == Key.Enter) Secili.ForEach(Calistir);
        else if (k == Key.Back) YukariTikla(null, null);
        else if (k == Key.Delete) Sil();
        else if (k == Key.F2) YenidenAdlandir();
        else if (ctrl && k == Key.C) Panoya(false);
        else if (ctrl && k == Key.X) Panoya(true);
        else if (ctrl && k == Key.V) Yapistir();
        else if (k == Key.Tab && CiftDugme.IsChecked == true) Odakla(Diger);
        else islendi = false;
        e.Handled = islendi;
    }
}
