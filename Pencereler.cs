using System.Globalization;
using System.IO;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Shapes;
using Windows.Devices.Bluetooth;
using Windows.Devices.Enumeration;
using Windows.Devices.Radios;
using Windows.Devices.WiFi;
using Path = System.Windows.Shapes.Path;

namespace WinBarDesktop;

static class Bicim
{
    public static readonly CultureInfo Tr = new("tr-TR");
    public static string Derece(double d) => Math.Round(d) + 0.0 + "°"; // +0.0: "-0°" yazmasın
    public static string Sure(TimeSpan t) => $"{(int)t.TotalMinutes}:{t.Seconds:00}";
    public static string Oynat => Medya.Caliyor ? "\uE769" : "\uE768";
}

// Arka plan bulanıklığı yok: Windows 11 bulanıklığı pencere bölgesiyle kırpmıyor, büyük yuvarlak köşelerin dışına taşıyor.
// Düz saydam cam, köşeleri pürüzsüz çizdiriyor.
/// Panellerin zemin rengi ve saydamlığı; exe yanındaki tema.txt'de saklanır.
static class Tema
{
    public static readonly string[] Renkler = { "#0C0C0E", "#241F1F", "#3A3A3F", "#14233F", "#4A2A12", "#2E1A47", "#143A2A", "#4A1A33" };
    public static string Renk = Renkler[0];
    public static double Saydamlik = .6; // 0 = opak
    public static int Bar; // 0 cam, 1 tam şeffaf, 2 bulanık cam
    public static int Konum; // barın yeri: 0 alt, 1 üst, 2 sol, 3 sağ
    public static int Gosterge; // bardaki halka: 0 pil, 1 RAM, 2 işlemci, 3 gizli
    public static int SaatStil; // 0 ince, 1 kalın, 2 gizli, 3 saniyeli, 4 analog, 5 dikey, 6 halka (3+ saniyeyi de gösterir)
    public static int SaatBoyut = 1; // 0 küçük, 1 orta, 2 büyük
    public static bool HavaDar; // hava kartı daraltılmış
    public static event Action? Degisti;
    static string Dosya => System.IO.Path.Combine(Sistem.Klasor, "tema.txt");

    public static void Yukle()
    {
        Gosterge = Sistem.Pil(out _) < 0 ? 1 : 0; // pili olmayan bilgisayarda varsayılan RAM
        try
        {
            var p = File.ReadAllText(Dosya).Split(';');
            ColorConverter.ConvertFromString(p[0]); // bozuksa at, varsayılan kalsın
            double s = double.Parse(p[1], CultureInfo.InvariantCulture);
            (Renk, Saydamlik) = (p[0], Math.Clamp(s, .1, .9));
            if (p.Length > 2) Bar = Math.Clamp(int.Parse(p[2]), 0, 2);
            if (p.Length > 3) Konum = Math.Clamp(int.Parse(p[3]), 0, 3);
            if (p.Length > 4) Gosterge = Math.Clamp(int.Parse(p[4]), 0, 3);
            if (p.Length > 7) (SaatStil, SaatBoyut, HavaDar) = (Math.Clamp(int.Parse(p[5]), 0, 6), Math.Clamp(int.Parse(p[6]), 0, 2), p[7] == "1");
        }
        catch { }
        Uygula(false);
    }

    /// Tema renginin beyaza yakın açık tonu (saat gibi zeminsiz öğeler için).
    public static Color Acik(byte alfa)
    {
        var c = (Color)ColorConverter.ConvertFromString(Renk);
        byte K(byte x) => (byte)(x + (255 - x) * .78);
        return Color.FromArgb(alfa, K(c.R), K(c.G), K(c.B));
    }

    public static void Uygula(bool kaydet = true)
    {
        var c = (Color)ColorConverter.ConvertFromString(Renk);
        int a = (int)(255 * (1 - Saydamlik));
        // Kaynağa konan fırça donuyor; rengini değiştirmek yerine yenisini koy (DynamicResource izler).
        Application.Current.Resources["Zemin"] = new SolidColorBrush(Color.FromArgb((byte)a, c.R, c.G, c.B));
        // başlatıcı ve denetim: üstünde yazı var; bulanıklık olmadığı için arkadaki yazı karışmasın diye neredeyse opak
        Application.Current.Resources["ZeminKoyu"] = new SolidColorBrush(Color.FromArgb((byte)Math.Min(255, 205 + a / 3), c.R, c.G, c.B));
        Application.Current.Resources["BarZemin"] = Bar == 1 ? Brushes.Transparent : Application.Current.Resources["Zemin"];
        Application.Current.Resources["BarKenar"] = Bar == 1 ? Brushes.Transparent : new SolidColorBrush(Color.FromArgb(0x3A, 255, 255, 255)); // ince çizgi
        Degisti?.Invoke();
        if (kaydet) try { File.WriteAllText(Dosya, string.Create(CultureInfo.InvariantCulture, $"{Renk};{Saydamlik:0.00};{Bar};{Konum};{Gosterge};{SaatStil};{SaatBoyut};{(HavaDar ? 1 : 0)}")); } catch { }
    }
}

public partial class Saat : Window
{
    public Saat()
    {
        InitializeComponent();
        SourceInitialized += (_, _) => Sistem.Arac(this, true);
        Loaded += (_, _) => gomulu = Sistem.Gom(this);
        SizeChanged += (_, _) => { Left = (SystemParameters.PrimaryScreenWidth - ActualWidth) / 2; Top = 120; };
        Tema.Degisti += () => { eski = ""; if (IsLoaded) Guncelle(); }; // rakamları yeni renkle yeniden çiz
    }

    public void Guncelle()
    {
        if (gomulu) Sistem.Alta(this); else gomulu = Sistem.Gom(this); // tıklanınca öne çıkarsa geri it
        Kok.Visibility = Tema.SaatStil == 2 ? Visibility.Hidden : Visibility.Visible;
        var an = DateTime.Now;
        var t = an.ToString(Tema.SaatStil >= 3 ? "HH:mm:ss" : "HH:mm");
        if (t == eski) return; // geri kalanı yalnız dakika (saniyeli tasarımlarda saniye) ya da tema değişince
        eski = t;
        double k = new[] { 1.05, 1.6, 2.15 }[Tema.SaatBoyut];
        Rakamlar.LayoutTransform = new ScaleTransform(k, k);
        Tarih.FontSize = 15 * k;
        Tarih.Text = DateTime.Now.ToString("dddd, d MMMM", Bicim.Tr);
        Tarih.Foreground = new SolidColorBrush(Tema.Acik(0xF0));
        Rakamlar.Children.Clear();
        Rakamlar.Children.Add(Cizim(Tema.SaatStil, an));
    }

    /// Seçili tasarımın çizimi. 0/1 çizgi rakamlar, 3 aynısı + küçük saniye, 4 analog, 5 dikey + saniye çubuğu, 6 saniye halkası.
    public static FrameworkElement Cizim(int stil, DateTime an)
    {
        if (stil == 4) return Analog(an);
        if (stil == 5) return Dikey(an);
        if (stil == 6) return HalkaSaat(an);
        var p = new StackPanel { Orientation = Orientation.Horizontal };
        foreach (char c in an.ToString("HH:mm")) p.Children.Add(c == ':' ? Nokta() : Rakam(c - '0'));
        if (stil == 3)
        {
            var sn = new StackPanel { Orientation = Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Bottom, Margin = new Thickness(4, 0, 0, 0), LayoutTransform = new ScaleTransform(.42, .42), Opacity = .8 };
            foreach (char c in an.ToString("ss")) sn.Children.Add(Rakam(c - '0'));
            p.Children.Add(sn);
        }
        return p;
    }

    static readonly Brush Vurgu = new SolidColorBrush(Color.FromRgb(0xFF, 0x9F, 0x45));
    static Brush Soluk => new SolidColorBrush(Tema.Acik(0x40));

    static Line El(double aci, double r1, double r2, double kalinlik, Brush renk)
    {
        double a = aci * Math.PI / 180, sx = Math.Sin(a), cx = -Math.Cos(a);
        return new Line { X1 = 130 + sx * r1, Y1 = 130 + cx * r1, X2 = 130 + sx * r2, Y2 = 130 + cx * r2, Stroke = renk, StrokeThickness = kalinlik, StrokeStartLineCap = PenLineCap.Round, StrokeEndLineCap = PenLineCap.Round };
    }

