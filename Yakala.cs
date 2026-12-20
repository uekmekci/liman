using System.IO;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Ink;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Shapes;

namespace WinBarDesktop;

/// Ekran görüntüsü aracı: ekran dondurulur, alan seçilir, üzerine çizilir, kopyalanır ya da kaydedilir.
public partial class Yakala : Window
{
    static bool acik;
    readonly BitmapSource ekran;
    readonly double olcek; // ekran pikseli / WPF birimi
    Point bas, sekilBas;
    Rect secim;
    bool seciyor;
    string arac = "Kalem";
    Color renk = Color.FromRgb(0xFF, 0x3B, 0x30);
    Stroke? gecici;

    public static void Baslat()
    {
        if (acik) return;
        acik = true;
        new Yakala(Sistem.EkranYakala()).Show();
    }

    Yakala(BitmapSource e)
    {
        InitializeComponent();
        ekran = e;
        Resim.Source = e;
        // shortcut: yalnız birincil ekran; çok ekran gerekirse sanal ekran ölçüleriyle yakala.
        Width = SystemParameters.PrimaryScreenWidth;
        Height = SystemParameters.PrimaryScreenHeight;
        olcek = e.PixelWidth / Width;
        foreach (var r in new[] { "#FF3B30", "#FFCC00", "#34C759", "#0A84FF", "#FFFFFF", "#000000" })
        {
            var b = new Button
            {
                Width = 18, Height = 18, Margin = new Thickness(3, 0, 3, 0), Cursor = Cursors.Hand,
                Background = (Brush)new BrushConverter().ConvertFromString(r)!,
                Template = (ControlTemplate)System.Windows.Markup.XamlReader.Parse(
                    "<ControlTemplate xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' TargetType='Button'><Ellipse Fill='{TemplateBinding Background}' Stroke='#90FFFFFF' StrokeThickness='1'/></ControlTemplate>"),
            };
            b.Click += (_, _) => { renk = ((SolidColorBrush)b.Background).Color; AracSec(arac); };
            Renkler.Children.Add(b);
        }
        Karart();
        Loaded += (_, _) => Activate();
        Closed += (_, _) => acik = false;
    }

    void Karart() => Karartma.Data = new CombinedGeometry(GeometryCombineMode.Exclude,
        new RectangleGeometry(new Rect(0, 0, Width, Height)), new RectangleGeometry(secim));

    // ---- 1. aşama: alan seçimi
    void Bas(object s, MouseButtonEventArgs e)
    {
        if (Araclar.IsVisible) return; // shortcut: seçim bir kez yapılır; değiştirmek için Esc ile yeniden başla.
        bas = e.GetPosition(this);
        seciyor = true;
        CaptureMouse();
    }

    void Surukle(object s, MouseEventArgs e)
    {
        if (!seciyor) return;
        secim = new Rect(bas, e.GetPosition(this));
        Karart();
    }

    void Birak(object s, MouseButtonEventArgs e)
    {
        if (!seciyor) return;
        seciyor = false;
        ReleaseMouseCapture();
        if (secim.Width < 8 || secim.Height < 8) { secim = new Rect(); Karart(); return; }
        Duzenle();
    }

    // ---- 2. aşama: seçimin üzerine çizim
    void Duzenle()
    {
        secim.Intersect(new Rect(0, 0, Width, Height));
        Karart();
        Ipucu.Visibility = Visibility.Collapsed;
        Cursor = Cursors.Arrow;
        Canvas.SetLeft(Cizim, secim.X); Canvas.SetTop(Cizim, secim.Y);
        (Cizim.Width, Cizim.Height) = (secim.Width, secim.Height);
        Cizim.Visibility = Visibility.Visible;
        Araclar.Visibility = Visibility.Visible;
        Araclar.Measure(new Size(double.PositiveInfinity, double.PositiveInfinity));
        var b = Araclar.DesiredSize;
        // araç çubuğu seçimin altında; yer yoksa üstünde, o da yoksa seçimin içinde altta
        double y = secim.Bottom + 8 + b.Height <= Height ? secim.Bottom + 8 : secim.Y - 8 - b.Height >= 0 ? secim.Y - 8 - b.Height : secim.Bottom - 8 - b.Height;
        Canvas.SetLeft(Araclar, Math.Max(8, Math.Min(secim.X, Width - b.Width - 8)));
        Canvas.SetTop(Araclar, y);
        AracSec(arac);
    }

    void AracTikla(object s, RoutedEventArgs e) => AracSec((string)((Button)s).Content);

    void AracSec(string a)
    {
        arac = a;
        foreach (Button b in AracDugmeleri.Children) b.Opacity = (string)b.Content == a ? 1 : .55;
        var da = new DrawingAttributes { Color = renk, Width = 3, Height = 3, FitToCurve = true };
        if (a == "Fosforlu") (da.IsHighlighter, da.Width, da.Height, da.StylusTip) = (true, 6, 16, StylusTip.Rectangle);
        Cizim.DefaultDrawingAttributes = da;
        Cizim.EditingMode = a is "Kalem" or "Fosforlu" ? InkCanvasEditingMode.Ink : a == "Silgi" ? InkCanvasEditingMode.EraseByStroke : InkCanvasEditingMode.None;
    }

