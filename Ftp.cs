using System.IO;
using System.Net;
using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
using System.Windows;
using System.Windows.Controls;

namespace WinBarDesktop;

/// FTP / FTPS istemcisi (.NET'in FtpWebRequest'i üstünde): listeleme, indirme, yükleme, silme, yeniden adlandırma, klasör.
/// Adres biçimi "ftp://kullanici@sunucu:kapi/yol". Parola adreste tutulmaz: bellekte durur, kullanıcı isterse
/// Windows'un kullanıcıya özel şifrelemesiyle (DPAPI) ftp.txt'ye yazılır.
/// Yollar sunucunun oturum açılış klasörüne göredir (FTP adreslerinin olağan anlamı).
static class Ftp
{
    public record Girdi(string Ad, bool Klasor, long Boyut, DateTime Tarih, bool Bag = false);
    public class GirisGerek(bool reddedildi) : Exception("Oturum açmak gerekiyor") { public readonly bool Reddedildi = reddedildi; }

    public static bool Mi(string y) => y.StartsWith("ftp://", StringComparison.OrdinalIgnoreCase) || y.StartsWith("ftps://", StringComparison.OrdinalIgnoreCase);

    // ---------- adres
    /// "ftp://k@sunucu/a/b" → ("ftp://k@sunucu", "/a/b"); sunucunun kökünde yol "".
    public static (string Kok, string Yol) Ayir(string url)
    {
        int j = url.IndexOf('/', url.IndexOf("://") + 3);
        return j < 0 ? (url, "") : (url[..j], url[j..].TrimEnd('/'));
    }
    public static string Kok(string url) => Ayir(url).Kok;
    public static string Ad(string url) { var (k, y) = Ayir(url); return y == "" ? k[(k.IndexOf("://") + 3)..] : y[(y.LastIndexOf('/') + 1)..]; }
    /// Üst klasör; sunucunun kökündeyse "".
    public static string Ust(string url) { var (k, y) = Ayir(url); return y == "" ? "" : k + y[..y.LastIndexOf('/')]; }
    public static string Birlestir(string klasor, string ad) => klasor.TrimEnd('/') + "/" + ad;
    public static string YerelAd(string ad) => string.Concat(ad.Select(c => Array.IndexOf(Path.GetInvalidFileNameChars(), c) >= 0 ? '_' : c));

    /// Yazılan adresi düzeltir: parolayı adresten çıkarıp belleğe alır, sondaki "/" işaretini atar.
    public static string Duzelt(string yazilan)
    {
        int i = yazilan.IndexOf("://");
        string sema = yazilan[..i].ToLowerInvariant(), kalan = yazilan[(i + 3)..];
        int j = kalan.IndexOf('/');
        string yetki = j < 0 ? kalan : kalan[..j], yol = j < 0 ? "" : kalan[j..].TrimEnd('/');
        int a = yetki.LastIndexOf('@');
        string kim = a < 0 ? "" : yetki[..a], sunucu = yetki[(a + 1)..].ToLowerInvariant();
        string? parola = null;
        if (kim.IndexOf(':') is >= 0 and var p) (kim, parola) = (kim[..p], kim[(p + 1)..]);
        string kok = $"{sema}://{(kim == "" ? "" : kim + "@")}{sunucu}";
        if (parola != null) lock (kimlikler) kimlikler[kok] = new NetworkCredential(Uri.UnescapeDataString(kim), Uri.UnescapeDataString(parola));
        return kok + yol;
    }

    // ---------- kimlik
    static readonly Dictionary<string, NetworkCredential> kimlikler = new(StringComparer.OrdinalIgnoreCase); // kök → kimlik (bellekte)
    static string KayitDosya => Path.Combine(Sistem.Klasor, "ftp.txt"); // satır: kök <sekme> şifreli parola

