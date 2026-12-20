using System.Windows.Automation;

namespace WinBarDesktop;

/// Tarayıcı ve Dosya Gezgini penceresindeki sekmeleri erişilebilirlik (UI Automation) üzerinden okur ve seçer.
static class SekmeOku
{
    // shortcut: bilinen sekmeli programlar; başka program eklemek için adını buraya yaz.
    static readonly string[] Programlar = { "chrome", "msedge", "firefox", "brave", "opera", "vivaldi", "explorer" };
    public static bool Sekmeli(string exe) => Programlar.Contains(System.IO.Path.GetFileNameWithoutExtension(exe), StringComparer.OrdinalIgnoreCase);

    /// Yavaş olabilir (büyük sayfalarda saniyeler): arka planda çağır.
    public static List<(string Ad, AutomationElement El)> Oku(IntPtr pencere)
    {
        var l = new List<(string, AutomationElement)>();
        try
        {
            var serit = AutomationElement.FromHandle(pencere).FindFirst(TreeScope.Descendants,
                new PropertyCondition(AutomationElement.ControlTypeProperty, ControlType.Tab));
            if (serit == null) return l;
            foreach (AutomationElement e in serit.FindAll(TreeScope.Descendants, new PropertyCondition(AutomationElement.ControlTypeProperty, ControlType.TabItem)))
                if (e.Current.Name is { Length: > 0 } ad) l.Add((ad, e));
        }
        catch { } // pencere kapandı ya da program erişilebilirlik vermiyor
        return l;
    }

    public static void Sec(AutomationElement e)
    {
        try
        {
            if (e.TryGetCurrentPattern(SelectionItemPattern.Pattern, out var s)) ((SelectionItemPattern)s).Select();
            else if (e.TryGetCurrentPattern(InvokePattern.Pattern, out var i)) ((InvokePattern)i).Invoke();
        }
        catch { }
    }
}