    static Canvas Analog(DateTime an)
    {
        var c = new Canvas { Width = 260, Height = 260 };
        c.Children.Add(new Ellipse { Width = 260, Height = 260, Stroke = Soluk, StrokeThickness = 2, Fill = new SolidColorBrush(Tema.Acik(0x12)) });
        for (int i = 0; i < 12; i++) c.Children.Add(El(i * 30, i % 3 == 0 ? 104 : 112, 120, i % 3 == 0 ? 4 : 2, i % 3 == 0 ? Cam : Soluk));
        c.Children.Add(El((an.Hour % 12 + an.Minute / 60.0) * 30, 0, 62, 9, Cam));
        c.Children.Add(El((an.Minute + an.Second / 60.0) * 6, 0, 98, 5, Cam));
        c.Children.Add(El(an.Second * 6, -22, 108, 2, Vurgu));
        var g = new Ellipse { Width = 12, Height = 12, Fill = Vurgu };
        Canvas.SetLeft(g, 124); Canvas.SetTop(g, 124);
        c.Children.Add(g);
        return c;
    }

    static TextBlock Yazi(string m, double boyut, FontWeight agirlik, double saydam = 1) => new()
    {
        Text = m, FontSize = boyut, FontWeight = agirlik, Foreground = Cam, Opacity = saydam, HorizontalAlignment = HorizontalAlignment.Center,
        LineStackingStrategy = LineStackingStrategy.BlockLineHeight, LineHeight = boyut * .92,
    };

    // Saat üstte kalın, dakika altta ince; alttaki çubuk saniyeyle dolar.
    static StackPanel Dikey(DateTime an)
    {
        var p = new StackPanel();
        p.Children.Add(Yazi(an.ToString("HH"), 132, FontWeights.Bold));
        p.Children.Add(Yazi(an.ToString("mm"), 132, FontWeights.Light, .85));
        var cubuk = new Grid { Width = 150, Height = 5, Margin = new Thickness(0, 14, 0, 0) };
        cubuk.Children.Add(new Border { Background = Soluk, CornerRadius = new CornerRadius(2.5) });
        cubuk.Children.Add(new Border { Background = Vurgu, CornerRadius = new CornerRadius(2.5), HorizontalAlignment = HorizontalAlignment.Left, Width = 150 * an.Second / 59.0 });
        p.Children.Add(cubuk);
        return p;
    }

    // Ortada saat; çevredeki halka saniyeyle dolar.
    static Grid HalkaSaat(DateTime an)
    {
        var g = new Grid { Width = 280, Height = 280 };
        g.Children.Add(new Ellipse { Margin = new Thickness(5), Stroke = Soluk, StrokeThickness = 6 });
        if (an.Second > 0)
        {
            double a = an.Second * 6 * Math.PI / 180, r = 132;
            var sekil = new PathFigure { StartPoint = new Point(140, 140 - r) };
            sekil.Segments.Add(new ArcSegment(new Point(140 + r * Math.Sin(a), 140 - r * Math.Cos(a)), new Size(r, r), 0, an.Second > 30, SweepDirection.Clockwise, true));
            g.Children.Add(new Path { Data = new PathGeometry { Figures = { sekil } }, Stroke = Vurgu, StrokeThickness = 6, StrokeStartLineCap = PenLineCap.Round, StrokeEndLineCap = PenLineCap.Round });
        }
        var orta = new StackPanel { VerticalAlignment = VerticalAlignment.Center };
        orta.Children.Add(Yazi(an.ToString("HH:mm"), 76, FontWeights.Light));
        orta.Children.Add(Yazi(an.ToString("ss"), 26, FontWeights.Normal, .7));
        g.Children.Add(orta);
        return g;
    }

    string eski = "";
    bool gomulu;

    // İnce, yuvarlak uçlu cam rakamlar: 60x140 kutuda tek çizgi.
    static readonly string[] Cizgi =
    {
        "M30,5 C8,5 5,30 5,70 C5,110 8,135 30,135 C52,135 55,110 55,70 C55,30 52,5 30,5 Z",
        "M14,24 L34,5 L34,135",
        "M6,36 C6,-5 56,-5 54,36 C53,60 6,108 6,135 L55,135",
        "M7,5 L53,5 L27,58 C60,58 60,135 28,135 C16,135 8,128 5,118",
        "M42,135 L42,5 L5,100 L56,100",
        "M52,5 L13,5 L8,62 C20,50 56,52 55,92 C55,140 12,142 5,118",
        "M40,5 C20,30 5,60 5,95 C5,148 55,148 55,95 C55,50 8,52 6,90",
        "M5,5 L55,5 L22,135",
        "M30,62 C0,62 2,5 30,5 C58,5 60,62 30,62 C-2,62 -2,135 30,135 C62,135 62,62 30,62 Z",
        "M20,135 C40,110 55,80 55,45 C55,-8 5,-8 5,45 C5,90 52,88 54,50",
    };
    // Cam rakamlar tema renginin açık tonuyla boyanır.
    static Brush Cam => new LinearGradientBrush(Tema.Acik(0xF4), Tema.Acik(0xB0), 90);

    static bool Kalin => Tema.SaatStil == 1;

    static Path Rakam(int i) => new()
    {
        Data = Geometry.Parse(Cizgi[i]), Width = 60, Height = 140, Margin = new Thickness(9, 0, 9, 0),
        Stroke = Cam, StrokeThickness = Kalin ? 14 : 7, StrokeLineJoin = PenLineJoin.Round,
        StrokeStartLineCap = PenLineCap.Round, StrokeEndLineCap = PenLineCap.Round,
    };

    static Canvas Nokta()
    {
        var c = new Canvas { Width = 30, Height = 140 };
        foreach (double y in new[] { 44.0, 92.0 })
        {
            double b = Kalin ? 17 : 11;
            var e = new Ellipse { Width = b, Height = b, Fill = Cam };
            Canvas.SetLeft(e, 15 - b / 2); Canvas.SetTop(e, y);
            c.Children.Add(e);
        }
        return c;
    }
}

public partial class HavaKarti : Window
{
    public HavaKarti()
    {
        InitializeComponent();
        SourceInitialized += (_, _) => { Sistem.Arac(this, true); };
        void Yer() => Left = SystemParameters.PrimaryScreenWidth - Width - (Tema.Konum == 3 ? 120 : 60); // solda masaüstü simgeleri var; bar sağdaysa ona yer aç
        Tema.Degisti += Yer;
        Tema.Degisti += DarUygula;
        Yer();
        DarUygula();
        Loaded += (_, _) => gomulu = Sistem.Gom(this);
    }

    public void Guncelle()
    {
        if (gomulu) Sistem.Alta(this); else gomulu = Sistem.Gom(this);
        int s = DateTime.Now.Hour;
        bool gece = s < 6 || s >= 19;
        Vakit.Text = s < 6 ? "Gece" : s < 11 ? "Sabah" : s < 17 ? "Öğle" : s < 22 ? "Akşam" : "Gece";
        Sehir.Text = HavaVeri.Sehir;
        if (!HavaVeri.Hazir) { Durum.Text = "Hava durumu alınıyor…"; return; }
        string iz = $"{HavaVeri.Kod}|{HavaVeri.Sicaklik}|{HavaVeri.Min}|{HavaVeri.Max}|{s}|{HavaVeri.Saatlik.FirstOrDefault().Saat}";
        if (iz == cizilen) return; // her saniye çağrılıyor; veri aynıysa dokunma
        cizilen = iz;
        Durum.Text = HavaVeri.Metin(HavaVeri.Kod);
        Derece.Text = Bicim.Derece(HavaVeri.Sicaklik);
        Aralik.Text = $"{Bicim.Derece(HavaVeri.Min)}–{Bicim.Derece(HavaVeri.Max)}";
        // açık gündüz: güneş; gece ya da yağış: mavi; bulut/sis: gri
        var (r1, r2) = HavaVeri.Kod >= 51 || gece ? ("#5AA2FF", "#1747B8") : HavaVeri.Kod >= 3 ? ("#D5DBE3", "#8F9BAA") : ("#FFE27A", "#FF9A1F");
        Kure.Fill = new RadialGradientBrush((Color)ColorConverter.ConvertFromString(r1), (Color)ColorConverter.ConvertFromString(r2))
            { GradientOrigin = new Point(.35, .3) };
        SahneKur(gece);
        Saatler.ItemsSource = HavaVeri.Saatlik.Select((x, i) => new { Ust = i == 0 ? "Şimdi" : x.Saat.ToString("00"), Alt = Bicim.Derece(x.Derece) });
    }
}

public partial class HavaKarti
{
    string sahne = "", cizilen = "";
    bool gomulu;
    readonly Tahmin tahmin = new();

    public void TanitimTahmin() => Tikla(this, null!);

    void Tikla(object s, MouseButtonEventArgs e)
    {
        if (tahmin.IsVisible) tahmin.Hide(); else tahmin.Ac_(Left - 10, Top);
    }

    public void Canli(bool ac) => Sahne.Visibility = ac && !Tema.HavaDar ? Visibility.Visible : Visibility.Collapsed;

