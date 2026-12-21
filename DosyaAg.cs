using System.Collections.Concurrent;
using System.IO;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Controls;

namespace WinBarDesktop;

/// Dosya gezgininin ağ tarafı: "Ağ" listesi, \\sunucu paylaşımları, Windows ağ oturumu ve FTP işlemleri.
public partial class Dosya
{
    const string Ag = "::ag"; // sanal kök: kayıtlı sunucular, ağ sürücüleri, ağ konumları, bulunan bilgisayarlar

    public static bool Sunucu(string y) => y.StartsWith(@"\\") && y.Trim('\\') is { Length: > 0 } s && !s.Contains('\\');
    /// Dosya sistemi yolu olmayanlar: içerikleri ayrı yoldan okunur.
    static bool Sanal(string y) => y == Ag || Ftp.Mi(y) || Sunucu(y);
    /// İçinde dosya işlemi yapılamayan listeler (sürücüler, ağ, bir sunucunun paylaşımları).
    static bool Islemsiz(string y) => y == Bilgisayar || y == Ag || Sunucu(y);

    public static string Ust(string yol)
    {
        if (yol == Bilgisayar || yol == Ag) return Bilgisayar;
        if (Ftp.Mi(yol)) return Ftp.Ust(yol) is { Length: > 0 } u ? u : Ag;
        if (Sunucu(yol)) return Ag;
        return Path.GetDirectoryName(yol.TrimEnd('\\')) ?? (yol.StartsWith(@"\\") ? @"\\" + yol.Trim('\\').Split('\\')[0] : Bilgisayar);
    }

    /// Kökten ("Bu bilgisayar") bu yola kadarki klasörler: yol çubuğunun parçaları.
    public static List<string> Zincir(string yol)
    {
        var l = new List<string>();
        for (string y = yol; ; y = Ust(y)) { l.Insert(0, y); if (y == Bilgisayar || l.Count > 200) break; }
        return l;
    }

    static string AdAl(string yol) => Ftp.Mi(yol) ? Ftp.Ad(yol) : Path.GetFileName(yol.TrimEnd('\\'));

    /// Adres çubuğuna ya da "Sunucuya bağlan"a yazılanı gezilecek yola çevirir.
    public static string AdresCoz(string a)
    {
        a = Environment.ExpandEnvironmentVariables(a.Trim().Trim('"'));
        if (a.StartsWith("ftp.", StringComparison.OrdinalIgnoreCase)) a = "ftp://" + a;
        if (Ftp.Mi(a)) return Ftp.Duzelt(a);
        if (a.StartsWith(@"\\") || a.StartsWith("//")) { a = a.Replace('/', '\\').TrimEnd('\\'); return a.Length <= 2 ? Ag : a; }
        return a.Equals("ağ", StringComparison.CurrentCultureIgnoreCase) ? Ag : a;
    }

    // ---------- \\sunucu: paylaşımlar
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct SHARE_INFO_1 { public string Ad; public uint Tur; public string? Aciklama; }
    [DllImport("netapi32", CharSet = CharSet.Unicode)] static extern int NetShareEnum(string sunucu, int duzey, out IntPtr tampon, int azami, out int okunan, out int toplam, ref int devam);
    [DllImport("netapi32")] static extern int NetApiBufferFree(IntPtr tampon);

    static List<Oge> Paylasimlar(string sunucu, bool gizli)
    {
        int devam = 0;
        int s = NetShareEnum(sunucu.Trim('\\'), 1, out var tampon, -1, out int okunan, out _, ref devam);
        if (s != 0) throw new System.ComponentModel.Win32Exception(s);
        try
        {
            var l = new List<Oge>();
            int boy = Marshal.SizeOf<SHARE_INFO_1>();
            for (int i = 0; i < okunan; i++)
            {
                var p = Marshal.PtrToStructure<SHARE_INFO_1>(tampon + i * boy);
                if ((p.Tur & 0xFF) != 0 || !gizli && (p.Tur & 0x80000000) != 0) continue; // yalnız disk paylaşımları; C$ gibi yönetim paylaşımları gizli sayılır
                l.Add(new Oge { Yol = sunucu.TrimEnd('\\') + "\\" + p.Ad, Ad = p.Ad, Klasor = true, Tur = string.IsNullOrEmpty(p.Aciklama) ? "Paylaşım" : p.Aciklama });
            }
            return l;
        }
        finally { NetApiBufferFree(tampon); }
    }

