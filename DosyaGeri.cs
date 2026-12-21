using System.IO;
using System.Runtime.InteropServices;
using System.Text;

namespace WinBarDesktop;

/// Dosya gezgininin geri al / yinele tarafı ve Windows'un dosya işlemi (kopyala, taşı, sil).
/// Geri alınabilenler: kopyalama, taşıma, geri dönüşüm kutusuna silme, yeniden adlandırma, yeni klasör / dosya, zip ve çıkarma.
/// Kalıcı silme ve FTP işlemleri geri alınamaz.
public partial class Dosya
{
    /// Geri ve Ileri arka planda çalışır; hata iletisi (yoksa null) döndürür.
    record GeriKaydi(string Ad, Func<string?> Geri, Func<string?> Ileri);
    readonly Stack<GeriKaydi> geriYigin = new(), ileriYigin = new();

    void GeriEkle(string ad, Func<string?> geri, Func<string?> ileri) { geriYigin.Push(new(ad, geri, ileri)); ileriYigin.Clear(); }

    async void GeriAl(bool yinele = false)
    {
        var (kaynak, hedef) = yinele ? (ileriYigin, geriYigin) : (geriYigin, ileriYigin);
        if (kaynak.Count == 0) { Bildir(yinele ? "Yinelenecek işlem yok" : "Geri alınacak işlem yok"); return; }
        var k = kaynak.Pop();
        string? hata = await Sistem.Sta(yinele ? k.Ileri : k.Geri);
        if (hata == null) hedef.Push(k);
        YenileTikla(null, null);
        Bildir(hata != null ? (yinele ? "Yinelenemedi: " : "Geri alınamadı: ") + hata : (yinele ? "Yinelendi: " : "Geri alındı: ") + k.Ad);
    }

    // ---------- Windows'un dosya işlemi: 1 taşı, 2 kopyala, 3 sil
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct SHFILEOPSTRUCT
    {
        public IntPtr hwnd; public uint wFunc; public string pFrom; public string? pTo; public ushort fFlags;
        public int fAnyOperationsAborted; public IntPtr hNameMappings; public string? lpszProgressTitle;
    }
    [DllImport("shell32", CharSet = CharSet.Unicode)] static extern int SHFileOperation(ref SHFILEOPSTRUCT op);
    [DllImport("shell32")] static extern void SHUpdateRecycleBinIcon();

    const int GeriDonusum = 0x40;            // FOF_ALLOWUNDO: silinen geri dönüşüm kutusuna
    const int Sessiz = 0x4 | 0x10 | 0x400;   // FOF_SILENT | FOF_NOCONFIRMATION | FOF_NOERRORUI
    const int KaliciUyar = 0x4000;           // FOF_WANTNUKEWARNING: kutuya sığmayan kalıcı silinecekse yine de sor

    static int Kabukla(IntPtr hwnd, int tur, IEnumerable<string> yollar, string? hedef, int bayrak)
    {
        var op = new SHFILEOPSTRUCT { hwnd = hwnd, wFunc = (uint)tur, pFrom = string.Join("\0", yollar) + "\0\0", pTo = hedef == null ? null : hedef + "\0\0", fFlags = (ushort)bayrak };
        return SHFileOperation(ref op);
    }

    static bool Var(string y) => File.Exists(y) || Directory.Exists(y);
    static HashSet<string> Adlar(string klasor) { try { return Directory.EnumerateFileSystemEntries(klasor).Select(y => Path.GetFileName(y)!).ToHashSet(StringComparer.OrdinalIgnoreCase); } catch { return new(); } }