    static NetworkCredential? Kimlik(string kok)
    {
        lock (kimlikler)
        {
            if (kimlikler.TryGetValue(kok, out var k)) return k;
            string yetki = kok[(kok.IndexOf("://") + 3)..];
            int a = yetki.LastIndexOf('@');
            if (a < 0) return kimlikler[kok] = new NetworkCredential("anonymous", "anonymous@"); // adsız oturumun alışılmış kimliği
            try
            {
                foreach (var s in File.ReadAllLines(KayitDosya).Select(x => x.Split('\t')).Where(s => s.Length == 2 && s[0].Equals(kok, StringComparison.OrdinalIgnoreCase)))
                    return kimlikler[kok] = new NetworkCredential(Uri.UnescapeDataString(yetki[..a]),
                        Encoding.UTF8.GetString(ProtectedData.Unprotect(Convert.FromBase64String(s[1]), null, DataProtectionScope.CurrentUser)));
            }
            catch { }
            return null;
        }
    }

    static void Kaydet(string kok, string? parola)
    {
        try
        {
            var l = File.Exists(KayitDosya) ? File.ReadAllLines(KayitDosya).Where(s => !s.StartsWith(kok + "\t", StringComparison.OrdinalIgnoreCase)).ToList() : new List<string>();
            if (parola != null) l.Add(kok + "\t" + Convert.ToBase64String(ProtectedData.Protect(Encoding.UTF8.GetBytes(parola), null, DataProtectionScope.CurrentUser)));
            File.WriteAllLines(KayitDosya, l);
        }
        catch { }
    }

    /// Sunucunun bellekteki ve kayıtlı parolasını siler.
    public static void Unut(string kok)
    {
        lock (kimlikler) kimlikler.Remove(kok);
        Kaydet(kok, null);
    }

    /// Kullanıcı adı ve parola sorar (ikisini de kullanıcı yazar). Yeni kök adres döner; vazgeçilirse null.
    public static string? GirisSor(Window sahip, string kok, bool reddedildi)
    {
        string yetki = kok[(kok.IndexOf("://") + 3)..], sema = kok[..kok.IndexOf("://")];
        int a = yetki.LastIndexOf('@');
        string sunucu = yetki[(a + 1)..];
        var ad = new TextBox { Text = a < 0 ? "" : Uri.UnescapeDataString(yetki[..a]), Padding = new Thickness(6, 5, 6, 5) };
        var parola = new PasswordBox { Padding = new Thickness(6, 5, 6, 5) };
        var hatirla = new CheckBox { Content = "Parolayı bu bilgisayarda hatırla", Margin = new Thickness(0, 12, 0, 0) };
        var tamam = new Button { Content = "Bağlan", IsDefault = true, Padding = new Thickness(18, 5, 18, 5), Margin = new Thickness(8, 0, 0, 0) };
        var vazgec = new Button { Content = "Vazgeç", IsCancel = true, Padding = new Thickness(18, 5, 18, 5) };
        var p = new StackPanel { Margin = new Thickness(20), Width = 320 };
        p.Children.Add(new TextBlock { Text = sunucu, FontSize = 15, FontWeight = FontWeights.SemiBold });
        p.Children.Add(new TextBlock { Text = reddedildi ? "Sunucu bu kullanıcı adını ya da parolayı kabul etmedi." : "Bu sunucu oturum açmayı istiyor.", Opacity = .75, TextWrapping = TextWrapping.Wrap, Margin = new Thickness(0, 4, 0, 12) });
        p.Children.Add(new TextBlock { Text = "Kullanıcı adı", FontSize = 12, Opacity = .7, Margin = new Thickness(0, 0, 0, 3) });
        p.Children.Add(ad);
        p.Children.Add(new TextBlock { Text = "Parola", FontSize = 12, Opacity = .7, Margin = new Thickness(0, 10, 0, 3) });
        p.Children.Add(parola);
        p.Children.Add(hatirla);
        p.Children.Add(new StackPanel { Orientation = Orientation.Horizontal, HorizontalAlignment = HorizontalAlignment.Right, Margin = new Thickness(0, 16, 0, 0), Children = { vazgec, tamam } });
        var w = new Window { Title = "FTP oturumu", SizeToContent = SizeToContent.WidthAndHeight, ShowInTaskbar = false, ResizeMode = ResizeMode.NoResize, WindowStartupLocation = WindowStartupLocation.CenterOwner, Owner = sahip, Content = p };
        Ayarlar.Koyu(w);
        bool ok = false;
        tamam.Click += (_, _) => { ok = true; w.Close(); };
        w.Loaded += (_, _) => { if (ad.Text == "") ad.Focus(); else parola.Focus(); };
        w.ShowDialog();
        if (!ok) return null;
        string kim = ad.Text.Trim(), yeniKok = $"{sema}://{(kim == "" ? "" : Uri.EscapeDataString(kim) + "@")}{sunucu}";
        if (kim == "") { lock (kimlikler) kimlikler.Remove(yeniKok); return yeniKok; } // adsız oturumu yeniden dene
        lock (kimlikler) kimlikler[yeniKok] = new NetworkCredential(kim, parola.Password);
        Kaydet(yeniKok, hatirla.IsChecked == true ? parola.Password : null);
        return yeniKok;
    }

