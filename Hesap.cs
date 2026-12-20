using System.Globalization;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;

namespace WinBarDesktop;

/// Hesap makinesi: ifade yazılır, sonuç yazarken canlı görünür. Klavyeyle de kullanılır.
public partial class Hesap : Window
{
    public const string Yol = Kisayol.On + "hesap"; // başlatıcıda ve barda bu yolla açılır
    public record Kayit(string Ifade, string Sonuc);
    static readonly CultureInfo Tr = new("tr-TR");
    static Hesap? acik;
    readonly List<Kayit> gecmis = new();
    static string GecmisDosya => System.IO.Path.Combine(Sistem.Klasor, "hesap-gecmis.txt");

    void GecmisCiz(bool kaydet = true)
    {
        Gecmis.ItemsSource = gecmis.ToList();
        GecmisBos.Visibility = gecmis.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
        if (kaydet) try { System.IO.File.WriteAllLines(GecmisDosya, gecmis.Select(k => k.Ifade + "\t" + k.Sonuc)); } catch { }
    }

    void GecmisTemizle(object s, RoutedEventArgs e) { gecmis.Clear(); GecmisCiz(); }
    string ifade = "";

    public static void Ac()
    {
        if (acik == null) { acik = new Hesap(); acik.Closed += (_, _) => acik = null; acik.Show(); }
        acik.Activate();
    }

    /// Tanıtım görüntüsü: örnek ifade ve geçmişle açar (dosyaya yazmaz).
    public static void TanitimAc()
    {
        Ac();
        acik!.gecmis.Clear();
        acik.gecmis.AddRange(new Kayit[] { new("1.250×18%", "225"), new("√144+2^5", "44"), new("(36+48)÷7", "12"), new("2×π", "6,28318530718") });
        acik.GecmisCiz(false);
        acik.ifade = "128×12+64";
        acik.Ciz();
    }

    Hesap()
    {
        InitializeComponent();
        try { gecmis.AddRange(System.IO.File.ReadAllLines(GecmisDosya).Select(x => x.Split('\t')).Where(p => p.Length == 2).Select(p => new Kayit(p[0], p[1]))); } catch { }
        GecmisCiz(false);
        Ciz();
    }

    // ---------------- Hesaplama (arayüzden bağımsız)

    /// İfadeyi hesaplar; geçersizse ya da tanımsızsa (sıfıra bölme, taşma) null.
    /// + − × ÷ ^ √ % ve parantez; ondalık ayraç virgül ya da nokta. "200+10%" = 220 (yüzde, soldaki sayının yüzdesi).
    public static decimal? Hesapla(string s)
    {
        try
        {
            var h = new Cozucu(s.Replace(" ", "").Replace('*', '×').Replace('/', '÷').Replace('-', '−').Replace('.', ','));
            decimal d = h.Toplam();
            return h.Bitti ? d : null;
        }
        catch { return null; }
    }

    public static string Bicimle(decimal d) => d.ToString("#,##0.############", Tr);

    sealed class Cozucu(string s)
    {
        int i;
        bool yuzde; // son okunan terim "%" ile mi bitti
        public bool Bitti => i == s.Length;
        char Bak => i < s.Length ? s[i] : '\0';

        public decimal Toplam()
        {
            decimal a = Carpim();
            while (Bak is '+' or '−')
            {
                char o = s[i++];
                yuzde = false;
                decimal b = Carpim();
                if (yuzde) b *= a; // 200+10% → 200 + 200×0,10
                a = o == '+' ? a + b : a - b;
            }
            return a;
        }

        decimal Carpim()
        {
            decimal a = Us();
            while (Bak is '×' or '÷')
            {
                char o = s[i++];
                decimal b = Us();
                a = o == '×' ? a * b : a / b; // sıfıra bölme fırlatır → null
                yuzde = false;
            }
            return a;
        }

        decimal Us()
        {
            decimal a = Tekli();
            if (Bak != '^') return a;
            i++;
            yuzde = false;
            return (decimal)Math.Pow((double)a, (double)Us());
        }

        decimal Tekli()
        {
            if (Bak == '−') { i++; return -Tekli(); }
            if (Bak == '√')
            {
                i++;
                decimal k = Tekli();
                if (k < 0) throw new ArithmeticException();
                return (decimal)Math.Sqrt((double)k);
            }
            decimal a;
            if (Bak == 'π') { i++; a = 3.1415926535897932384626433833m; }
            else if (Bak == '(')
            {
                i++;
                a = Toplam();
                if (Bak != ')') throw new FormatException();
                i++;
                yuzde = false;
            }
            else
            {
                int b = i;
                while (char.IsDigit(Bak) || Bak == ',') i++;
                a = decimal.Parse(s[b..i], NumberStyles.AllowDecimalPoint, Tr); // boşsa fırlatır
            }
            while (Bak == '%') { i++; a /= 100; yuzde = true; }
            return a;
        }
    }