    // Daraltılmış kart: yalnız üst satır (vakit, durum, derece).
    void DarUygula()
    {
        var g = Tema.HavaDar ? Visibility.Collapsed : Visibility.Visible;
        Kure.Visibility = Sahne.Visibility = Dalga.Visibility = Saatler.Visibility = AltSatir.Visibility = g;
        Height = Tema.HavaDar ? 84 : 270;
        Daralt.Content = Tema.HavaDar ? "\uE70D" : "\uE70E";
        Daralt.ToolTip = Tema.HavaDar ? "Genişlet" : "Daralt";
    }

    void DaraltTikla(object s, RoutedEventArgs e)
    {
        Tema.HavaDar = !Tema.HavaDar;
        Tema.Uygula();
    }

    // Sürekli dönen animasyon; 24 kare/sn yeter, işlemciyi yormaz.
    static void Dongu(UIElement e, DependencyProperty p, double a, double b, double sn, double gecikme = 0, bool gidipGel = false)
    {
        var an = new DoubleAnimation(a, b, TimeSpan.FromSeconds(sn))
            { RepeatBehavior = RepeatBehavior.Forever, AutoReverse = gidipGel, BeginTime = TimeSpan.FromSeconds(gecikme) };
        Timeline.SetDesiredFrameRate(an, 24);
        e.BeginAnimation(p, an);
    }

    T Ekle<T>(T e, double x, double y) where T : UIElement
    {
        Canvas.SetLeft(e, x); Canvas.SetTop(e, y);
        Sahne.Children.Add(e);
        return e;
    }

    Path Bulut(double x, double y, double olcek, byte alfa) => Ekle(new Path
    {
        Data = Geometry.Parse("M12,34 A12,12 0 0 1 16,11 A17,17 0 0 1 48,8 A13,13 0 0 1 64,34 Z"),
        Fill = new SolidColorBrush(Color.FromArgb(alfa, 255, 255, 255)),
        LayoutTransform = new ScaleTransform(olcek, olcek),
    }, x, y);

    /// Havaya göre sahne: güneş ışınları, yıldız, bulut, yağmur, kar, şimşek. Tür değişmedikçe yeniden kurmaz.
    void SahneKur(bool gece)
    {
        int k = HavaVeri.Kod;
        string tur = k >= 95 ? "firtina" : k is >= 71 and <= 77 or 85 or 86 ? "kar" : k >= 51 ? "yagmur" : k >= 2 ? "bulut" : gece ? "yildiz" : "gunes";
        if (tur == sahne) return;
        sahne = tur;
        Sahne.Children.Clear();
        Kure.RenderTransform = null;
        var r = new Random(7);
        switch (tur)
        {
            case "gunes":
                // Kürenin çevresinde dönen kesik ışın halkası + hafif nabız (küre merkezi 178,134)
                var halka = Ekle(new Ellipse
                {
                    Width = 116, Height = 116, Stroke = new SolidColorBrush(Color.FromArgb(0xC0, 0xFF, 0xD8, 0x6A)), StrokeThickness = 6,
                    StrokeDashArray = new DoubleCollection { .5, 2.6 }, StrokeDashCap = PenLineCap.Round,
                    RenderTransformOrigin = new Point(.5, .5), RenderTransform = new RotateTransform(),
                }, 120, 76);
                Dongu(halka, UIElement.OpacityProperty, .5, 1, 2.5, 0, true);
                var don = new DoubleAnimation(0, 360, TimeSpan.FromSeconds(40)) { RepeatBehavior = RepeatBehavior.Forever };
                Timeline.SetDesiredFrameRate(don, 24);
                halka.RenderTransform.BeginAnimation(RotateTransform.AngleProperty, don);
                break;
            case "yildiz":
                for (int i = 0; i < 14; i++)
                {
                    double b = 2 + r.NextDouble() * 2;
                    var y = Ekle(new Ellipse { Width = b, Height = b, Fill = Brushes.White }, 16 + r.NextDouble() * 215, 58 + r.NextDouble() * 80);
                    Dongu(y, UIElement.OpacityProperty, .15, 1, 1.2 + r.NextDouble() * 2, r.NextDouble() * 2, true);
                }
                break;
            case "bulut":
                Dongu(Bulut(96, 70, 1.25, 0xD0), Canvas.LeftProperty, 96, 126, 9, 0, true);
                Dongu(Bulut(30, 100, .8, 0x90), Canvas.LeftProperty, 30, 70, 13, 0, true);
                Dongu(Bulut(150, 118, .65, 0x70), Canvas.LeftProperty, 150, 120, 11, 0, true);
                break;
            case "yagmur":
            case "firtina":
                for (int i = 0; i < 18; i++)
                {
                    var d = Ekle(new Line
                    {
                        X2 = -4, Y2 = 11, Stroke = new SolidColorBrush(Color.FromArgb(0xD0, 0xA8, 0xD0, 0xFF)), StrokeThickness = 2,
                        StrokeStartLineCap = PenLineCap.Round, StrokeEndLineCap = PenLineCap.Round,
                    }, 112 + r.NextDouble() * 118, 96);
                    Dongu(d, Canvas.TopProperty, 96, 182, .65 + r.NextDouble() * .5, r.NextDouble() * 1.2);
                }
                Dongu(Bulut(104, 62, 1.5, 0xE0), Canvas.LeftProperty, 104, 114, 7, 0, true);
                if (tur == "firtina")
                {
                    // Şimşek: 5 saniyede bir çift çakma
                    var cak = Ekle(new Rectangle { Width = 250, Height = 270, Fill = Brushes.White, Opacity = 0 }, 0, 0);
                    var an = new DoubleAnimationUsingKeyFrames { Duration = TimeSpan.FromSeconds(5), RepeatBehavior = RepeatBehavior.Forever };
                    foreach (var (t, v) in new[] { (0.0, 0.0), (4.55, 0), (4.62, .55), (4.7, 0), (4.8, .35), (4.92, 0) })
                        an.KeyFrames.Add(new LinearDoubleKeyFrame(v, KeyTime.FromTimeSpan(TimeSpan.FromSeconds(t))));
                    cak.BeginAnimation(UIElement.OpacityProperty, an);
                }
                break;
            case "kar":
                for (int i = 0; i < 16; i++)
                {
                    double b = 3 + r.NextDouble() * 3, x = 100 + r.NextDouble() * 130;
                    var t = Ekle(new Ellipse { Width = b, Height = b, Fill = Brushes.White, Opacity = .9 }, x, 60);
                    Dongu(t, Canvas.TopProperty, 60, 184, 3 + r.NextDouble() * 2.5, r.NextDouble() * 4);
                    Dongu(t, Canvas.LeftProperty, x - 6, x + 6, 1.5 + r.NextDouble(), 0, true);
                }
                Dongu(Bulut(104, 58, 1.5, 0xE0), Canvas.LeftProperty, 104, 114, 8, 0, true);
                break;
        }
    }
}

public partial class Ada : Window
{
    public double GovdeYukseklik => Govde.ActualHeight;

    public Ada()
    {
        InitializeComponent();
        SourceInitialized += (_, _) => Sistem.Arac(this, true);
        Left = (SystemParameters.PrimaryScreenWidth - Width) / 2;
    }

    void Gir(object s, MouseEventArgs e) => Buyut(true);
    void Cik(object s, MouseEventArgs e) => Buyut(false);

    void Buyut(bool b)
    {
        var sure = TimeSpan.FromMilliseconds(260);
        DoubleAnimation A(double hedef) => new(hedef, sure) { EasingFunction = new CubicEase() };
        Govde.CornerRadius = new CornerRadius(b ? 26 : 13);
        Govde.BeginAnimation(WidthProperty, A(b ? 430 : 260));
        Govde.BeginAnimation(HeightProperty, A(b ? 150 : 26));
        Genis.BeginAnimation(OpacityProperty, A(b ? 1 : 0));
        Kisa.BeginAnimation(OpacityProperty, A(b ? 0 : 1));
        Genis.IsHitTestVisible = b;
    }

    void Komut(object s, RoutedEventArgs e) => Medya.Komut(int.Parse((string)((FrameworkElement)s).Tag));

    public void Guncelle()
    {
        // Pil ve saat burada yok: saat masaüstünde, pil barda. İnce bar yalnız bir şey çalarken görünür (App.Gorunurluk).
        KisaParca.Text = Medya.Sanatci == "" ? Medya.Baslik : $"{Medya.Baslik} \u2014 {Medya.Sanatci}";
        KisaIlerleme.Width = Medya.Sure > TimeSpan.Zero ? 260 * Math.Clamp(Medya.Konum.TotalSeconds / Medya.Sure.TotalSeconds, 0, 1) : 0;
        Zaman2.Text = DateTime.Now.ToString("HH:mm");
        Tarih.Text = DateTime.Now.ToString("ddd d MMM yyyy", Bicim.Tr);
        Hava.Text = HavaVeri.Hazir ? $"{HavaVeri.Sehir} · {Bicim.Derece(HavaVeri.Sicaklik)} {HavaVeri.Metin(HavaVeri.Kod)}" : "";
        Parca.Text = Medya.Var ? $"{Medya.Baslik} — {Medya.Sanatci}" : "Çalan bir şey yok";
        Oynat.Content = Bicim.Oynat;
    }
}