    // ---------- Windows ağ oturumu ve ağ sürücüleri (pencereleri Windows'unkidir; parolayı kullanıcı oraya yazar)
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    class NETRESOURCE { public int Kapsam, Tur, Gorunum, Kullanim; public string? Yerel, Uzak, Aciklama, Saglayici; }
    [DllImport("mpr", CharSet = CharSet.Unicode)] static extern int WNetAddConnection3(IntPtr hwnd, NETRESOURCE kaynak, string? parola, string? kullanici, int bayrak);
    [DllImport("mpr", CharSet = CharSet.Unicode)] static extern int WNetGetConnection(string yerel, System.Text.StringBuilder uzak, ref int uzunluk);
    [DllImport("mpr", CharSet = CharSet.Unicode)] static extern int WNetCancelConnection2(string ad, int bayrak, bool zorla);
    [DllImport("mpr")] static extern int WNetConnectionDialog(IntPtr hwnd, int tur);

    /// Erişim / oturum hatası mı (Windows'un oturum penceresini açmaya değer mi)?
    static bool GirisHatasi(Exception h)
    {
        int k = h is System.ComponentModel.Win32Exception w ? w.NativeErrorCode : h.HResult & 0xFFFF;
        return h is UnauthorizedAccessException || k is 5 or 86 or 1326 or 1327 or 1330 or 1331 or 1907 or 2202;
    }

    /// Paylaşıma (ya da sunucuya) bağlanır; gerekirse Windows kullanıcı adı ve parola sorar. 0: bağlandı.
    static int AgBaglan(IntPtr hwnd, string yol)
    {
        var p = yol.Trim('\\').Split('\\');
        var k = new NETRESOURCE { Tur = p.Length > 1 ? 1 /* disk */ : 0, Uzak = @"\\" + p[0] + "\\" + (p.Length > 1 ? p[1] : "IPC$") };
        return WNetAddConnection3(hwnd, k, null, null, 8 /* CONNECT_INTERACTIVE */);
    }

    static string AgSurucuHedef(string surucu)
    {
        var sb = new System.Text.StringBuilder(520);
        int n = sb.Capacity;
        return WNetGetConnection(surucu.TrimEnd('\\'), sb, ref n) == 0 ? sb.ToString() : "";
    }

    void SurucuBagla()
    {
        WNetConnectionDialog(Hwnd, 1);
        YenileTikla(null, null);
    }

    void SurucuKes(string surucu)
    {
        if (MessageBox.Show(this, $"{surucu.TrimEnd('\\')} ağ sürücüsünün bağlantısı kesilsin mi?\n{AgSurucuHedef(surucu)}", "Ağ sürücüsü", MessageBoxButton.OKCancel, MessageBoxImage.Question) != MessageBoxResult.OK) return;
        int s = WNetCancelConnection2(surucu.TrimEnd('\\'), 1 /* kalıcı bağlantıyı da kaldır */, false);
        if (s != 0) MessageBox.Show(this, new System.ComponentModel.Win32Exception(s).Message, "Bağlantı kesilemedi");
        YenileTikla(null, null);
    }

    void SunucuyaBaglan()
    {
        if (Ayarlar.Sor(@"Sunucu adresi  (ftp://sunucu, ftps://sunucu ya da \\bilgisayar)", "ftp://") is { } a && AdresCoz(a) is { Length: > 0 } yol && yol != "ftp://") Git(aktif, yol);
    }

    // ---------- "Ağ" listesi
    static string AgDosya => Path.Combine(Sistem.Klasor, "ag.txt");
    static List<string> AgKayitli() { try { return File.ReadAllLines(AgDosya).Where(s => s.Trim() != "").ToList(); } catch { return new(); } }