    /// Kopyalar, taşır ya da siler. İlerleme, çakışma ve onay pencereleri Windows'unkidir; işlem arayüzü dondurmasın diye
    /// kendi iş parçacığında yürür. FTP adresleri FtpIslem'e gider.
    async void Islem(int tur, IEnumerable<string> yollar0, string? hedef, bool kalici = false)
    {
        var yollar = yollar0.ToList();
        if (yollar.Count == 0) return;
        if (Ftp.Mi(yollar[0]) || hedef != null && Ftp.Mi(hedef)) { await FtpIslem(tur, yollar, hedef); return; }
        IntPtr hwnd = Hwnd;
        var kayit = await Sistem.Sta<GeriKaydi?>(() =>
        {
            string Hedef(string y) => Path.Combine(hedef!, Path.GetFileName(y.TrimEnd('\\')));
            var onceki = tur == 2 ? Adlar(hedef!) : null;
            var vardi = tur == 1 ? yollar.Where(y => Var(Hedef(y))).ToHashSet() : null;
            // Aynı klasöre kopyalama: Windows "ad - Kopya" üretsin.
            bool ayniYer = tur == 2 && yollar.Any(y => string.Equals(Path.GetDirectoryName(y.TrimEnd('\\')), hedef!.TrimEnd('\\'), StringComparison.OrdinalIgnoreCase));
            Kabukla(hwnd, tur, yollar, hedef, (kalici ? 0 : GeriDonusum) | (ayniYer ? 0x8 /* FOF_RENAMEONCOLLISION */ : 0));
            if (tur == 3)
            {
                var silinen = yollar.Where(y => !Var(y)).ToList();
                return kalici || silinen.Count == 0 ? null : new GeriKaydi($"silme ({silinen.Count} öğe)", () => CopGeri(silinen), () => Cop(silinen));
            }
            if (tur == 2)
            {
                // shortcut: yeni gelenler klasörün önceki / sonraki adlarının farkından bulunur; o sırada başka bir program aynı klasöre dosya yazarsa o da sayılır
                var yeni = Adlar(hedef!).Except(onceki!).Select(a => Path.Combine(hedef!, a)).ToList();
                return yeni.Count == 0 ? null : new GeriKaydi($"kopyalama ({yeni.Count} öğe)", () => Cop(yeni), () => CopGeri(yeni));
            }
            var tasinan = yollar.Where(y => !vardi!.Contains(y) && !Var(y) && Var(Hedef(y))).Select(y => (Kaynak: y, Hedef: Hedef(y))).ToList();
            return tasinan.Count == 0 ? null : new GeriKaydi($"taşıma ({tasinan.Count} öğe)", () => TasiHepsi(tasinan.Select(t => (t.Hedef, t.Kaynak)).ToList()), () => TasiHepsi(tasinan));
        });
        if (kayit != null) { geriYigin.Push(kayit); ileriYigin.Clear(); }
        YenileTikla(null, null);
    }

    /// Öğeleri sessizce yeni yollarına taşır (yeniden adlandırma ve taşımanın geri alınması). Hedefte aynı ad varsa hiçbirine dokunmaz.
    static string? TasiHepsi(IReadOnlyList<(string Kaynak, string Hedef)> ciftler)
    {
        foreach (var (k, h) in ciftler)
        {
            if (!Var(k)) return "bulunamadı: " + k;
            if (Var(h)) return "zaten var: " + h;
        }
        try
        {
            foreach (var (k, h) in ciftler)
            {
                if (!Directory.Exists(k)) File.Move(k, h);
                else if (string.Equals(Path.GetPathRoot(k), Path.GetPathRoot(h), StringComparison.OrdinalIgnoreCase)) Directory.Move(k, h);
                else if (Kabukla(IntPtr.Zero, 1, new[] { k }, Path.GetDirectoryName(h), Sessiz) != 0) return "taşınamadı: " + k; // başka sürücüye klasör
            }
        }
        catch (Exception e) { return e.Message; }
        return null;
    }

    /// Öğeleri sormadan geri dönüşüm kutusuna gönderir.
    static string? Cop(IReadOnlyList<string> yollar)
    {
        var olan = yollar.Where(Var).ToList();
        if (olan.Count == 0) return "bulunamadı: " + Path.GetFileName(yollar[0]);
        int s = Kabukla(IntPtr.Zero, 3, olan, null, GeriDonusum | Sessiz | KaliciUyar);
        return s == 0 && !olan.Any(Var) ? null : "silinemedi" + (s != 0 ? $" (kod {s})" : "");
    }

    /// Geri dönüşüm kutusundaki "$I…" kayıt dosyasını çözer: silinen öğenin özgün yolu ve silinme zamanı.
    public static (string Yol, long Zaman)? CopKaydi(byte[] b)
    {
        if (b.Length < 28) return null;
        long surum = BitConverter.ToInt64(b, 0), zaman = BitConverter.ToInt64(b, 16);
        if (surum == 2) // Windows 10+: yol uzunluğu (karakter, sondaki 0 dahil) + yol
        {
            int n = BitConverter.ToInt32(b, 24);
            return n > 0 && 28 + n * 2 <= b.Length ? (Encoding.Unicode.GetString(b, 28, (n - 1) * 2), zaman) : null;
        }
        string y = Encoding.Unicode.GetString(b, 24, (b.Length - 24) & ~1); // eski sürüm: sabit 260 karakterlik alan
        int son = y.IndexOf('\0');
        return (son < 0 ? y : y[..son], zaman);
    }