    /// Kutu ve ok da birer mürekkep çizgisidir: geri al ve silgi onlarda da çalışır.
    public static Stroke Sekil(string arac, Point a, Point b, Color renk)
    {
        var n = new List<Point>();
        if (arac == "Kutu") n.AddRange(new[] { a, new Point(b.X, a.Y), b, new Point(a.X, b.Y), a });
        else
        {
            // ok: gövde + uçta 25 derecelik iki kanat
            var v = a - b;
            if (v.Length > 0) v *= Math.Min(16, v.Length / 2) / v.Length;
            Vector Don(double d) { double r = d * Math.PI / 180; return new Vector(v.X * Math.Cos(r) - v.Y * Math.Sin(r), v.X * Math.Sin(r) + v.Y * Math.Cos(r)); }
            n.AddRange(new[] { a, b, b + Don(25), b, b + Don(-25) });
        }
        return new Stroke(new StylusPointCollection(n), new DrawingAttributes { Color = renk, Width = 3, Height = 3 });
    }

    bool Sekilde => arac is "Kutu" or "Ok";

    void SekilBas(object s, MouseButtonEventArgs e)
    {
        if (!Sekilde) return;
        sekilBas = e.GetPosition(Cizim);
        gecici = null;
        Cizim.CaptureMouse();
        e.Handled = true;
    }

    void SekilSuruk(object s, MouseEventArgs e)
    {
        if (!Sekilde || !Cizim.IsMouseCaptured) return;
        if (gecici != null) Cizim.Strokes.Remove(gecici);
        Cizim.Strokes.Add(gecici = Sekil(arac, sekilBas, e.GetPosition(Cizim), renk));
    }

    void SekilBirak(object s, MouseButtonEventArgs e)
    {
        if (Sekilde) Cizim.ReleaseMouseCapture();
    }

    void GeriAl(object? s, RoutedEventArgs? e)
    {
        if (Cizim.Strokes.Count > 0) Cizim.Strokes.RemoveAt(Cizim.Strokes.Count - 1);
    }

    // ---- Çıktı
    /// Ekran görüntüsünden seçimi kırpar, çizimleri üstüne basar. Ekranın gerçek piksel çözünürlüğünde.
    public static BitmapSource Birlestir(BitmapSource ekran, Rect secim, StrokeCollection cizim, double olcek)
    {
        var kirp = new CroppedBitmap(ekran, new Int32Rect((int)(secim.X * olcek), (int)(secim.Y * olcek),
            Math.Min((int)(secim.Width * olcek), ekran.PixelWidth - (int)(secim.X * olcek)), Math.Min((int)(secim.Height * olcek), ekran.PixelHeight - (int)(secim.Y * olcek))));
        var g = new DrawingVisual();
        using (var c = g.RenderOpen())
        {
            c.DrawImage(kirp, new Rect(0, 0, kirp.PixelWidth / olcek, kirp.PixelHeight / olcek));
            cizim.Draw(c);
        }
        var r = new RenderTargetBitmap(kirp.PixelWidth, kirp.PixelHeight, 96 * olcek, 96 * olcek, PixelFormats.Pbgra32);
        r.Render(g);
        r.Freeze();
        return r;
    }

    public static void Yaz(BitmapSource b, string yol)
    {
        var k = new PngBitmapEncoder();
        k.Frames.Add(BitmapFrame.Create(b));
        using var f = File.Create(yol);
        k.Save(f);
    }

    void Kopyala(object? s, RoutedEventArgs? e)
    {
        try { Clipboard.SetImage(Birlestir(ekran, secim, Cizim.Strokes, olcek)); } catch { } // pano başka programda kilitli olabilir
        Close();
    }

    void Kaydet(object? s, RoutedEventArgs? e)
    {
        var b = Birlestir(ekran, secim, Cizim.Strokes, olcek);
        string klasor = System.IO.Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.MyPictures), "Ekran Görüntüleri");
        string yol = System.IO.Path.Combine(klasor, $"Ekran {DateTime.Now:yyyy-MM-dd HH.mm.ss}.png");
        try
        {
            Directory.CreateDirectory(klasor);
            Yaz(b, yol);
            Clipboard.SetImage(b);
            System.Diagnostics.Process.Start("explorer.exe", $"/select,\"{yol}\"");
        }
        catch (Exception h) { MessageBox.Show(this, "Kaydedilemedi: " + h.Message, "Win Bar Desktop"); return; }
        Close();
    }

    void Vazgec(object s, RoutedEventArgs e) => Close();

    void Tus(object s, KeyEventArgs e)
    {
        bool ctrl = Keyboard.Modifiers == ModifierKeys.Control;
        if (e.Key == Key.Escape) Close();
        else if (!Araclar.IsVisible) { if (e.Key == Key.Enter) { secim = new Rect(0, 0, Width, Height); Duzenle(); } }
        else if (e.Key == Key.Enter || ctrl && e.Key == Key.C) Kopyala(null, null);
        else if (ctrl && e.Key == Key.S) Kaydet(null, null);
        else if (ctrl && e.Key == Key.Z) GeriAl(null, null);
    }
}