    // ---------- istekler (hepsi bekletir: arka planda çağrılır)
#pragma warning disable SYSLIB0014 // FtpWebRequest: .NET'in hazır FTP istemcisi
    static FtpWebRequest Istek(string url, string yontem, bool klasor = false)
    {
        var (kok, yol) = Ayir(url);
        var kimlik = Kimlik(kok) ?? throw new GirisGerek(false);
        string yetki = kok[(kok.IndexOf("://") + 3)..];
        string adres = "ftp://" + yetki[(yetki.LastIndexOf('@') + 1)..] + string.Join("/", yol.Split('/').Select(Uri.EscapeDataString)) + (klasor ? "/" : "");
        var r = (FtpWebRequest)WebRequest.Create(adres);
        r.Method = yontem;
        r.Credentials = kimlik;
        r.EnableSsl = kok.StartsWith("ftps", StringComparison.OrdinalIgnoreCase);
        (r.UseBinary, r.UsePassive, r.KeepAlive, r.Proxy, r.Timeout, r.ReadWriteTimeout) = (true, true, true, null, 20000, 60000);
        return r;
    }
#pragma warning restore SYSLIB0014

    static T Dene<T>(Func<T> is_)
    {
        try { return is_(); }
        catch (WebException h)
        {
            var y = h.Response as FtpWebResponse;
            bool giris = y?.StatusCode == FtpStatusCode.NotLoggedIn;
            string ileti = y?.StatusDescription?.Trim() is { Length: > 0 } s ? s : $"Sunucuya bağlanılamadı ({h.Message.TrimEnd('.')})";
            y?.Dispose();
            if (giris) throw new GirisGerek(true);
            throw new IOException(ileti);
        }
    }

    public static List<Girdi> Listele(string url) => Dene(() =>
    {
        using var y = (FtpWebResponse)Istek(url, WebRequestMethods.Ftp.ListDirectoryDetails, true).GetResponse();
        using var okur = new StreamReader(y.GetResponseStream(), Encoding.UTF8);
        var satirlar = new List<string>();
        while (okur.ReadLine() is { } s) satirlar.Add(s);
        return Coz(satirlar, DateTime.Now);
    });

    public static void Indir(string url, string hedef, CancellationToken iptal) => Dene(() =>
    {
        bool tamam = false;
        try
        {
            using var y = (FtpWebResponse)Istek(url, WebRequestMethods.Ftp.DownloadFile).GetResponse();
            using var kaynak = y.GetResponseStream();
            using var dosya = new FileStream(hedef, FileMode.Create);
            var t = new byte[81920];
            for (int n; (n = kaynak.Read(t, 0, t.Length)) > 0;) { iptal.ThrowIfCancellationRequested(); dosya.Write(t, 0, n); }
            tamam = true;
        }
        finally { if (!tamam) try { File.Delete(hedef); } catch { } } // yarım dosya kalmasın
        return 0;
    });

    public static void Yukle(string yerel, string url, CancellationToken iptal) => Dene(() =>
    {
        var r = Istek(url, WebRequestMethods.Ftp.UploadFile);
        using (var kaynak = new FileStream(yerel, FileMode.Open, FileAccess.Read, FileShare.ReadWrite))
        using (var hedef = r.GetRequestStream())
        {
            var t = new byte[81920];
            for (int n; (n = kaynak.Read(t, 0, t.Length)) > 0;) { iptal.ThrowIfCancellationRequested(); hedef.Write(t, 0, n); }
        }
        using var y = (FtpWebResponse)r.GetResponse();
        return 0;
    });