    /// Geri dönüşüm kutusundaki öğeleri özgün yerlerine geri koyar (aynı yoldan birden çok silinmişse en son silineni).
    static string? CopGeri(IReadOnlyList<string> yollar)
    {
        string? hata = null;
        try
        {
            string sid = System.Security.Principal.WindowsIdentity.GetCurrent().User!.Value;
            foreach (var grup in yollar.GroupBy(y => Path.GetPathRoot(y) ?? "", StringComparer.OrdinalIgnoreCase))
            {
                string kutu = Path.Combine(grup.Key, "$Recycle.Bin", sid);
                var kayitlar = new List<(string I, string Yol, long Zaman)>();
                try
                {
                    foreach (var i in Directory.EnumerateFiles(kutu, "$I*"))
                        try { if (CopKaydi(File.ReadAllBytes(i)) is { } k) kayitlar.Add((i, k.Yol, k.Zaman)); } catch { }
                }
                catch { }
                foreach (var y in grup)
                {
                    var k = kayitlar.Where(k => k.Yol.Equals(y, StringComparison.OrdinalIgnoreCase)).OrderByDescending(k => k.Zaman).FirstOrDefault();
                    if (k.I == null) { hata ??= "geri dönüşüm kutusunda bulunamadı: " + Path.GetFileName(y); continue; }
                    if (Var(y)) { hata ??= "zaten var: " + y; continue; }
                    string r = Path.Combine(kutu, "$R" + Path.GetFileName(k.I)[2..]);
                    try
                    {
                        Directory.CreateDirectory(Path.GetDirectoryName(y)!);
                        if (Directory.Exists(r)) Directory.Move(r, y); else File.Move(r, y);
                        File.Delete(k.I);
                        kayitlar.Remove(k);
                    }
                    catch (Exception e) { hata ??= e.Message; }
                }
            }
            SHUpdateRecycleBinIcon();
        }
        catch (Exception e) { hata ??= e.Message; }
        return hata;
    }

    /// Tanı: açık penceredeki klasörün dosyalarıyla, pencerenin kendi işlem yolunu dener (kopyala → geri al → yinele → taşı →
    /// geri al; FTP adresi verilirse yükle → indir). Sonucu yazar ve programdan çıkar. Yalnız geçici sınama klasöründe çalıştırılır.
    public static async void TaniIslem(string? ftp)
    {
        var w = aciklar[^1];
        var c = new List<string>();
        void Adim(string ad, bool ok) => c.Add((ok ? "tamam  " : "KALDI  ") + ad);
        async Task<bool> Bekle(Func<bool> kosul) { for (int i = 0; i < 100 && !kosul(); i++) await Task.Delay(150); return kosul(); }
        try
        {
            await Bekle(() => B(w.L1).Yuklendi && w.L1.Items.Count > 0);
            string kok = B(w.L1).Yol, hedef = Path.Combine(kok, "hedef"), inen = Path.Combine(kok, "inen");
            var dosyalar = B(w.L1).Hepsi.Where(o => !o.Klasor).Select(o => o.Yol).ToList();
            string ilk = Path.Combine(hedef, Path.GetFileName(dosyalar[0]));
            Adim($"klasör okundu ({dosyalar.Count} dosya)", dosyalar.Count >= 2);
            w.Islem(2, dosyalar, hedef);
            Adim("kopyala", await Bekle(() => w.geriYigin.Count == 1) && dosyalar.All(d => File.Exists(Path.Combine(hedef, Path.GetFileName(d)))));
            w.GeriAl();
            Adim("kopyalamayı geri al", await Bekle(() => w.ileriYigin.Count == 1) && Adlar(hedef).Count == 0);
            w.GeriAl(true);
            Adim("kopyalamayı yinele", await Bekle(() => w.geriYigin.Count == 1 && File.Exists(ilk)) && Adlar(hedef).Count == dosyalar.Count);
            w.GeriAl();
            await Bekle(() => w.ileriYigin.Count == 1);
            w.Islem(1, dosyalar, hedef);
            Adim("taşı", await Bekle(() => w.geriYigin.Count == 1 && w.ileriYigin.Count == 0) && !File.Exists(dosyalar[0]) && File.Exists(ilk));
            w.GeriAl();
            Adim("taşımayı geri al", await Bekle(() => w.ileriYigin.Count == 1) && dosyalar.All(File.Exists) && Adlar(hedef).Count == 0);
            w.Islem(2, new[] { dosyalar[0] }, kok);
            Adim("aynı klasöre kopyala ve geri al", await Bekle(() => w.geriYigin.Count == 1) && Adlar(kok).Count == dosyalar.Count + 3 && await GeriBekle());
            async Task<bool> GeriBekle() { w.GeriAl(); return await Bekle(() => w.ileriYigin.Count == 1 && Adlar(kok).Count == dosyalar.Count + 2); }
            if (ftp != null)
            {
                string uzak = Ftp.Birlestir(Ftp.Duzelt(ftp), "pencere sınaması " + Environment.ProcessId);
                await Task.Run(() => Ftp.KlasorYap(uzak));
                w.Islem(2, dosyalar, uzak);
                Adim("FTP'ye yükle", await Bekle(() => w.ftpIptal == null && Task.Run(() => Ftp.Listele(uzak)).Result.Count == dosyalar.Count));
                w.Islem(2, dosyalar.Select(d => Ftp.Birlestir(uzak, Path.GetFileName(d))), inen);
                Adim("FTP'den indir", await Bekle(() => w.ftpIptal == null && Adlar(inen).Count == dosyalar.Count)
                    && dosyalar.All(d => File.ReadAllBytes(d).AsSpan().SequenceEqual(File.ReadAllBytes(Path.Combine(inen, Path.GetFileName(d))))));
                w.Git(w.L1, uzak);
                Adim("FTP klasörünü pencerede aç", await Bekle(() => B(w.L1).Yol == uzak && w.L1.Items.Count == dosyalar.Count));
                await Task.Run(() => Ftp.SilHepsi(uzak, new Ftp.Girdi("", true, -1, default), CancellationToken.None));
            }
            c.Add(c.Any(s => s.StartsWith("KALDI")) ? "KALDI" : "GEÇTİ");
        }
        catch (Exception h) { c.Add("KALDI  " + h); }
        c.ForEach(Console.WriteLine);
        Environment.Exit(c[^1] == "GEÇTİ" ? 0 : 1);
    }