    /// Açılabilen FTP sunucusunu / ağ bilgisayarını "Ağ" listesine ekler.
    static void AgHatirla(string yol)
    {
        string? kok = Ftp.Mi(yol) ? Ftp.Kok(yol) : yol.StartsWith(@"\\") ? @"\\" + yol.Trim('\\').Split('\\')[0] : null;
        if (kok == null) return;
        var l = AgKayitli();
        if (l.Contains(kok, StringComparer.OrdinalIgnoreCase)) return;
        l.Add(kok);
        try { File.WriteAllLines(AgDosya, l); } catch { }
    }

    static void AgUnut(string kok)
    {
        try { File.WriteAllLines(AgDosya, AgKayitli().Where(k => !k.Equals(kok, StringComparison.OrdinalIgnoreCase))); } catch { }
        if (Ftp.Mi(kok)) Ftp.Unut(kok);
    }

    /// Kayıtlı sunucular, ağ sürücüleri ve Windows'ta "Ağ konumu ekle" ile eklenenler. Hemen döner; ağda görünen
    /// bilgisayarlar ayrıca aranır (AgKesfiEkle) ve bulundukça listeye eklenir.
    static List<Oge> AgOku()
    {
        var l = new List<Oge>();
        void Ekle(string yol, string ad, string tur, bool surucu = false)
        {
            if (!l.Any(o => o.Yol.Equals(yol, StringComparison.OrdinalIgnoreCase))) l.Add(new Oge { Yol = yol, Ad = ad, Klasor = true, Surucu = surucu, Tur = tur });
        }
        foreach (var k in AgKayitli()) Ekle(k, Ftp.Mi(k) ? k : k.Trim('\\'), Ftp.Mi(k) ? "FTP sunucusu" : "Sunucu");
        try { foreach (var d in DriveInfo.GetDrives().Where(d => d.DriveType == DriveType.Network)) Ekle(d.Name, $"{AgSurucuHedef(d.Name)} ({d.Name.TrimEnd('\\')})", "Ağ sürücüsü", true); } catch { }
        try
        {
            var kisayol = Sistem.Sta(AgKisayollari);
            if (kisayol.Wait(3000)) foreach (var (yol, ad) in kisayol.Result) Ekle(yol, ad, "Ağ konumu");
        }
        catch { }
        return l;
    }