    // ---------------- Arayüz

    void Ciz()
    {
        Ifade.Text = ifade;
        var d = Hesapla(ifade);
        Sonuc.Text = ifade == "" ? "0" : d is { } x ? Bicimle(x) : "\u2026";
        Sonuc.Opacity = d == null && ifade != "" ? .45 : 1;
    }

    void Ekle(string t) { ifade += t; Ciz(); }

    void Islem(string ne)
    {
        switch (ne)
        {
            case "sil": if (ifade != "") ifade = ifade[..^1]; break;
            case "temizle": ifade = ""; break;
            case "isaret": ifade = ifade.StartsWith('−') ? ifade[1..] : "−" + ifade; break;
            case "esit":
                if (Hesapla(ifade) is not { } d) return;
                string sonuc = Bicimle(d);
                if (sonuc != ifade) gecmis.Insert(0, new Kayit(ifade, sonuc));
                if (gecmis.Count > 50) gecmis.RemoveAt(50);
                GecmisCiz();
                ifade = sonuc.Replace(".", ""); // binlik ayraçsız: yeniden yazılabilir olsun
                break;
        }
        Ciz();
    }

    void TusTikla(object s, RoutedEventArgs e)
    {
        if (e.OriginalSource is not Button b) return;
        string t = b.Tag as string ?? (string)b.Content;
        if (t is "sil" or "temizle" or "isaret" or "esit") Islem(t); else Ekle(t);
    }

    void Yazi(object s, TextCompositionEventArgs e)
    {
        foreach (char c in e.Text)
        {
            if (c == '=') Islem("esit");
            else if (c is 'p' or 'P') Ekle("π");
            else if (char.IsDigit(c) || "+()%^,.".Contains(c)) Ekle(c == '.' ? "," : c.ToString());
            else if (c == '*') Ekle("×");
            else if (c == '/') Ekle("÷");
            else if (c == '-') Ekle("−");
        }
        e.Handled = true;
    }

    void Tus(object s, KeyEventArgs e)
    {
        if (e.Key is Key.Enter) Islem("esit");
        else if (e.Key == Key.Back) Islem("sil");
        else if (e.Key == Key.Delete) Islem("temizle");
        else if (e.Key == Key.Escape) { if (ifade == "") Close(); else Islem("temizle"); }
        else if (e.Key == Key.C && Keyboard.Modifiers == ModifierKeys.Control) { try { Clipboard.SetText(Sonuc.Text); } catch { } }
        else return;
        e.Handled = true;
    }

    void GecmisSec(object s, RoutedEventArgs e)
    {
        ifade += ((Kayit)((FrameworkElement)s).DataContext).Sonuc.Replace(".", "");
        e.Handled = true; // tuş takımının tıklama işleyicisine gitmesin
        Ciz();
    }

    void GecmisTikla(object s, RoutedEventArgs e)
    {
        GecmisPanel.Visibility = GecmisPanel.Visibility == Visibility.Visible ? Visibility.Collapsed : Visibility.Visible;
        e.Handled = true;
    }

    void KapatTikla(object s, RoutedEventArgs e) => Close();
    void Tasi(object s, MouseButtonEventArgs e) => DragMove();

    /// Başlatıcı ve bar için simge: turuncu kare, ekran çubuğu ve tuşlar.
    public static readonly ImageSource Simge = SimgeCiz();

    static ImageSource SimgeCiz()
    {
        var g = new DrawingGroup();
        void Kutu(double x, double y, double w, double h, double r, Brush f) => g.Children.Add(new GeometryDrawing(f, null, new RectangleGeometry(new Rect(x, y, w, h), r, r)));
        Kutu(4, 4, 88, 88, 22, new LinearGradientBrush(Color.FromRgb(0xFF, 0xA0, 0x2E), Color.FromRgb(0xF2, 0x5C, 0x05), 90));
        Kutu(18, 16, 60, 18, 6, Brushes.White);
        for (int n = 0; n < 6; n++) Kutu(18 + n % 3 * 22, 44 + n / 3 * 20, 16, 14, 5, new SolidColorBrush(Color.FromArgb(n == 5 ? (byte)255 : (byte)0xB0, 255, 255, 255)));
        var d = new DrawingImage(g);
        d.Freeze();
        return d;
    }
}