    static void Komut(string url, string yontem, string? yeniAd = null) => Dene(() =>
    {
        var r = Istek(url, yontem);
        if (yeniAd != null) r.RenameTo = yeniAd;
        using var y = (FtpWebResponse)r.GetResponse();
        return 0;
    });

    public static void KlasorYap(string url) => Komut(url, WebRequestMethods.Ftp.MakeDirectory);
    public static void Adlandir(string url, string yeniAd) => Komut(url, WebRequestMethods.Ftp.Rename, yeniAd);

    /// Aynı sunucuda başka klasöre taşır: yeni yol, kaynağın klasörüne göre ("../") verilir.
    public static void Tasi(string url, string hedefKlasor)
    {
        int derinlik = Ayir(url).Yol.Count(c => c == '/') - 1;
        Komut(url, WebRequestMethods.Ftp.Rename, string.Concat(Enumerable.Repeat("../", derinlik)) + (Ayir(hedefKlasor).Yol + "/" + Ad(url)).TrimStart('/'));
    }

    /// Dosyayı ya da klasörü içindekilerle indirir; bildir her dosyanın adını alır.
    public static void IndirHepsi(string url, Girdi g, string hedef, CancellationToken iptal, Action<string> bildir)
    {
        iptal.ThrowIfCancellationRequested();
        if (g.Bag) // bağlantı dosyayı da klasörü de gösterebilir: önce dosya gibi dene
        {
            try { bildir(g.Ad); Indir(url, hedef, iptal); return; }
            catch (IOException) when (!iptal.IsCancellationRequested) { }
        }
        else if (!g.Klasor) { bildir(g.Ad); Indir(url, hedef, iptal); return; }
        Directory.CreateDirectory(hedef);
        foreach (var c in Listele(url)) IndirHepsi(Birlestir(url, c.Ad), c, Path.Combine(hedef, YerelAd(c.Ad)), iptal, bildir);
    }

    public static void YukleHepsi(string yerel, string url, CancellationToken iptal, Action<string> bildir)
    {
        iptal.ThrowIfCancellationRequested();
        if (File.Exists(yerel)) { bildir(Path.GetFileName(yerel)); Yukle(yerel, url, iptal); return; }
        try { KlasorYap(url); } catch (IOException) { } // klasör zaten varsa içine yüklenir; gerçek bir engel varsa ilk dosyada görünür
        foreach (var f in Directory.EnumerateFileSystemEntries(yerel)) YukleHepsi(f, Birlestir(url, Path.GetFileName(f)), iptal, bildir);
    }

    public static void SilHepsi(string url, Girdi g, CancellationToken iptal)
    {
        iptal.ThrowIfCancellationRequested();
        bool klasor = g.Klasor && !g.Bag; // bağlantı dosya gibi silinir: gösterdiği klasörün içine dokunulmaz
        if (klasor) foreach (var c in Listele(url)) SilHepsi(Birlestir(url, c.Ad), c, iptal);
        Komut(url, klasor ? WebRequestMethods.Ftp.RemoveDirectory : WebRequestMethods.Ftp.DeleteFile);
    }

    /// Adreslerin tür bilgisi (klasör mü, bağlantı mı): her üst klasör bir kez listelenir.
    public static Dictionary<string, Girdi> Bilgi(IEnumerable<string> urller)
    {
        var d = new Dictionary<string, Girdi>();
        foreach (var grup in urller.GroupBy(Ust))
        {
            var liste = Listele(grup.Key);
            foreach (var u in grup) if (liste.FirstOrDefault(g => g.Ad == Ad(u)) is { } g) d[u] = g;
        }
        return d;
    }

