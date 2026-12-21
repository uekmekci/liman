using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Shapes;

namespace WinBarDesktop;

/// Bütün ayarların toplandığı pencere (bara sağ tık > Ayarlar). Denetim merkezindeki hızlı ayarlarla aynı değerleri değiştirir.
public class Ayarlar : Window
{
    static Ayarlar? acik;
    public static void Ac()
    {
        if (acik == null) { acik = new Ayarlar(); acik.Closed += (_, _) => acik = null; acik.Show(); }
        acik.Activate();
    }

    static readonly Brush Zemin = new SolidColorBrush(Color.FromRgb(0x1E, 0x1F, 0x24));
    readonly StackPanel p = new() { Margin = new Thickness(24, 10, 24, 22) };

    internal static void Koyu(Window w)
    {
        (w.Background, w.Foreground, w.FontSize, w.ResizeMode) = (Zemin, Brushes.White, 13, ResizeMode.NoResize);
        w.FontFamily = new FontFamily("Segoe UI Variable Display, Segoe UI");
        w.WindowStartupLocation = WindowStartupLocation.CenterScreen;
        w.PreviewKeyDown += (_, e) => { if (e.Key == Key.Escape) w.Close(); };
    }

    Ayarlar()
    {
        Title = "Win Bar Desktop \u2013 Ayarlar";
        (Width, SizeToContent, Content) = (560, SizeToContent.Height, p);
        Koyu(this);

        Bolum("Görünüm");
        var renkler = new StackPanel { Orientation = Orientation.Horizontal };
        foreach (var r in Tema.Renkler)
        {
            var b = new Button { Style = (Style)FindResource("Dugme"), Width = 34, Height = 34, Content = new Ellipse { Width = 22, Height = 22, Fill = (Brush)new BrushConverter().ConvertFromString(r)!, Stroke = Brushes.White, StrokeThickness = 1.5, Opacity = .9 } };
            b.Click += (_, _) => { Tema.Renk = r; Tema.Uygula(); };
            renkler.Children.Add(b);
        }
        Satir("Renk", renkler);
        var saydam = new Slider { Minimum = 10, Maximum = 90, Value = Tema.Saydamlik * 100, Width = 260, HorizontalAlignment = HorizontalAlignment.Left };
        saydam.ValueChanged += (_, _) => { Tema.Saydamlik = saydam.Value / 100; Tema.Uygula(); };
        Satir("Saydamlık", saydam);
        Secenek("Bar stili", new[] { "Cam", "Şeffaf", "Bulanık" }, Tema.Bar, v => Tema.Bar = v);
        Secenek("Bar konumu", new[] { "Alt", "Üst", "Sol", "Sağ" }, Tema.Konum, v => Tema.Konum = v);
        Secenek("Bardaki gösterge", new[] { "Pil", "RAM", "İşlemci", "Gizli" }, Tema.Gosterge, v => Tema.Gosterge = v);

        Bolum("Masaüstü");
        Secenek("Saat", new[] { "İnce", "Kalın", "Saniyeli", "Analog", "Dikey", "Halka", "Gizli" }, Tema.SaatStil, v => Tema.SaatStil = v, new[] { 0, 1, 3, 4, 5, 6, 2 });
        Not("Saniyeli, Analog, Dikey ve Halka saniyeyi de gösterir.");
        Secenek("Saat boyutu", new[] { "Küçük", "Orta", "Büyük" }, Tema.SaatBoyut, v => Tema.SaatBoyut = v);
        Secenek("Hava kartı", new[] { "Geniş", "Dar" }, Tema.HavaDar ? 1 : 0, v => Tema.HavaDar = v == 1);
        var sehir = new TextBox { Width = 190, Padding = new Thickness(6, 4, 6, 4), Text = HavaVeri.SehirAyari, VerticalContentAlignment = VerticalAlignment.Center };
        var uygula = Dugme("Uygula");
        uygula.Click += async (_, _) => { uygula.IsEnabled = false; await HavaVeri.SehirAyarla(sehir.Text.Trim()); uygula.IsEnabled = true; };
        Satir("Hava için şehir", new StackPanel { Orientation = Orientation.Horizontal, Children = { sehir, uygula } });
        Not("Boş bırakırsan Windows konum servisi kullanılır.");

        Bolum("Sistem");
        var uyg = (App)Application.Current;
        Isaret("Windows açılışında başlat", Sistem.Acilista, v => Task.Run(() => { try { Sistem.Acilista = v; } catch { } }));
        Isaret("Windows görev çubuğunu gizle", uyg.CubukGizli, v => { if (v != uyg.CubukGizli) uyg.CubukDegis(); });
        Isaret("Klasörleri Windows Gezgini yerine Dosyalar ile aç", Sistem.GezginYerine, v => { try { Sistem.GezginYerine = v; } catch { } });
        Not("Masaüstünden ve diğer programlardan açılan klasörler kendi dosya gezginimizde açılır. Win+E yine Windows Gezgini'ni açar. Kapatınca her şey eski hâline döner.", 26);
        Not($"Sürüm {GetType().Assembly.GetName().Version?.ToString(3)}  ·  ayarlar ve sabitlenenler exe'nin yanındaki dosyalarda durur.");
    }