public partial class Rihtim : Window
{
    readonly Baslatici baslatici = new();
    readonly Denetim denetim = new();
    readonly Onizleme onizleme = new();
    readonly System.Windows.Threading.DispatcherTimer onZaman = new() { Interval = TimeSpan.FromMilliseconds(120) };
    FrameworkElement? onDugme; // fare hangi açık uygulamanın simgesinde
    DateTime onGiris;
    public bool PanelAcik => baslatici.IsVisible || denetim.IsVisible || onizleme.IsVisible || KlasorPencere.IsOpen;

    /// Tanıtım görüntüleri için panelleri açar: 0 hepsi kapalı, 1 başlatıcı (Gruplar), 2 denetim merkezi.
    public void TanitimAc(int n)
    {
        baslatici.Hide(); denetim.Hide();
        if (n == 1) { Baslat(this, null!); baslatici.SekmeGrup.IsChecked = true; }
        if (n == 2) DenetimAc(this, null!);
    }

    // Gösterge ipucu açıkken en çok tüketen beş uygulamayı listeler; kapanınca ölçüm durur.
    async void IpucuAcildi(object s, RoutedEventArgs e)
    {
        IpucuListe.ItemsSource = null;
        bool ilk = true;
        while (GostergeIpucu.IsOpen && Tema.Gosterge is 1 or 2)
        {
            bool islemci = Tema.Gosterge == 2;
            var l = await Task.Run(() => Sistem.EnCok(islemci));
            if (!GostergeIpucu.IsOpen) break;
            IpucuListe.ItemsSource = l.Count == 0 ? new[] { new { Ad = "Ölçülüyor\u2026", Deger = "" } }
                : l.Select(x => new { x.Ad, Deger = islemci ? $"%{x.Deger:0.0}" : x.Deger >= 1024 ? $"{x.Deger / 1024:0.0} GB" : $"{x.Deger:0} MB" }).ToArray();
            await Task.Delay(islemci && ilk ? 1000 : 2000); // işlemci yüzdesi iki ölçümün farkı: ilk sonuç bir saniye sonra
            ilk = false;
        }
    }

    // Sürükle-bırak: simgeyi başka bir simgenin üstüne bırakınca oraya taşınır; denetim merkezi kısayolu bara bırakılınca sabitlenir.
    Point suruBas;
    void SimgeBas(object s, MouseButtonEventArgs e) => suruBas = e.GetPosition(this);

    void SimgeSuruk(object s, MouseEventArgs e)
    {
        if (e.LeftButton != MouseButtonState.Pressed || (e.GetPosition(this) - suruBas).Length < 10) return;
        var b = (Button)s;
        onizleme.Gizle();
        DragDrop.DoDragDrop(b, new DataObject("uyg", b.DataContext), DragDropEffects.Move);
    }

    void SimgeBirak(object s, DragEventArgs e)
    {
        var hedef = (Uyg)((FrameworkElement)s).DataContext;
        if (e.Data.GetData("uyg") is Uyg k)
            if (Uygulamalar.KlasorMu(hedef) && !Uygulamalar.KlasorMu(k)) Uygulamalar.KlasoreEkle(k, hedef); // klasörün üstüne bırakılan içine girer
            else Uygulamalar.Tasi(k, hedef);
        e.Handled = true;
    }

    void BarBirak(object s, DragEventArgs e)
    {
        if (e.Data.GetData("uyg") is Uyg k && !Uygulamalar.Sabitli(k)) Uygulamalar.Tasi(k, null);
    }

    // Simgeye sağ tık: bara sabitle / sabitlemeyi kaldır, açıksa pencereyi kapat
    void SimgeMenu(object s, ContextMenuEventArgs e)
    {
        var b = (Button)s;
        var u = (Uyg)b.DataContext;
        onizleme.Gizle();
        b.ContextMenu!.Items.Clear();
        void Ekle(string baslik, Action is_)
        {
            var m = new MenuItem { Header = baslik };
            m.Click += (_, _) => is_();
            b.ContextMenu.Items.Add(m);
        }
        if (Uygulamalar.KlasorMu(u))
        {
            Ekle("Ad ver\u2026", () => { if (Ayarlar.Sor("Klasör adı", u.Ad) is { } ad) Uygulamalar.KlasorAd(u.Yol, ad); });
            Ekle("Klasörü dağıt", () => Uygulamalar.KlasordenCikar(u, null));
            return;
        }
        Ekle(Uygulamalar.Sabitli(u) ? "Sabitlemeyi kaldır" : "Bara sabitle", () => Uygulamalar.SabitDegistir(u));
        foreach (var k in sabit.Where(Uygulamalar.KlasorMu).ToList()) Ekle($"\u201C{k.Ad}\u201D klasörüne taşı", () => Uygulamalar.KlasoreEkle(u, k));
        Ekle("Yeni klasöre koy", () => Uygulamalar.KlasoreEkle(u, null));
        if (u.Acik) Ekle("Pencereyi kapat", () => Sistem.Kapat(u.Pencere));
    }

    void OnizleGir(object s, MouseEventArgs e)
    {
        var b = (FrameworkElement)s;
        if (!((Uyg)b.DataContext).Acik) return;
        if (b != onDugme) (onDugme, onGiris) = (b, DateTime.Now);
        onZaman.Start();
    }

    // Fare simgede 350 ms durunca önizleme açılır; simgeden ve önizlemeden çıkınca kapanır.
    void OnizleTik(object? s, EventArgs e)
    {
        try
        {
            if (onDugme == null || !IsVisible) throw new InvalidOperationException();
            double o = VisualTreeHelper.GetDpi(this).DpiScaleX;
            Sistem.GetCursorPos(out var p);
            var fare = new Point(p.X / o, p.Y / o);
            var k = onDugme.PointToScreen(new Point()); // simge listeden çıktıysa fırlatır
            var dugme = new Rect(k.X / o, k.Y / o, onDugme.ActualWidth, onDugme.ActualHeight);
            if (dugme.Contains(fare))
            {
                if (onizleme.Kimin == onDugme || (DateTime.Now - onGiris).TotalMilliseconds < 350) return;
                var u = (Uyg)onDugme.DataContext;
                onizleme.Goster(Sistem.Pencereler().Where(x => string.Equals(x.Exe, u.Exe, StringComparison.OrdinalIgnoreCase)).Select(x => x.H).ToList(), dugme, onDugme, SekmeOku.Sekmeli(u.Exe));
                return;
            }
            // simge ile önizleme arasındaki boşlukta da açık kalsın
            if (onizleme.IsVisible && Rect.Inflate(Rect.Union(onizleme.Alan, dugme), 10, 10).Contains(fare)) return;
        }
        catch { }
        onizleme.Gizle();
        onDugme = null;
        onZaman.Stop();
    }

    List<Uyg> sabit => Uygulamalar.Sabit;
    string imza = "-";

    public Rihtim()
    {
        InitializeComponent();
        SourceInitialized += (_, _) => { Sistem.Arac(this, true); BarUygula(); };
        Tema.Degisti += BarUygula;
        SizeChanged += (_, _) => Yerles();
        ContextMenuOpening += (_, _) => AcilisOge.Header = Sistem.Acilista ? "Açılışta başlat: açık" : "Açılışta başlat: kapalı";
        ContextMenuOpening += (_, _) => CubukOge.Header = ((App)Application.Current).CubukGizli ? "Windows görev çubuğunu göster" : "Windows görev çubuğunu gizle";
        onZaman.Tick += OnizleTik;
        Uygulamalar.SabitDegisti += () => { imza = "-"; Uygulamalar_(); };
        Uygulamalar_();
    }

    void BarUygula()
    {
        if (!IsInitialized || new System.Windows.Interop.WindowInteropHelper(this).Handle == IntPtr.Zero) return;
        Sistem.Bulanik(this, Tema.Bar == 2);
        Duzenle();
        Guncelle();
    }