    // ---------- LIST çıktısı
    static readonly string[] aylar = { "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec" };
    const string UnixBas = @"^([\-dlbcps])[\-a-zA-Z]{9}\S?\s+\d+\s+(?:\S+\s+){0,3}?(\d+)\s+";
    static readonly Regex unix = new(UnixBas + @"([A-Za-z]{3})\s+(\d{1,2})\s+(\d{4}|\d{1,2}:\d{2})\s(.+)$", RegexOptions.Compiled);
    static readonly Regex unixIso = new(UnixBas + @"(\d{4})-(\d{2})-(\d{2})\s+(\d{2}):(\d{2})(?::\d{2})?\s(.+)$", RegexOptions.Compiled);
    static readonly Regex dos = new(@"^(\d{2})-(\d{2})-(\d{2,4})\s+(\d{1,2}):(\d{2})\s*([AaPp][Mm])?\s+(<DIR>|\d+)\s+(.+)$", RegexOptions.Compiled);

    /// Sunucunun LIST satırlarını çözer: Unix biçimi (ay adıyla ya da yıl-ay-gün tarihle) ve Windows (IIS) biçimi.
    /// Hiçbir satır tanınmazsa satırlar ad sayılır.
    public static List<Girdi> Coz(IEnumerable<string> satirlar, DateTime simdi)
    {
        var l = new List<Girdi>();
        var taninmayan = new List<string>();
        foreach (var ham in satirlar)
        {
            string s = ham.TrimEnd('\r', '\n');
            if (s.Trim() == "" || s.StartsWith("total ", StringComparison.OrdinalIgnoreCase)) continue;
            string ad; bool klasor, bag = false; long boyut; DateTime tarih = default;
            try
            {
                if (unix.Match(s) is { Success: true } u)
                {
                    int ay = Array.IndexOf(aylar, u.Groups[3].Value.ToLowerInvariant()) + 1, gun = int.Parse(u.Groups[4].Value);
                    if (ay > 0)
                    {
                        string yz = u.Groups[5].Value;
                        if (yz.Contains(':'))
                        {
                            var p = yz.Split(':');
                            tarih = new DateTime(simdi.Year, ay, Math.Min(gun, DateTime.DaysInMonth(simdi.Year, ay)), int.Parse(p[0]), int.Parse(p[1]), 0);
                            if (tarih > simdi.AddDays(1)) tarih = tarih.AddYears(-1); // yıl yazılmamışsa: son bir yıl içindeki tarih
                        }
                        else tarih = new DateTime(int.Parse(yz), ay, gun);
                    }
                    (ad, boyut, klasor, bag) = (u.Groups[6].Value, long.Parse(u.Groups[2].Value), u.Groups[1].Value == "d", u.Groups[1].Value == "l");
                }
                else if (unixIso.Match(s) is { Success: true } i)
                {
                    tarih = new DateTime(int.Parse(i.Groups[3].Value), int.Parse(i.Groups[4].Value), int.Parse(i.Groups[5].Value), int.Parse(i.Groups[6].Value), int.Parse(i.Groups[7].Value), 0);
                    (ad, boyut, klasor, bag) = (i.Groups[8].Value, long.Parse(i.Groups[2].Value), i.Groups[1].Value == "d", i.Groups[1].Value == "l");
                }
                else if (dos.Match(s) is { Success: true } d)
                {
                    int yil = int.Parse(d.Groups[3].Value), saat = int.Parse(d.Groups[4].Value) % 12 + (d.Groups[6].Value.StartsWith("P", StringComparison.OrdinalIgnoreCase) ? 12 : 0);
                    if (!d.Groups[6].Success) saat = int.Parse(d.Groups[4].Value);
                    if (yil < 100) yil += yil >= 70 ? 1900 : 2000;
                    tarih = new DateTime(yil, int.Parse(d.Groups[1].Value), int.Parse(d.Groups[2].Value), saat, int.Parse(d.Groups[5].Value), 0);
                    klasor = d.Groups[7].Value == "<DIR>";
                    (ad, boyut) = (d.Groups[8].Value, klasor ? -1 : long.Parse(d.Groups[7].Value));
                }
                else { taninmayan.Add(s.Trim()); continue; }
            }
            catch (Exception h) when (h is FormatException or ArgumentOutOfRangeException or OverflowException) { taninmayan.Add(s.Trim()); continue; }
            if (bag && ad.IndexOf(" -> ", StringComparison.Ordinal) is > 0 and var ok) ad = ad[..ok];
            if (ad is "." or "..") continue;
            l.Add(new Girdi(ad, klasor, boyut, tarih, bag));
        }
        if (l.Count == 0) l.AddRange(taninmayan.Select(a => new Girdi(a, false, -1, default)));
        return l;
    }