    void Bolum(string ad) => p.Children.Add(new TextBlock { Text = ad, FontSize = 16, FontWeight = FontWeights.SemiBold, Margin = new Thickness(0, 16, 0, 6) });
    void Not(string m, double sol = 170) => p.Children.Add(new TextBlock { Text = m, FontSize = 11, Opacity = .6, Margin = new Thickness(sol, 0, 0, 4), TextWrapping = TextWrapping.Wrap });

    void Satir(string ad, UIElement icerik)
    {
        var d = new DockPanel { Margin = new Thickness(0, 5, 0, 5) };
        d.Children.Add(new TextBlock { Text = ad, Width = 170, VerticalAlignment = VerticalAlignment.Center, Opacity = .85 });
        d.Children.Add(icerik);
        p.Children.Add(d);
    }

    Button Dugme(string ad) => new()
    {
        Content = ad, Style = (Style)FindResource("Dugme"), Padding = new Thickness(14, 6, 14, 6), Margin = new Thickness(8, 0, 0, 0),
        Background = new SolidColorBrush(Color.FromArgb(0x30, 255, 255, 255)), Foreground = Brushes.White,
    };

    /// deger: seçeneklerin saklanan değerleri (verilmezse sıra numarası).
    void Secenek(string ad, string[] secenekler, int secili, Action<int> ata, int[]? deger = null)
    {
        var g = new WrapPanel { MaxWidth = 340, HorizontalAlignment = HorizontalAlignment.Left };
        for (int i = 0; i < secenekler.Length; i++)
        {
            int n = deger?[i] ?? i;
            var r = new RadioButton { Content = secenekler[i], Style = (Style)FindResource("Secenek"), GroupName = ad, IsChecked = n == secili, MinWidth = 76, Margin = new Thickness(0, 2, 6, 2) };
            r.Click += (_, _) => { ata(n); Tema.Uygula(); };
            g.Children.Add(r);
        }
        Satir(ad, g);
    }

    void Isaret(string ad, bool acik_, Action<bool> ata)
    {
        var c = new CheckBox { Content = ad, IsChecked = acik_, Foreground = Brushes.White, Margin = new Thickness(0, 6, 0, 6), VerticalContentAlignment = VerticalAlignment.Center };
        c.Click += (_, _) => ata(c.IsChecked == true);
        p.Children.Add(c);
    }

    /// Tek satırlık soru penceresi (klasör adı); vazgeçilirse null.
    public static string? Sor(string baslik, string deger)
    {
        var kutu = new TextBox { Text = deger, Width = 260, Padding = new Thickness(6, 5, 6, 5) };
        var tamam = new Button { Content = "Tamam", IsDefault = true, Padding = new Thickness(18, 5, 18, 5), Margin = new Thickness(8, 0, 0, 0) };
        var w = new Window
        {
            Title = baslik, SizeToContent = SizeToContent.WidthAndHeight, Topmost = true, ShowInTaskbar = false,
            Content = new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(18), Children = { kutu, tamam } },
        };
        Koyu(w);
        bool ok = false;
        tamam.Click += (_, _) => { ok = true; w.Close(); };
        w.Loaded += (_, _) => { w.Activate(); kutu.SelectAll(); kutu.Focus(); };
        w.ShowDialog();
        return ok && kutu.Text.Trim() != "" ? kutu.Text.Trim() : null;
    }
}