    /// Uçtan uca sınama (tanı): geçici klasörde gerçek dosyalarla kopyala / taşı / sil / geri yükle.
    public static List<string> GeriSina()
    {
        var cikti = new List<string>();
        string kok = Path.Combine(Path.GetTempPath(), "wbd-geri-sinama-" + Environment.ProcessId), a = Path.Combine(kok, "a"), b = Path.Combine(kok, "b");
        void Adim(string ad, bool ok) => cikti.Add((ok ? "tamam  " : "KALDI  ") + ad);
        try
        {
            Directory.CreateDirectory(Path.Combine(a, "klasör"));
            Directory.CreateDirectory(b);
            string d1 = Path.Combine(a, "bir.txt"), d2 = Path.Combine(a, "klasör", "iki.txt"), kl = Path.Combine(a, "klasör");
            File.WriteAllText(d1, "bir");
            File.WriteAllText(d2, "iki");
            var ikisi = new[] { d1, kl };
            Adim("çöpe gönder", Cop(ikisi) == null && !Var(d1) && !Var(kl));
            Adim("çöpten geri yükle (dosya ve dolu klasör)", CopGeri(ikisi) == null && File.ReadAllText(d1) == "bir" && File.ReadAllText(d2) == "iki");
            Adim("ikinci kez geri yükleme bulunamaz", CopGeri(ikisi) != null);
            var cift = new List<(string, string)> { (d1, Path.Combine(b, "bir.txt")), (kl, Path.Combine(b, "klasör")) };
            Adim("taşı", TasiHepsi(cift) == null && !Var(d1) && File.ReadAllText(Path.Combine(b, "klasör", "iki.txt")) == "iki");
            Adim("taşımayı geri al", TasiHepsi(cift.Select(c => (c.Item2, c.Item1)).ToList()) == null && Var(d1) && Var(d2) && !Var(Path.Combine(b, "bir.txt")));
            File.WriteAllText(Path.Combine(b, "bir.txt"), "engel");
            Adim("hedefte aynı ad varken taşımaz", TasiHepsi(cift) != null && Var(d1) && Var(kl));
            Adim("kopyala (Windows işlemi)", Kabukla(IntPtr.Zero, 2, new[] { kl }, b, Sessiz) == 0 && File.ReadAllText(Path.Combine(b, "klasör", "iki.txt")) == "iki");
            Adim("aynı klasöre kopyala: yeni adla", Kabukla(IntPtr.Zero, 2, new[] { d1 }, a, Sessiz | 0x8) == 0 && Adlar(a).Count == 3);
            cikti.Add(cikti.Any(s => s.StartsWith("KALDI")) ? "KALDI" : "GEÇTİ");
        }
        catch (Exception h) { cikti.Add("KALDI  " + h.Message); }
        finally { try { Directory.Delete(kok, true); } catch { } }
        return cikti;
    }
}