    /// Adaların yönü ve aralığı. Bulanık kipte bulanıklık pencerenin tamamına uygulanır (aradaki boşluklar da bulanır):
    /// adalar tek gövdede birleşir, köşe Windows'un kendi yuvarlağı kadar olur.
    public void Duzenle()
    {
        bool tek = Tema.Bar == 2;
        if (tek) { Govde.SetResourceReference(Border.BackgroundProperty, "BarZemin"); Govde.SetResourceReference(Border.BorderBrushProperty, "BarKenar"); }
        else Govde.Background = Govde.BorderBrush = Brushes.Transparent;
        Govde.Padding = new Thickness(tek ? 6 : 0);
        Ana.Orientation = Dikey ? Orientation.Vertical : Orientation.Horizontal;
        var adalar = Ana.Children.OfType<Border>().ToList();
        foreach (var a in adalar)
        {
            a.Margin = a == adalar[^1] ? default : Dikey ? new Thickness(0, 0, 0, 8) : new Thickness(0, 0, 8, 0);
            if (tek) a.Background = a.BorderBrush = Brushes.Transparent;
            else { a.ClearValue(Border.BackgroundProperty); a.ClearValue(Border.BorderBrushProperty); } // stildeki cam geri gelir
        }
    }

    bool Dikey => Tema.Konum >= 2;

    void Yerles()
    {
        var a = SystemParameters.WorkArea; // görev çubuğu gizlenince tüm ekran olur
        (Sigdir.MaxWidth, Sigdir.MaxHeight) = (a.Width - 60, a.Height - 60);
        double x = a.Left + (a.Width - ActualWidth) / 2, y = a.Top + (a.Height - ActualHeight) / 2;
        (Left, Top) = Tema.Konum switch
        {
            1 => (x, a.Top + 48), // üstte hapın altında
            2 => (a.Left + 10, y),
            3 => (a.Right - ActualWidth - 10, y),
            _ => (x, a.Bottom - ActualHeight - 10),
        };
    }

    /// Fare barın durduğu ekran kenarında ya da (bar görünürken) üstünde mi: büyütülmüş pencerede barı bununla gösteririz.
    public bool FareYakin(double x, double y)
    {
        double w = SystemParameters.PrimaryScreenWidth, h = SystemParameters.PrimaryScreenHeight;
        bool kenar = Tema.Konum switch { 1 => y <= 1, 2 => x <= 1, 3 => x >= w - 2, _ => y >= h - 2 };
        return kenar || IsVisible && x >= Left - 12 && x <= Left + ActualWidth + 12 && y >= Top - 48 && y <= Top + ActualHeight + 12;
    }

    /// Sabitlenenler + açık olan diğer programlar; açık olanın altında nokta.
    void Uygulamalar_()
    {
        var ilk = new Dictionary<string, IntPtr>(StringComparer.OrdinalIgnoreCase);
        foreach (var (h, exe) in Sistem.Pencereler()) ilk.TryAdd(exe, h);
        var yeni = string.Join("|", ilk.Select(k => k.Key + k.Value));
        if (yeni == imza) return;
        imza = yeni;
        var l = sabit.Select(u => u with { Pencere = ilk.GetValueOrDefault(u.Exe) }).ToList();
        foreach (var (exe, h) in ilk)
            if (!sabit.Any(u => string.Equals(u.Exe, exe, StringComparison.OrdinalIgnoreCase))) l.Add(Uygulamalar.Calisan(exe, h));
        Sabit.ItemsSource = l;
        SabitAda.Visibility = l.Count > 0 ? Visibility.Visible : Visibility.Collapsed; // boş kutu görünmesin
    }

    void DenetimAc(object s, RoutedEventArgs e)
    {
        if (denetim.IsVisible) { denetim.Hide(); return; }
        // panel bardan ekranın içine doğru açılır
        switch (Tema.Konum)
        {
            case 1: denetim.Ac_(Left + ActualWidth, Top + ActualHeight + 10, true, false); break;
            case 2: denetim.Ac_(Left + ActualWidth + 10, Top, false, false); break;
            case 3: denetim.Ac_(Left - 10, Top, true, false); break;
            default: denetim.Ac_(Left + ActualWidth, Top - 10, true, true); break;
        }
    }

    void AcilisDegis(object s, RoutedEventArgs e) { try { Sistem.Acilista = !Sistem.Acilista; } catch { } }

    void CubukDegis(object s, RoutedEventArgs e) => ((App)Application.Current).CubukDegis();
    void AyarAc(object s, RoutedEventArgs e) => Ayarlar.Ac();

    void Baslat(object s, RoutedEventArgs e)
    {
        if (baslatici.IsVisible) { baslatici.Hide(); return; }
        (baslatici.Left, baslatici.Top) = Tema.Konum switch
        {
            1 => (Left, Top + ActualHeight + 10),
            2 => (Left + ActualWidth + 10, Top),
            3 => (Left - baslatici.Width - 10, Top),
            _ => (Left, Top - baslatici.Height - 10),
        };
        baslatici.Top = Math.Clamp(baslatici.Top, 10, SystemParameters.PrimaryScreenHeight - baslatici.Height - 10);
        baslatici.Ac_();
    }

    void Ac(object s, RoutedEventArgs e)
    {
        var u = (Uyg)((FrameworkElement)s).DataContext;
        if (Uygulamalar.KlasorMu(u))
        {
            (acikKlasor, KlasorListe.ItemsSource) = (u, Uygulamalar.Klasor[u.Yol].ToList());
            KlasorPencere.PlacementTarget = (UIElement)s;
            KlasorPencere.Placement = Tema.Konum switch { 1 => PlacementMode.Bottom, 2 => PlacementMode.Right, 3 => PlacementMode.Left, _ => PlacementMode.Top };
            KlasorPencere.IsOpen = true;
        }
        else if (u.Acik) Sistem.Etkinlestir(u.Pencere); else Uygulamalar.Ac(u.Yol);
    }

    Uyg? acikKlasor;

    void KlasorOgeAc(object s, RoutedEventArgs e)
    {
        var u = (Uyg)((FrameworkElement)s).DataContext;
        KlasorPencere.IsOpen = false;
        var h = u.Exe == "" ? IntPtr.Zero : Sistem.Pencereler().FirstOrDefault(p => string.Equals(p.Item2, u.Exe, StringComparison.OrdinalIgnoreCase)).Item1;
        if (h != IntPtr.Zero) Sistem.Etkinlestir(h); else Uygulamalar.Ac(u.Yol);
    }

    void KlasorOgeMenu(object s, ContextMenuEventArgs e)
    {
        var b = (Button)s;
        var u = (Uyg)b.DataContext;
        var m = new MenuItem { Header = "Klasörden çıkar" };
        m.Click += (_, _) => { KlasorPencere.IsOpen = false; Uygulamalar.KlasordenCikar(acikKlasor!, u); };
        b.ContextMenu!.Items.Clear();
        b.ContextMenu.Items.Add(m);
    }

    void Komut(object s, RoutedEventArgs e) => Medya.Komut(int.Parse((string)((FrameworkElement)s).Tag));
    void Cikis(object s, RoutedEventArgs e) => Application.Current.Shutdown();

    public void Guncelle()
    {
        // shortcut: dikey barda parça kartı sığmıyor, gizli; gerekirse yalnız kapak + düğmeli dar bir kart yap.
        MedyaKutu.Visibility = Medya.Var && !Dikey ? Visibility.Visible : Visibility.Collapsed;
        Baslik.Text = Medya.Baslik;
        Sanatci.Text = Medya.Sanatci;
        Kapak.ImageSource = Medya.Kapak;
        Oynat.Content = Bicim.Oynat;
        bool sure = Medya.Sure > TimeSpan.Zero;
        SureKutu.Visibility = sure ? Visibility.Visible : Visibility.Collapsed;
        if (sure)
        {
            Gecen.Text = Bicim.Sure(Medya.Konum);
            Toplam.Text = Bicim.Sure(Medya.Sure);
            Ilerleme.Width = Ray.ActualWidth * Medya.Konum.TotalSeconds / Medya.Sure.TotalSeconds;
        }
        Yerles();
        Uygulamalar_();
        if (denetim.IsVisible) denetim.Guncelle();
        // Halka: pil, RAM ya da işlemci (denetim merkezinden seçilir); pil yoksa ya da "Gizli" ise kart kalkar.
        var (yuzde, etiket, renk, ipucu) = Tema.Gosterge switch
        {
            1 => (Sistem.Ram(out double kul, out double top), "RAM", "#6FB6FF", $"Bellek: {kul:0.0} / {top:0.0} GB"),
            2 => (Sistem.Islemci(), "CPU", "#FFB454", "İşlemci kullanımı"),
            3 => (-1, "", "#FFFFFF", ""),
            _ => (Sistem.Pil(out bool sarjda), "PİL", "#5EE07A", sarjda ? "Pil: şarj oluyor" : "Pil"),
        };
        PilKutu.Visibility = yuzde < 0 ? Visibility.Collapsed : Visibility.Visible;
        (Pil.Text, PilEtiket.Text, IpucuBaslik.Text) = (yuzde.ToString(), etiket, ipucu);
        Halka.Stroke = (Brush)new BrushConverter().ConvertFromString(renk)!;
        // çevre, çizgi kalınlığı biriminde: yüzde kadarı dolu
        double cevre = (Math.Max(20, Halka.ActualWidth) - 3.5) * Math.PI / 3.5;
        Halka.StrokeDashArray = new DoubleCollection { Math.Max(0, yuzde) / 100.0 * cevre, 1000 };
    }
}