    /// Uçtan uca sınama (tanı): verilen sunucuda geçici bir klasör açar; yükler, listeler, yeniden adlandırır, taşır,
    /// indirir, karşılaştırır ve siler. Sonucu satır satır döndürür; son satır GEÇTİ ya da KALDI.
    public static List<string> Sina(string kokUrl)
    {
        var cikti = new List<string>();
        string gecici = Path.Combine(Path.GetTempPath(), "wbd-ftp-sinama-" + Environment.ProcessId), uzak = Birlestir(Duzelt(kokUrl), "wbd sınama " + Environment.ProcessId);
        bool Adim(string ad, Func<bool> is_)
        {
            bool ok;
            try { ok = is_(); } catch (Exception h) { cikti.Add($"KALDI  {ad}: {h.GetType().Name} {h.Message}"); return false; }
            cikti.Add((ok ? "tamam  " : "KALDI  ") + ad);
            return ok;
        }
        try
        {
            Directory.CreateDirectory(Path.Combine(gecici, "kaynak", "alt klasör"));
            byte[] veri = new byte[300_000];
            new Random(7).NextBytes(veri);
            File.WriteAllBytes(Path.Combine(gecici, "kaynak", "büyük dosya.bin"), veri);
            File.WriteAllText(Path.Combine(gecici, "kaynak", "alt klasör", "çğş #1.txt"), "merhaba");
            var yok = CancellationToken.None;
            bool hepsi = Adim("klasör oluştur", () => { KlasorYap(uzak); return true; })
                & Adim("klasörü içiyle yükle", () => { YukleHepsi(Path.Combine(gecici, "kaynak"), Birlestir(uzak, "kaynak"), yok, _ => { }); return true; })
                & Adim("listele (ad, tür, boyut)", () => Listele(Birlestir(uzak, "kaynak")) is var l && l.Any(g => g.Ad == "büyük dosya.bin" && !g.Klasor && g.Boyut == veri.Length) && l.Any(g => g.Ad == "alt klasör" && g.Klasor))
                & Adim("yeniden adlandır", () => { Adlandir(Birlestir(uzak, "kaynak/büyük dosya.bin"), "yeni ad.bin"); return Listele(Birlestir(uzak, "kaynak")).Any(g => g.Ad == "yeni ad.bin"); })
                & Adim("başka klasöre taşı", () => { Tasi(Birlestir(uzak, "kaynak/yeni ad.bin"), Birlestir(uzak, "kaynak/alt klasör")); return Listele(Birlestir(uzak, "kaynak/alt klasör")).Count == 2; })
                & Adim("klasörü içiyle indir", () => { IndirHepsi(Birlestir(uzak, "kaynak"), new Girdi("kaynak", true, -1, default), Path.Combine(gecici, "inen"), yok, _ => { }); return true; })
                & Adim("inen dosyalar aynı", () => File.ReadAllBytes(Path.Combine(gecici, "inen", "alt klasör", "yeni ad.bin")).AsSpan().SequenceEqual(veri) && File.ReadAllText(Path.Combine(gecici, "inen", "alt klasör", "çğş #1.txt")) == "merhaba")
                & Adim("tür bilgisi", () => Bilgi(new[] { Birlestir(uzak, "kaynak") })[Birlestir(uzak, "kaynak")].Klasor);
            hepsi &= Adim("içiyle sil", () => { SilHepsi(uzak, new Girdi("", true, -1, default), yok); return !Listele(Duzelt(kokUrl)).Any(g => g.Ad == Ad(uzak)); });
            cikti.Add(hepsi ? "GEÇTİ" : "KALDI");
        }
        catch (Exception h) { cikti.Add("KALDI  " + h.Message); }
        finally { try { Directory.Delete(gecici, true); } catch { } }
        return cikti;
    }
}