    /// Windows'ta "Ağ konumu ekle" ile eklenen kısayolların hedefleri.
    static List<(string Yol, string Ad)> AgKisayollari()
    {
        var l = new List<(string, string)>();
        string klasor = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), @"Microsoft\Windows\Network Shortcuts");
        if (!Directory.Exists(klasor)) return l;
        dynamic wsh = Activator.CreateInstance(Type.GetTypeFromProgID("WScript.Shell")!)!;
        foreach (var k in Directory.EnumerateDirectories(klasor))
        {
            if (!File.Exists(Path.Combine(k, "target.lnk"))) continue;
            try
            {
                string hedef = (string)wsh.CreateShortcut(Path.Combine(k, "target.lnk")).TargetPath;
                if (hedef.StartsWith(@"\\") || Ftp.Mi(hedef)) l.Add((AdresCoz(hedef), Path.GetFileName(k)));
            }
            catch { }
        }
        return l;
    }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct NETRESOURCE_OKU { public int Kapsam, Tur, Gorunum, Kullanim; public string? Yerel, Uzak, Aciklama, Saglayici; }
    [DllImport("mpr")] static extern int WNetOpenEnum(int kapsam, int tur, int kullanim, IntPtr kaynak, out IntPtr h);
    [DllImport("mpr", EntryPoint = "WNetEnumResourceW")] static extern int WNetEnumResource(IntPtr h, ref int adet, IntPtr tampon, ref int boyut);
    [DllImport("mpr")] static extern int WNetCloseEnum(IntPtr h);

    /// Ağda görünen bilgisayarlar (Windows'un ağ komşuları). Ağ keşfi kapalıysa boş döner; yanıtı saniyeler sürebilir.
    /// (Kabuğun "Ağ" klasörü denenip bırakıldı: bu süreçte 15-30 sn bekletiyor, üstelik yalnız TV / modem gibi aygıtları veriyordu.)
    static List<Oge> AgKesfet()
    {
        var l = new List<Oge>();
        if (WNetOpenEnum(5 /* RESOURCE_CONTEXT */, 0, 0, IntPtr.Zero, out var h) != 0) return l;
        const int Boyut = 32768;
        var tampon = Marshal.AllocHGlobal(Boyut);
        try
        {
            while (true)
            {
                int adet = -1, boyut = Boyut;
                if (WNetEnumResource(h, ref adet, tampon, ref boyut) != 0) break;
                for (int i = 0; i < adet; i++)
                {
                    var k = Marshal.PtrToStructure<NETRESOURCE_OKU>(tampon + i * Marshal.SizeOf<NETRESOURCE_OKU>());
                    if (k.Gorunum == 2 /* bilgisayar */ && k.Uzak is { Length: > 2 } u && u.StartsWith(@"\\"))
                        l.Add(new Oge { Yol = u, Ad = u.Trim('\\'), Klasor = true, Tur = string.IsNullOrEmpty(k.Aciklama) ? "Bilgisayar" : k.Aciklama });
                }
            }
        }
        finally { Marshal.FreeHGlobal(tampon); WNetCloseEnum(h); }
        return l;
    }

    static Task<List<Oge>>? agKesif; // süren ya da son keşif: her yenilemede yeni bir arama başlamasın
    static DateTime agKesifZamani;

    async void AgKesfiEkle(ListView l, Bolme b, int istek)
    {
        if (agKesif == null || agKesif.IsCompleted && DateTime.Now - agKesifZamani > TimeSpan.FromMinutes(1))
            (agKesif, agKesifZamani) = (Task.Run(() => { try { return AgKesfet(); } catch { return new List<Oge>(); } }), DateTime.Now);
        var bulunan = await agKesif;
        if (istek != b.Istek) return; // bu arada başka yere gidildi
        var yeni = bulunan.Where(y => !b.Hepsi.Any(o => o.Yol.Equals(y.Yol, StringComparison.OrdinalIgnoreCase))).ToList();
        if (yeni.Count == 0) return;
        b.Hepsi = b.Hepsi.Concat(yeni).ToList();
        if (B(l) == b) Goster(l);
    }

    /// Tanı: "Ağ" listesinin parçalarını süreleriyle yazar.
    public static List<string> AgSina()
    {
        var c = new List<string>();
        var sw = System.Diagnostics.Stopwatch.StartNew();
        var liste = AgOku();
        c.Add($"liste: {liste.Count} öğe, {sw.ElapsedMilliseconds} ms");
        c.AddRange(liste.Select(o => $"  {o.Tur}: {o.Ad} -> {o.Yol}"));
        sw.Restart();
        var kesif = AgKesfet();
        c.Add($"keşif: {kesif.Count} bilgisayar, {sw.ElapsedMilliseconds} ms");
        c.AddRange(kesif.Select(o => $"  {o.Tur}: {o.Ad} -> {o.Yol}"));
        sw.Restart();
        try { c.Add($"\\\\localhost paylaşımları (gizliler dahil): {string.Join(", ", Paylasimlar(@"\\localhost", true).Select(o => o.Ad))}, {sw.ElapsedMilliseconds} ms"); }
        catch (Exception h) { c.Add("\\\\localhost paylaşımları: " + h.Message); }
        return c;
    }

    // ---------- FTP işlemleri
    (List<string> Yollar, bool Kes)? ftpPano; // FTP'de kesilen / kopyalananlar (Windows panosu FTP adresi taşıyamaz)
    CancellationTokenSource? ftpIptal;
    static string Indirilenler => Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile), "Downloads");
    static readonly string FtpGeciciKok = Path.Combine(Path.GetTempPath(), "WinBarDesktop-ftp");
    static readonly ConcurrentDictionary<string, string> ftpInen = new(); // bu oturumda açmak / önizlemek için inen dosyalar

    /// FTP'yi ilgilendiren taşıma (1) / kopyalama (2) / silme (3): indirme, yükleme ya da sunucuda işlem.
    async Task FtpIslem(int tur, List<string> yollar, string? hedef)
    {
        if (ftpIptal != null) { Bildir("Süren bir FTP işlemi var: bitmesini bekle ya da Esc ile durdur"); return; }
        bool kaynakFtp = Ftp.Mi(yollar[0]), hedefFtp = hedef != null && Ftp.Mi(hedef);
        if (tur == 3 && MessageBox.Show(this, $"{yollar.Count} öğe sunucudan kalıcı olarak silinsin mi?\nBu işlem geri alınamaz.", "FTP'den sil", MessageBoxButton.OKCancel, MessageBoxImage.Warning) != MessageBoxResult.OK) return;
        var iptal = ftpIptal = new CancellationTokenSource();
        var hatalar = new List<string>();
        int biten = 0, toplam = yollar.Count;
        string fiil = tur == 3 ? "Siliniyor" : hedefFtp ? "Yükleniyor" : "İndiriliyor";
        void Durumla(string ad) => Dispatcher.BeginInvoke(() => Durum.Text = $"{fiil}: {ad}  ({Math.Min(biten + 1, toplam)}/{toplam})  ·  Esc: durdur");
        try
        {
            Durum.Text = fiil + "\u2026";
            if (tur != 3)
            {
                // Hedefte aynı adlı öğe varsa bir kez sor.
                var varolan = await Task.Run(() => (hedefFtp ? Ftp.Listele(hedef!).Select(g => g.Ad) : Directory.EnumerateFileSystemEntries(hedef!).Select(y => Path.GetFileName(y)!)).ToHashSet(StringComparer.OrdinalIgnoreCase));
                var cakisan = yollar.Where(y => varolan.Contains(hedefFtp ? AdAl(y) : Ftp.YerelAd(AdAl(y)))).ToList();
                if (cakisan.Count > 0)
                {
                    var c = MessageBox.Show(this, $"{cakisan.Count} öğe hedefte zaten var (örneğin {AdAl(cakisan[0])}).\n\nEvet: üzerine yaz\nHayır: bunları atla", "Aynı adlı öğeler", MessageBoxButton.YesNoCancel, MessageBoxImage.Question);
                    if (c == MessageBoxResult.Cancel) return;
                    if (c == MessageBoxResult.No) yollar = yollar.Except(cakisan).ToList();
                }
                toplam = yollar.Count;
            }
            var yuklenen = new List<string>();
            await Task.Run(() =>
            {
                var bilgi = kaynakFtp ? Ftp.Bilgi(yollar) : null;
                foreach (var y in yollar)
                {
                    if (iptal.IsCancellationRequested) break;
                    string ad = AdAl(y);
                    try
                    {
                        Durumla(ad);
                        if (kaynakFtp && !bilgi!.ContainsKey(y)) throw new IOException("sunucuda bulunamadı");
                        if (tur == 3) Ftp.SilHepsi(y, bilgi![y], iptal.Token);
                        else if (kaynakFtp && hedefFtp)
                        {
                            if (tur == 1 && Ftp.Kok(y).Equals(Ftp.Kok(hedef!), StringComparison.OrdinalIgnoreCase)) Ftp.Tasi(y, hedef!);
                            else
                            {
                                // Sunucudan sunucuya: geçici klasör üstünden
                                string gecici = Path.Combine(FtpGeciciKok, "aktar-" + Guid.NewGuid().ToString("N"), Ftp.YerelAd(ad));
                                Directory.CreateDirectory(Path.GetDirectoryName(gecici)!);
                                try
                                {
                                    Ftp.IndirHepsi(y, bilgi![y], gecici, iptal.Token, Durumla);
                                    Ftp.YukleHepsi(gecici, Ftp.Birlestir(hedef!, ad), iptal.Token, Durumla);
                                }
                                finally { try { Directory.Delete(Path.GetDirectoryName(gecici)!, true); } catch { } }
                                if (tur == 1) Ftp.SilHepsi(y, bilgi[y], iptal.Token);
                            }
                        }
                        else if (kaynakFtp)
                        {
                            Ftp.IndirHepsi(y, bilgi![y], Path.Combine(hedef!, Ftp.YerelAd(ad)), iptal.Token, Durumla);
                            if (tur == 1) Ftp.SilHepsi(y, bilgi[y], iptal.Token);
                        }
                        else
                        {
                            Ftp.YukleHepsi(y, Ftp.Birlestir(hedef!, ad), iptal.Token, Durumla);
                            if (tur == 1) yuklenen.Add(y);
                        }
                        biten++;
                    }
                    catch (Exception h) when (h is not Ftp.GirisGerek && !iptal.IsCancellationRequested) { hatalar.Add($"{ad}: {h.Message}"); }
                    catch (Exception) when (iptal.IsCancellationRequested) { break; }
                }
                if (yuklenen.Count > 0) Cop(yuklenen); // sunucuya taşınan yerel dosyalar geri dönüşüm kutusuna
            });
        }
        catch (Ftp.GirisGerek) { hatalar.Add("Oturum açılamadı: sunucunun klasörünü yeniden açıp giriş yap."); }
        catch (Exception h) { hatalar.Add(h.Message); }
        finally { ftpIptal = null; }
        YenileTikla(null, null);
        Bildir(iptal.IsCancellationRequested ? $"Durduruldu ({biten}/{toplam} öğe tamamlandı)" : $"{(tur == 3 ? "Silindi" : hedefFtp ? "Yüklendi" : "İndirildi")}: {biten} öğe" + (hatalar.Count > 0 ? $", {hatalar.Count} hata" : ""));
        if (hatalar.Count > 0) MessageBox.Show(this, string.Join("\n", hatalar.Take(8)) + (hatalar.Count > 8 ? $"\n\u2026 ve {hatalar.Count - 8} hata daha" : ""), "FTP işlemi", MessageBoxButton.OK, MessageBoxImage.Warning);
    }

    /// FTP dosyasını geçici klasöre indirir (açmak ve önizlemek için); bu oturumda inmişse yeniden indirmez.
    static Task<string> FtpGecici(Oge o) => Task.Run(() =>
    {
        string anahtar = $"{o.Yol}|{o.Boyut}|{o.Tarih.Ticks}";
        if (ftpInen.TryGetValue(anahtar, out var var_) && File.Exists(var_)) return var_;
        string yerel = Path.Combine(FtpGeciciKok, Guid.NewGuid().ToString("N")[..8], Ftp.YerelAd(o.Ad));
        Directory.CreateDirectory(Path.GetDirectoryName(yerel)!);
        Ftp.Indir(o.Yol, yerel, CancellationToken.None);
        return ftpInen[anahtar] = yerel;
    });

    async void FtpAc(Oge o)
    {
        Durum.Text = "İndiriliyor: " + o.Ad + "\u2026";
        try
        {
            string yerel = await FtpGecici(o);
            Uygulamalar.Ac(yerel);
            Bildir("Geçici kopya açıldı; orada yapılan değişiklik sunucuya yazılmaz");
        }
        catch (Exception h) { Bildir("Açılamadı: " + h.Message); }
    }

    async void FtpAdlandir(List<Oge> sec)
    {
        var yeni = new List<string>();
        if (sec.Count == 1) { if (Ayarlar.Sor("Yeni ad", sec[0].Ad) is { } ad && ad != sec[0].Ad) yeni.Add(ad); }
        else if (Ayarlar.Sor($"{sec.Count} öğe için ad (# = sıra numarası)", Path.GetFileNameWithoutExtension(sec[0].Ad) + " #") is { } desen)
            yeni = TopluAd(desen, sec.Select(o => o.Ad).ToList(), sec.Select(o => o.Klasor).ToList());
        if (yeni.Count == 0) return;
        try { await Task.Run(() => { for (int i = 0; i < yeni.Count; i++) Ftp.Adlandir(sec[i].Yol, yeni[i]); }); }
        catch (Exception h) { MessageBox.Show(this, h.Message, "Yeniden adlandırılamadı"); }
        YenileTikla(null, null);
    }
}