public partial class Baslatici : Window
{
    List<Uyg> tumu = new();
    List<Uyg> sabit => Uygulamalar.Sabit;
    Grup? acik;     // Gruplar sekmesinde içine girilen grup
    Uyg? bekleyen;  // "Yeni grup" seçildi: arama kutusuna yazılacak adı bekliyor

    public Baslatici()
    {
        InitializeComponent();
        SourceInitialized += (_, _) => { Sistem.Arac(this, false); };
        Kullanici.Text = Environment.UserName;
        BasHarf.Text = Environment.UserName[..1].ToUpper(Bicim.Tr);
        Uygulamalar.SabitDegisti += () => Suz(null, null);
        Uygulamalar.TumuYukle(l => { l.Insert(0, Kisayol.Uyg(Hesap.Yol)); l.Insert(0, Kisayol.Uyg(Dosya.Yol)); tumu = l; Gruplar.Yukle(l); Suz(null, null); });
    }

    public void Ac_()
    {
        (acik, bekleyen) = (null, null);
        Ara.Text = "";
        Suz(null, null);
        Son.ItemsSource = App.Tanitim ? null : Uygulamalar.SonDosyalar();
        Show();
        Activate();
        Ara.Focus();
    }

    IEnumerable<Uyg> Suzulmus => (SekmeSabit.IsChecked == true ? sabit : SekmeGrup.IsChecked == true && acik != null ? acik.Uygulamalar : tumu).Where(u => Bicim.Tr.CompareInfo.IndexOf(u.Ad, Ara.Text, CompareOptions.IgnoreCase) >= 0);

    void Suz(object? s, object? e)
    {
        if (Liste == null) return; // XAML yüklenirken sekme "Checked" olayı erken gelir
        Ipucu.Text = bekleyen != null ? "Yeni grubun adını yaz, Enter'a bas" : "Uygulama ara";
        Ipucu.Visibility = Ara.Text == "" ? Visibility.Visible : Visibility.Collapsed;
        bool grupta = SekmeGrup.IsChecked == true;
        Geri.Visibility = grupta && acik != null ? Visibility.Visible : Visibility.Collapsed;
        Geri.Content = "\u2039  " + acik?.Ad;
        if (bekleyen != null) return; // ad yazılırken liste süzülmesin
        // Gruplar sekmesi: grup açık değil ve arama yoksa klasörler, yoksa uygulamalar
        Liste.ItemsSource = grupta && acik == null && Ara.Text == "" ? Gruplar.Liste.ToList() : Suzulmus.ToList();
    }

    void SekmeDegis(object s, RoutedEventArgs e) { acik = null; Suz(null, null); }
    void GeriDon(object s, RoutedEventArgs e) { acik = null; Suz(null, null); }
    void GrupAc(object s, RoutedEventArgs e) { acik = (Grup)((FrameworkElement)s).DataContext; Suz(null, null); }

    static MenuItem Oge(string baslik, Action tikla)
    {
        var m = new MenuItem { Header = baslik };
        m.Click += (_, _) => tikla();
        return m;
    }

    // Uygulamaya sağ tık: gruba ekle / yeni grup / gruptan çıkar
    void UygMenu(object s, ContextMenuEventArgs e)
    {
        var b = (Button)s;
        var u = (Uyg)b.DataContext;
        var m = b.ContextMenu!;
        m.Items.Clear();
        m.Items.Add(Oge(Uygulamalar.Sabitli(u) ? "Bardan kaldır" : "Bara sabitle", () => Uygulamalar.SabitDegistir(u)));
        // shortcut: sabitlenenler kısayol dosyası olabilir, gruplar ise Başlat menüsü öğesi tutar; o sekmede grup menüsü yok.
        if (SekmeSabit.IsChecked == true) return;
        foreach (var g in Gruplar.Liste.Where(g => !g.Uygulamalar.Contains(u)))
            m.Items.Add(Oge($"\u201C{g.Ad}\u201D grubuna ekle", () => { g.Uygulamalar.Add(u); Gruplar.Kaydet(); }));
        m.Items.Add(Oge("Yeni grup\u2026", () => { bekleyen = u; Ara.Text = ""; Ara.Focus(); Suz(null, null); }));
        if (acik is { } a)
            m.Items.Add(Oge("Gruptan çıkar", () =>
            {
                a.Uygulamalar.Remove(u);
                Gruplar.Kaydet();
                if (a.Uygulamalar.Count == 0) acik = null;
                Suz(null, null);
            }));
    }

    void GrupMenu(object s, ContextMenuEventArgs e)
    {
        var b = (Button)s;
        var g = (Grup)b.DataContext;
        b.ContextMenu!.Items.Clear();
        b.ContextMenu.Items.Add(Oge("Grubu sil", () => { Gruplar.Liste.Remove(g); Gruplar.Kaydet(); Suz(null, null); }));
    }

    void GucMenu(object s, RoutedEventArgs e)
    {
        var m = ((FrameworkElement)s).ContextMenu!;
        m.PlacementTarget = (UIElement)s;
        m.IsOpen = true;
    }

    void Guc(object s, RoutedEventArgs e)
    {
        var k = ((string)((FrameworkElement)s).Tag).Split('|');
        System.Diagnostics.Process.Start(k[0], k[1]);
    }
    void Kapat(object? s, EventArgs e) => Hide();

    void Ac(object s, RoutedEventArgs e)
    {
        Uygulamalar.Ac(((Uyg)((FrameworkElement)s).DataContext).Yol);
        Hide();
    }

    void Tus(object s, KeyEventArgs e)
    {
        if (bekleyen != null)
        {
            // grup adı yazılıyor: Enter oluşturur, Esc vazgeçer
            if (e.Key != Key.Enter && e.Key != Key.Escape) return;
            if (e.Key == Key.Enter && Ara.Text.Trim() != "")
            {
                Gruplar.Liste.Add(new Grup(Ara.Text.Trim().Replace("=", ""), new List<Uyg> { bekleyen }));
                Gruplar.Kaydet();
                SekmeGrup.IsChecked = true;
            }
            bekleyen = null;
            Ara.Text = "";
            Suz(null, null);
            e.Handled = true;
            return;
        }
        if (e.Key == Key.Escape) Hide();
        else if (e.Key == Key.Enter && Suzulmus.FirstOrDefault() is { } ilk) { Uygulamalar.Ac(ilk.Yol); Hide(); }
    }
}

public partial class Denetim : Window
{
    // true başlar: XAML yüklenirken Minimum ataması ValueChanged tetikler; o an sisteme yazarsa parlaklığı en aza çeker.
    bool yukleniyor = true;
    double sag, alt;
    IReadOnlyList<Radio>? radyolar;

    public Denetim()
    {
        InitializeComponent();
        SourceInitialized += (_, _) => { Sistem.Arac(this, false); };
        SizeChanged += (_, _) => Yerles();
        IsVisibleChanged += (_, _) => { if (!IsVisible) EkKapat(null, null); }; // yan liste panelle birlikte kapansın
        Renkler.ItemsSource = Tema.Renkler;
    }

    bool sagdan, alttan;

    void Yerles()
    {
        double w = SystemParameters.PrimaryScreenWidth, h = SystemParameters.PrimaryScreenHeight;
        Left = Math.Clamp(sagdan ? sag - Width : sag, 10, w - Width - 10);
        Top = Math.Clamp(alttan ? alt - ActualHeight : alt, 10, Math.Max(10, h - ActualHeight - 10));
    }

    /// x/y: panelin tutunacağı nokta; sagdan/alttan: o nokta panelin sağ / alt kenarı mı.
    public async void Ac_(double sag, double alt, bool sagdan, bool alttan)
    {
        (this.sag, this.alt, this.sagdan, this.alttan) = (sag, alt, sagdan, alttan);
        Ek.IsOpen = false;
        ekTur = 0;
        yukleniyor = true; // kaydırıcıları doldururken sistemi geri yazma
        SesKaydir.Value = Sistem.Ses * 100;
        int p = Sistem.Parlaklik();
        ParlaklikKutu.Visibility = p < 0 ? Visibility.Collapsed : Visibility.Visible;
        if (p >= 0) Parlak.Value = p;
        Saydam.Value = Tema.Saydamlik * 100;
        (Tema.Bar == 0 ? Bar0 : Tema.Bar == 1 ? Bar1 : Bar2).IsChecked = true;
        new[] { Konum0, Konum1, Konum2, Konum3 }[Tema.Konum].IsChecked = true;
        new[] { Gos0, Gos1, Gos2, Gos3 }[Tema.Gosterge].IsChecked = true;
        // yeni tasarımlar (3+) yalnız Ayarlar penceresinde; o zaman buradaki üçü de seçili değil
        for (int i = 0; i < 3; i++) new[] { Saat0, Saat1, Saat2 }[i].IsChecked = i == Tema.SaatStil;
        new[] { Boy0, Boy1, Boy2 }[Tema.SaatBoyut].IsChecked = true;
        yukleniyor = false;
        Guncelle();
        Show();
        Yerles();
        Activate();
        await RadyoOku();
    }

