using System.Collections.Specialized;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Media;

namespace WinBarDesktop;

/// Karo görünümünün paneli: eşit boylu karoları satırlara dizer ve yalnız ekrandaki satırların karolarını üretir.
/// (WPF'in sarmal paneli hepsini birden üretir; binlerce dosyalı klasörde pencere saniyelerce donar.)
public class KaroPanel : VirtualizingPanel, IScrollInfo
{
    public const double En = 132, Boy = 156;
    double kayma, kapsam, gorunum;
    int sutun = 1;

    public static int SutunSayisi(double en) => Math.Max(1, (int)(en / En));

    /// Üretilecek öğelerin ilk ve son sırası: görünen satırlar, artı üstte ve altta birer satır (ok tuşlarıyla gezinirken
    /// komşu satır hazır olsun). Öğe yoksa (0, -1).
    public static (int Ilk, int Son) Aralik(double kayma, double gorunum, int sutun, int adet)
    {
        int ilk = Math.Max(0, (int)(kayma / Boy) - 1) * sutun, son = Math.Min(adet - 1, ((int)((kayma + gorunum) / Boy) + 2) * sutun - 1);
        return ilk > son ? (0, -1) : (ilk, son);
    }

    protected override Size MeasureOverride(Size uygun)
    {
        int adet = ItemsControl.GetItemsOwner(this)?.Items.Count ?? 0;
        double en = double.IsInfinity(uygun.Width) ? En * 6 : uygun.Width, boy = double.IsInfinity(uygun.Height) ? Boy * 4 : uygun.Height;
        sutun = SutunSayisi(en);
        double yeniKapsam = Math.Ceiling(adet / (double)sutun) * Boy, yeniKayma = Math.Max(0, Math.Min(kayma, yeniKapsam - boy));
        if (yeniKapsam != kapsam || boy != gorunum || yeniKayma != kayma)
        {
            (kapsam, gorunum, kayma) = (yeniKapsam, boy, yeniKayma);
            ScrollOwner?.InvalidateScrollInfo();
        }
        var cocuklar = InternalChildren; // üreteç ancak buna erişilince hazır olur
        var uretec = ItemContainerGenerator;
        if (uretec == null) return new Size(en, boy);
        var (ilk, son) = Aralik(kayma, gorunum, sutun, adet);
        for (int i = cocuklar.Count - 1; i >= 0; i--) // görünmeyenleri bırak
        {
            int sira = uretec.IndexFromGeneratorPosition(new GeneratorPosition(i, 0));
            if (sira < ilk || sira > son) { uretec.Remove(new GeneratorPosition(i, 0), 1); RemoveInternalChildRange(i, 1); }
        }
        if (son >= ilk)
        {
            var bas = uretec.GeneratorPositionFromIndex(ilk);
            int cocukSira = bas.Offset == 0 ? bas.Index : bas.Index + 1;
            using (uretec.StartAt(bas, GeneratorDirection.Forward, true))
                for (int i = ilk; i <= son; i++, cocukSira++)
                {
                    if (uretec.GenerateNext(out bool yeni) is not UIElement c) break;
                    if (yeni)
                    {
                        if (cocukSira >= cocuklar.Count) AddInternalChild(c); else InsertInternalChild(cocukSira, c);
                        uretec.PrepareItemContainer(c);
                    }
                    c.Measure(new Size(en / sutun, Boy));
                }
        }
        return new Size(en, boy);
    }

    protected override Size ArrangeOverride(Size son)
    {
        var uretec = ItemContainerGenerator;
        double hucre = son.Width / sutun; // artan genişlik sütunlara eşit dağılır
        for (int i = 0; i < InternalChildren.Count; i++)
        {
            int sira = uretec.IndexFromGeneratorPosition(new GeneratorPosition(i, 0));
            InternalChildren[i].Arrange(new Rect(sira % sutun * hucre, sira / sutun * Boy - kayma, hucre, Boy));
        }
        return son;
    }

    protected override void OnItemsChanged(object sender, ItemsChangedEventArgs e)
    {
        if (e.Action is NotifyCollectionChangedAction.Remove or NotifyCollectionChangedAction.Replace or NotifyCollectionChangedAction.Move)
            RemoveInternalChildRange(e.Position.Index, e.ItemUICount);
        else if (e.Action == NotifyCollectionChangedAction.Reset && InternalChildren.Count > 0)
            RemoveInternalChildRange(0, InternalChildren.Count); // liste değişti: eski karolar gitsin
    }

    // Klavyeyle ya da yazarak bulunan öğe üretilmemiş olabilir: satırını görünür yap.
    protected override void BringIndexIntoView(int sira) => SatiriGoster(sira);

    void SatiriGoster(int sira)
    {
        double ust = sira / sutun * Boy;
        if (ust < kayma) SetVerticalOffset(ust);
        else if (ust + Boy > kayma + gorunum) SetVerticalOffset(ust + Boy - gorunum);
    }

    // ---------- kaydırma (yalnız dikey)
    public ScrollViewer? ScrollOwner { get; set; }
    public bool CanVerticallyScroll { get; set; }
    public bool CanHorizontallyScroll { get; set; }
    public double ExtentWidth => ActualWidth;
    public double ViewportWidth => ActualWidth;
    public double HorizontalOffset => 0;
    public double ExtentHeight => kapsam;
    public double ViewportHeight => gorunum;
    public double VerticalOffset => kayma;

    public void SetVerticalOffset(double y)
    {
        y = Math.Max(0, Math.Min(y, kapsam - gorunum));
        if (y == kayma) return;
        kayma = y;
        ScrollOwner?.InvalidateScrollInfo();
        InvalidateMeasure();
    }

    public void SetHorizontalOffset(double x) { }
    public void LineUp() => SetVerticalOffset(kayma - 40);
    public void LineDown() => SetVerticalOffset(kayma + 40);
    public void PageUp() => SetVerticalOffset(kayma - gorunum);
    public void PageDown() => SetVerticalOffset(kayma + gorunum);
    public void MouseWheelUp() => SetVerticalOffset(kayma - Boy * .75);
    public void MouseWheelDown() => SetVerticalOffset(kayma + Boy * .75);
    public void LineLeft() { }
    public void LineRight() { }
    public void PageLeft() { }
    public void PageRight() { }
    public void MouseWheelLeft() { }
    public void MouseWheelRight() { }

    public Rect MakeVisible(Visual gorsel, Rect dikdortgen)
    {
        for (int i = 0; i < InternalChildren.Count; i++)
            if (InternalChildren[i] == gorsel || InternalChildren[i].IsAncestorOf(gorsel))
            {
                SatiriGoster(ItemContainerGenerator.IndexFromGeneratorPosition(new GeneratorPosition(i, 0)));
                break;
            }
        return dikdortgen;
    }
}