    public void Guncelle()
    {
        Parca.Text = Medya.Var ? Medya.Baslik : "Çalan bir şey yok";
        Sanatci.Text = Medya.Sanatci;
        Kapak.ImageSource = Medya.Kapak;
        Oynat.Content = Bicim.Oynat;
        SessizDugme.Content = Sistem.Sessiz ? "\uE74F" : "\uE767";
        SaydamYuzde.Text = $"%{Saydam.Value:0}";
    }

    async Task RadyoOku()
    {
        try
        {
            await Radio.RequestAccessAsync();
            radyolar = await Radio.GetRadiosAsync();
        }
        catch { }
        Doldur(Wifi, WifiDurum, RadioKind.WiFi);
        Doldur(Bt, BtDurum, RadioKind.Bluetooth);
    }

    void Doldur(ToggleButton b, TextBlock d, RadioKind tur)
    {
        var r = radyolar?.FirstOrDefault(x => x.Kind == tur);
        b.IsEnabled = r != null;
        b.IsChecked = r?.State == RadioState.On;
        d.Text = r == null ? "Yok" : b.IsChecked == true ? "Açık" : "Kapalı";
    }

    async void Radyo(object s, RoutedEventArgs e)
    {
        var b = (ToggleButton)s;
        var r = radyolar?.FirstOrDefault(x => x.Kind == (b == Wifi ? RadioKind.WiFi : RadioKind.Bluetooth));
        try { if (r != null) await r.SetStateAsync(b.IsChecked == true ? RadioState.On : RadioState.Off); } catch { }
        await RadyoOku();
    }

    // ---- Genişleyen liste: Wi-Fi ağları (1) ya da Bluetooth cihazları (2)
    record EkOge(string Simge, string Ad, string Alt, object? Veri);
    int ekTur;
    WiFiAdapter? wifi;

    void EkAc(int tur, string baslik)
    {
        ekTur = tur;
        EkBaslik.Text = baslik;
        EkDurum.Text = "Aranıyor\u2026";
        EkListe.ItemsSource = null;
        Ek.IsOpen = true;
    }

    void EkKapat(object? s, RoutedEventArgs? e) { Ek.IsOpen = false; ekTur = 0; }

    void EkAyar(object s, RoutedEventArgs e)
    {
        System.Diagnostics.Process.Start("explorer.exe", ekTur == 1 ? "ms-settings:network-wifi" : "ms-settings:bluetooth");
        Hide();
    }

    async void WifiListe(object s, RoutedEventArgs e)
    {
        e.Handled = true; // ok, Wi-Fi'yi açıp kapatmasın
        if (ekTur == 1) { EkKapat(null, null); return; }
        EkAc(1, "Wi-Fi ağları");
        try
        {
            if (await WiFiAdapter.RequestAccessAsync() != WiFiAccessStatus.Allowed) { EkDurum.Text = "Wi-Fi'ye erişim yok (Ayarlar > Gizlilik > Konum)"; return; }
            wifi ??= (await WiFiAdapter.FindAllAdaptersAsync()).FirstOrDefault();
            if (wifi == null) { EkDurum.Text = "Wi-Fi bağdaştırıcısı yok"; return; }
            await AglariDoldur();   // önce bilinen liste
            await wifi.ScanAsync(); // sonra taze tarama
            await AglariDoldur();
        }
        catch { EkDurum.Text = "Ağlar okunamadı"; }
    }

    async Task AglariDoldur()
    {
        if (ekTur != 1 || wifi == null) return;
        string? bagli = (await wifi.NetworkAdapter.GetConnectedProfileAsync())?.ProfileName;
        var l = wifi.NetworkReport.AvailableNetworks.Where(n => n.Ssid != "")
            .GroupBy(n => n.Ssid).Select(g => g.OrderByDescending(n => n.SignalBars).First()) // aynı ağın en güçlü erişim noktası
            .OrderByDescending(n => n.Ssid == bagli).ThenByDescending(n => n.SignalBars)
            .Select(n => new EkOge("\uE701", n.Ssid,
                n.Ssid == bagli ? "Bağlı" : n.SecuritySettings.NetworkAuthenticationType == global::Windows.Networking.Connectivity.NetworkAuthenticationType.Open80211 ? "Açık ağ" : "Güvenli", n))
            .ToList();
        EkListe.ItemsSource = l;
        EkDurum.Text = l.Count == 0 ? "Ağ bulunamadı" : "Bağlanmak için ağa tıkla";
    }

    async void BtListe(object s, RoutedEventArgs e)
    {
        e.Handled = true;
        if (ekTur == 2) { EkKapat(null, null); return; }
        EkAc(2, "Bluetooth cihazları");
        try
        {
            // shortcut: yalnız klasik eşleşmiş cihazlar; BLE (düşük enerji) cihazları listede yok.
            var l = new List<EkOge>();
            foreach (var d in await DeviceInformation.FindAllAsync(BluetoothDevice.GetDeviceSelectorFromPairingState(true)))
            {
                var c = await BluetoothDevice.FromIdAsync(d.Id);
                l.Add(new EkOge("\uE702", d.Name, c?.ConnectionStatus == BluetoothConnectionStatus.Connected ? "Bağlı" : "Eşleşmiş", null));
            }
            if (ekTur != 2) return;
            EkListe.ItemsSource = l;
            EkDurum.Text = l.Count == 0 ? "Eşleşmiş cihaz yok" : "Bağlamak ya da yeni cihaz eklemek için tıkla";
        }
        catch { EkDurum.Text = "Cihazlar okunamadı"; }
    }

    async void EkTikla(object s, RoutedEventArgs e)
    {
        var o = (EkOge)((FrameworkElement)s).DataContext;
        // Bluetooth'ta bağlanmayı Windows'un kendi sayfası yapar (uygulamalara açık bir "bağlan" yolu yok).
        if (o.Veri is not WiFiAvailableNetwork ag || wifi == null) { EkAyar(s, e); return; }
        if (o.Alt == "Bağlı") return;
        EkDurum.Text = $"{o.Ad} ağına bağlanılıyor\u2026";
        bool oldu = false;
        try { oldu = (await wifi.ConnectAsync(ag, WiFiReconnectionKind.Automatic)).ConnectionStatus == WiFiConnectionStatus.Success; } catch { }
        if (oldu) { await AglariDoldur(); return; }
        // Kayıtlı parolası olmayan ağ: parolayı Windows'un kendi ağ penceresi sorar.
        System.Diagnostics.Process.Start("explorer.exe", "ms-availablenetworks:");
        Hide();
    }

    void SesDegis(object s, RoutedEventArgs e) { if (!yukleniyor) Sistem.Ses = SesKaydir.Value / 100; }
    void ParlakDegis(object s, RoutedEventArgs e) { if (!yukleniyor) Sistem.ParlaklikAyarla((int)Parlak.Value); }
    void SessizDegis(object s, RoutedEventArgs e) { Sistem.Sessiz = !Sistem.Sessiz; Guncelle(); }

    void SaydamDegis(object s, RoutedEventArgs e)
    {
        if (yukleniyor) return;
        Tema.Saydamlik = Saydam.Value / 100;
        Tema.Uygula();
        Guncelle();
    }

    void BarSec(object s, RoutedEventArgs e) { Tema.Bar = int.Parse((string)((FrameworkElement)s).Tag); Tema.Uygula(); }
    void SaatSec(object s, RoutedEventArgs e)
    {
        Tema.SaatStil = int.Parse((string)((FrameworkElement)s).Tag);
        Tema.Uygula();
    }

    void BoySec(object s, RoutedEventArgs e)
    {
        Tema.SaatBoyut = int.Parse((string)((FrameworkElement)s).Tag);
        Tema.Uygula();
    }

    void GostergeSec(object s, RoutedEventArgs e)
    {
        Tema.Gosterge = int.Parse((string)((FrameworkElement)s).Tag);
        Tema.Uygula();
    }

    void KonumSec(object s, RoutedEventArgs e)
    {
        Tema.Konum = int.Parse((string)((FrameworkElement)s).Tag);
        Tema.Uygula();
        Hide(); // bar yer değiştirdi; panel eski yerde asılı kalmasın
    }

    void TumAyarlar(object s, RoutedEventArgs e) { Hide(); Ayarlar.Ac(); }
    void RenkSec(object s, RoutedEventArgs e) { Tema.Renk = (string)((FrameworkElement)s).DataContext; Tema.Uygula(); }
    void Komut(object s, RoutedEventArgs e) => Medya.Komut(int.Parse((string)((FrameworkElement)s).Tag));

    // Kısayol düğmeleri: tıkla çalıştır, bara sürükle ya da sağ tıkla sabitle.
    void KisayolTikla(object s, RoutedEventArgs e)
    {
        if (e.OriginalSource is not Button { Tag: string yol }) return;
        Hide();
        Uygulamalar.Ac(yol);
    }

    Point kisaBas;
    void KisayolBas(object s, MouseButtonEventArgs e) => kisaBas = e.GetPosition(this);

    void KisayolSuruk(object s, MouseEventArgs e)
    {
        if (e.LeftButton != MouseButtonState.Pressed || (e.GetPosition(this) - kisaBas).Length < 10 || e.Source is not Button { Tag: string yol } b) return;
        DragDrop.DoDragDrop(b, new DataObject("uyg", Kisayol.Uyg(yol)), DragDropEffects.Move);
    }

    void KisayolMenu(object s, MouseButtonEventArgs e)
    {
        if (e.Source is not Button { Tag: string yol } b) return;
        var u = Kisayol.Uyg(yol);
        var oge = new MenuItem { Header = Uygulamalar.Sabitli(u) ? "Bardan kaldır" : "Bara sabitle" };
        oge.Click += (_, _) => Uygulamalar.SabitDegistir(u);
        new ContextMenu { Items = { oge }, PlacementTarget = b, IsOpen = true };
        e.Handled = true;
    }

    void Kapat(object? s, EventArgs e) => Hide();
    void Tus(object s, KeyEventArgs e) { if (e.Key == Key.Escape) Hide(); }
}

/// Hava kartına tıklayınca açılan 14 günlük tahmin.
public partial class Tahmin : Window
{
    public Tahmin()
    {
        InitializeComponent();
        SourceInitialized += (_, _) => Sistem.Arac(this, false);
        // yükseklik içeriğe göre; ekrandan taşmasın
        SizeChanged += (_, _) => Top = Math.Max(10, Math.Min(Top, SystemParameters.PrimaryScreenHeight - ActualHeight - 10));
    }

    /// sag/ust: panelin sağ üst köşesinin duracağı nokta.
    public void Ac_(double sag, double ust)
    {
        var g = HavaVeri.Gunler;
        Baslik.Text = g.Count == 0 ? "Tahmin henüz alınamadı" : $"{HavaVeri.Sehir} \u00B7 {g.Count} günlük tahmin";
        if (g.Count > 0)
        {
            const double ray = 90; // çubuk genişliği (XAML'deki sütunla aynı)
            double dusuk = g.Min(x => x.Min), aralik = Math.Max(1, g.Max(x => x.Max) - dusuk);
            Liste.ItemsSource = g.Select((x, i) => new
            {
                Gun = i == 0 ? "Bugün" : x.Gun.ToString("ddd d MMM", Bicim.Tr),
                Durum = HavaVeri.Metin(x.Kod),
                Renk = (Brush)new BrushConverter().ConvertFromString(
                    x.Kod >= 95 ? "#B58CFF" : x.Kod is >= 71 and <= 77 or 85 or 86 ? "#FFFFFF" : x.Kod >= 51 ? "#6FB6FF" : x.Kod >= 2 ? "#C8D0DA" : "#FFD86A")!,
                Yagis = x.Yagis > 0 ? $"%{x.Yagis}" : "",
                Min = Bicim.Derece(x.Min),
                Max = Bicim.Derece(x.Max),
                Sol = new Thickness((x.Min - dusuk) / aralik * ray, 0, 0, 0),
                Gen = Math.Max(6, (x.Max - x.Min) / aralik * ray),
            }).ToList();
        }
        Left = Math.Max(10, sag - Width);
        Top = ust;
        Show();
        Activate();
    }

    void Kapat(object? s, EventArgs e) => Hide();
    void Tus(object s, KeyEventArgs e) { if (e.Key == Key.Escape) Hide(); }
}

/// Bardaki açık uygulamanın pencereleri: yan yana canlı önizleme, tıklayınca o pencere öne gelir.
/// Tarayıcı ve Dosya Gezgini'nde her pencerenin altında sekmeleri adlarıyla listelenir.
public partial class Onizleme : Window
{
    public record Sekme(string Ad, System.Windows.Automation.AutomationElement El, IntPtr H);
    public record Oge(IntPtr H, string Ad, double En, double Boy)
    {
        public System.Collections.ObjectModel.ObservableCollection<Sekme> Sekmeler { get; } = new();
    }
    readonly List<IntPtr> kucukler = new();
    public object? Kimin; // hangi simge için açık
    Rect dugme;
    public Rect Alan => new(Left, Top, ActualWidth, ActualHeight);

    public Onizleme()
    {
        InitializeComponent();
        SourceInitialized += (_, _) => { Sistem.Arac(this, true); Sistem.Kose(this); };
        SizeChanged += (_, _) => Yerles(); // sekme listesi gelince boy değişir
    }

    // barın durduğu kenara göre simgenin ekran içi tarafında
    void Yerles()
    {
        double w = SystemParameters.PrimaryScreenWidth, h = SystemParameters.PrimaryScreenHeight;
        (Left, Top) = Tema.Konum switch
        {
            1 => (dugme.X + dugme.Width / 2 - ActualWidth / 2, dugme.Bottom + 14),
            2 => (dugme.Right + 14, dugme.Y + dugme.Height / 2 - ActualHeight / 2),
            3 => (dugme.X - 14 - ActualWidth, dugme.Y + dugme.Height / 2 - ActualHeight / 2),
            _ => (dugme.X + dugme.Width / 2 - ActualWidth / 2, dugme.Y - 14 - ActualHeight),
        };
        Left = Math.Clamp(Left, 8, Math.Max(8, w - ActualWidth - 8));
        Top = Math.Clamp(Top, 8, Math.Max(8, h - ActualHeight - 8));
    }

    public async void Goster(List<IntPtr> pencereler, Rect dugme_, object kimin, bool sekmeli)
    {
        Gizle();
        if (pencereler.Count == 0) return;
        (Kimin, dugme) = (kimin, dugme_);
        double en = Math.Min(230, (SystemParameters.PrimaryScreenWidth - 60) / pencereler.Count - 18); // çok pencere varsa küçült, ekrana sığsın
        var l = pencereler.Select(p => new Oge(p, Sistem.Baslik(p), en, en * .6)).ToList();
        Liste.ItemsSource = l;
        Show();
        UpdateLayout();
        Yerles();
        double o = VisualTreeHelper.GetDpi(this).DpiScaleX;
        foreach (var oge in l)
        {
            var kap = (ContentPresenter)Liste.ItemContainerGenerator.ContainerFromItem(oge);
            var yuva = (FrameworkElement)kap.ContentTemplate.FindName("Yuva", kap);
            var n = yuva.TranslatePoint(new Point(), this);
            kucukler.Add(Sistem.KucukResim(this, oge.H, (int)(n.X * o), (int)(n.Y * o), (int)(yuva.ActualWidth * o), (int)(yuva.ActualHeight * o)));
        }
        if (!sekmeli) return;
        // Sekme adları arka planda okunur (yavaş olabilir); bu arada önizleme kapandıysa ya da başka simgeye geçildiyse atılır.
        foreach (var oge in l)
        {
            var okuma = Task.Run(() => SekmeOku.Oku(oge.H));
            if (await Task.WhenAny(okuma, Task.Delay(3000)) != okuma || Kimin != kimin) continue;
            if (okuma.Result.Count > 1) foreach (var (ad, el) in okuma.Result) oge.Sekmeler.Add(new Sekme(ad, el, oge.H));
        }
    }

    public void Gizle()
    {
        foreach (var k in kucukler) if (k != IntPtr.Zero) Sistem.KucukBirak(k);
        kucukler.Clear();
        Kimin = null;
        Hide();
    }

    void Sec(object s, RoutedEventArgs e) { Sistem.One(((Oge)((FrameworkElement)s).DataContext).H); Gizle(); }

    void SekmeSec(object s, RoutedEventArgs e)
    {
        var k = (Sekme)((FrameworkElement)s).DataContext;
        SekmeOku.Sec(k.El);
        Sistem.One(k.H);
        e.Handled = true;
        Gizle();
    }

    void KapatTikla(object s, RoutedEventArgs e)
    {
        Sistem.Kapat(((Oge)((FrameworkElement)s).DataContext).H);
        e.Handled = true;
        Gizle();
    }
}
