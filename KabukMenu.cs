using System.IO;
using System.Runtime.InteropServices;
using System.Text.RegularExpressions;
using System.Windows;
using System.Windows.Interop;
using System.Windows.Media;

namespace WinBarDesktop;

/// Windows kabuk eklentilerinin sağ tık komutları (WinRAR, antivirüs, "Gönder", "Yeni"…).
/// Menüyü kabuk doldurur ve komutu kabuk çalıştırır; biz yalnız okuyup kendi menümüzde çizeriz (Windows'un eski görünümlü menüsü açılmaz).
static class KabukMenu
{
    [ComImport, Guid("000214E6-0000-0000-C000-000000000046"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IShellFolder
    {
        [PreserveSig] int ParseDisplayName(IntPtr hwnd, IntPtr pbc, [MarshalAs(UnmanagedType.LPWStr)] string ad, ref uint yenen, out IntPtr pidl, ref uint oznitelik);
        [PreserveSig] int EnumObjects(IntPtr hwnd, int bayrak, out IntPtr liste);
        [PreserveSig] int BindToObject(IntPtr pidl, IntPtr pbc, ref Guid riid, out IntPtr ppv);
        [PreserveSig] int BindToStorage(IntPtr pidl, IntPtr pbc, ref Guid riid, out IntPtr ppv);
        [PreserveSig] int CompareIDs(IntPtr lParam, IntPtr pidl1, IntPtr pidl2);
        [PreserveSig] int CreateViewObject(IntPtr hwnd, ref Guid riid, [MarshalAs(UnmanagedType.IUnknown)] out object? ppv);
        [PreserveSig] int GetAttributesOf(uint adet, [MarshalAs(UnmanagedType.LPArray)] IntPtr[] apidl, ref uint oznitelik);
        [PreserveSig] int GetUIObjectOf(IntPtr hwnd, uint adet, [MarshalAs(UnmanagedType.LPArray)] IntPtr[] apidl, ref Guid riid, IntPtr ayrilmis, [MarshalAs(UnmanagedType.IUnknown)] out object? ppv);
    }

    [ComImport, Guid("000214e4-0000-0000-c000-000000000046"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IContextMenu
    {
        [PreserveSig] int QueryContextMenu(IntPtr hmenu, uint sira, uint ilkKomut, uint sonKomut, uint bayrak);
        [PreserveSig] int InvokeCommand(ref CMINVOKECOMMANDINFOEX bilgi);
        [PreserveSig] int GetCommandString(UIntPtr komut, uint bayrak, IntPtr ayrilmis, IntPtr ad, uint uzunluk);
    }

    // Alt menüleri ("Gönder", "Birlikte aç", "Yeni") kabuk, WM_INITMENUPOPUP iletisi bu arayüzlere gelince doldurur.
    [ComImport, Guid("000214f4-0000-0000-c000-000000000046"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IContextMenu2
    {
        [PreserveSig] int QueryContextMenu(IntPtr hmenu, uint sira, uint ilkKomut, uint sonKomut, uint bayrak);
        [PreserveSig] int InvokeCommand(ref CMINVOKECOMMANDINFOEX bilgi);
        [PreserveSig] int GetCommandString(UIntPtr komut, uint bayrak, IntPtr ayrilmis, IntPtr ad, uint uzunluk);
        [PreserveSig] int HandleMenuMsg(uint ileti, IntPtr wParam, IntPtr lParam);
    }

    [ComImport, Guid("bcfce0a0-ec17-11d0-8d10-00a0c90f2719"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IContextMenu3
    {
        [PreserveSig] int QueryContextMenu(IntPtr hmenu, uint sira, uint ilkKomut, uint sonKomut, uint bayrak);
        [PreserveSig] int InvokeCommand(ref CMINVOKECOMMANDINFOEX bilgi);
        [PreserveSig] int GetCommandString(UIntPtr komut, uint bayrak, IntPtr ayrilmis, IntPtr ad, uint uzunluk);
        [PreserveSig] int HandleMenuMsg(uint ileti, IntPtr wParam, IntPtr lParam);
        [PreserveSig] int HandleMenuMsg2(uint ileti, IntPtr wParam, IntPtr lParam, out IntPtr sonuc);
    }

    [StructLayout(LayoutKind.Sequential)] struct NOKTA { public int X, Y; }

    [StructLayout(LayoutKind.Sequential)]
    struct CMINVOKECOMMANDINFOEX
    {
        public int cbSize; public uint fMask; public IntPtr hwnd, lpVerb;
        [MarshalAs(UnmanagedType.LPStr)] public string? lpParameters, lpDirectory;
        public int nShow; public uint dwHotKey; public IntPtr hIcon;
        [MarshalAs(UnmanagedType.LPStr)] public string? lpTitle;
        public IntPtr lpVerbW;
        [MarshalAs(UnmanagedType.LPWStr)] public string? lpParametersW, lpDirectoryW, lpTitleW;
        public NOKTA ptInvoke;
    }

    [StructLayout(LayoutKind.Sequential)]
    struct MENUITEMINFO
    {
        public int cbSize, fMask, fType, fState; public uint wID;
        public IntPtr hSubMenu, hbmpChecked, hbmpUnchecked, dwItemData, dwTypeData;
        public int cch; public IntPtr hbmpItem;
    }

    [DllImport("shell32", CharSet = CharSet.Unicode)] static extern int SHParseDisplayName(string ad, IntPtr pbc, out IntPtr pidl, uint istenen, out uint gelen);
    [DllImport("shell32")] static extern int SHBindToParent(IntPtr pidl, ref Guid riid, [MarshalAs(UnmanagedType.Interface)] out IShellFolder? ust, out IntPtr sonPidl);
    [DllImport("shell32")] static extern int SHBindToObject(IShellFolder? ust, IntPtr pidl, IntPtr pbc, ref Guid riid, [MarshalAs(UnmanagedType.IUnknown)] out object? ppv);
    [DllImport("shell32")] static extern IntPtr ILFindLastID(IntPtr pidl);
    [DllImport("user32")] static extern IntPtr CreatePopupMenu();
    [DllImport("user32")] static extern bool DestroyMenu(IntPtr hmenu);
    [DllImport("user32")] static extern int GetMenuItemCount(IntPtr hmenu);
    [DllImport("user32", EntryPoint = "GetMenuItemInfoW")] static extern bool GetMenuItemInfo(IntPtr hmenu, uint sira, bool siraylaMi, ref MENUITEMINFO bilgi);
    [DllImport("user32")] static extern bool GetCursorPos(out NOKTA p);

    /// Menüdeki bir satır: Alt doluysa alt menü, değilse Komut çalıştırılır.
    public record Kalem(string Ad, ImageSource? Simge, int Komut, List<Kalem>? Alt, bool Ayrac, bool Etkin, bool Isaretli);

    // Kendi menümüzde zaten olan (ya da kabuğun görünümü olmadan çalışmayan) komutlar: iki kez görünmesin.
    static readonly HashSet<string> atla = new(StringComparer.OrdinalIgnoreCase)
        { "open", "cut", "copy", "paste", "delete", "rename", "properties", "copyaspath", "openas", "view", "arrange", "groupby", "refresh", "undo", "redo" };

    /// Açık bir kabuk menüsü: kalemler okunmuştur, komut çalıştırılabilsin diye menü nesnesi Dispose'a kadar yaşar.
    public sealed class Oturum : IDisposable
    {
        internal object? nesne; internal IntPtr hmenu, hwnd; internal List<IntPtr> pidller = new(); internal string? dizin;
        public List<Kalem> Kalemler = new();

        public void Calistir(int komut)
        {
            if (nesne is not IContextMenu menu) return;
            try
            {
                GetCursorPos(out var p);
                var bilgi = new CMINVOKECOMMANDINFOEX
                {
                    cbSize = Marshal.SizeOf<CMINVOKECOMMANDINFOEX>(), fMask = 0x4000 /* UNICODE */ | 0x20000000 /* PTINVOKE */, hwnd = hwnd,
                    lpVerb = komut - 1, lpVerbW = komut - 1, nShow = 1, lpDirectory = dizin, lpDirectoryW = dizin, ptInvoke = p,
                };
                menu.InvokeCommand(ref bilgi);
            }
            catch { } // bozuk bir kabuk eklentisi gezgini düşürmesin
        }

        public void Dispose()
        {
            if (hmenu != IntPtr.Zero) DestroyMenu(hmenu);
            hmenu = IntPtr.Zero;
            foreach (var pidl in pidller) Marshal.FreeCoTaskMem(pidl);
            pidller.Clear();
            try { if (nesne != null) Marshal.FinalReleaseComObject(nesne); } catch { }
            nesne = null;
        }
    }

    /// yollar: aynı klasördeki seçili öğeler; boşsa arkaKlasor'ün boş alan menüsü. genis: Shift ile gelen ek komutlar.
    public static Oturum? Ac(Window pencere, IReadOnlyList<string> yollar, string? arkaKlasor, bool genis)
    {
        var o = new Oturum { hwnd = new WindowInteropHelper(pencere).Handle, dizin = arkaKlasor };
        try
        {
            Guid iidMenu = typeof(IContextMenu).GUID, iidKlasor = typeof(IShellFolder).GUID;
            if (yollar.Count > 0)
            {
                // Kabuk menüsü tek klasörün öğeleri için kurulur: ilk öğeyle aynı klasörde olmayanlar (arama sonuçları) dışarıda kalır.
                o.dizin = Path.GetDirectoryName(yollar[0].TrimEnd('\\'));
                IShellFolder? ust = null;
                var cocuklar = new List<IntPtr>();
                foreach (var y in yollar.Where(y => string.Equals(Path.GetDirectoryName(y.TrimEnd('\\')), o.dizin, StringComparison.OrdinalIgnoreCase)))
                {
                    if (SHParseDisplayName(y, IntPtr.Zero, out var pidl, 0, out _) != 0) continue;
                    o.pidller.Add(pidl);
                    if (ust != null) { cocuklar.Add(ILFindLastID(pidl)); continue; }
                    if (SHBindToParent(pidl, ref iidKlasor, out ust, out var son) != 0 || ust == null) { o.Dispose(); return null; }
                    cocuklar.Add(son);
                }
                if (ust == null || ust.GetUIObjectOf(o.hwnd, (uint)cocuklar.Count, cocuklar.ToArray(), ref iidMenu, IntPtr.Zero, out o.nesne) != 0) { o.Dispose(); return null; }
            }
            else
            {
                if (arkaKlasor == null || SHParseDisplayName(arkaKlasor, IntPtr.Zero, out var pidl, 0, out _) != 0) return null;
                o.pidller.Add(pidl);
                if (SHBindToObject(null, pidl, IntPtr.Zero, ref iidKlasor, out var klasor) != 0 || klasor is not IShellFolder kf
                    || kf.CreateViewObject(o.hwnd, ref iidMenu, out o.nesne) != 0) { o.Dispose(); return null; }
            }
            if (o.nesne is not IContextMenu menu) { o.Dispose(); return null; }
            o.hmenu = CreatePopupMenu();
            // 0x4 CMF_EXPLORE, 0x100 CMF_EXTENDEDVERBS
            if (menu.QueryContextMenu(o.hmenu, 0, 1, 0x7FFF, 0x4 | (genis ? 0x100u : 0)) < 0) { o.Dispose(); return null; }
            o.Kalemler = Oku(o.hmenu, o.nesne, 0);
            return o;
        }
        catch { o.Dispose(); return null; }
    }

    static List<Kalem> Oku(IntPtr hmenu, object nesne, int derinlik)
    {
        var liste = new List<Kalem>();
        var tampon = Marshal.AllocCoTaskMem(1040);
        try
        {
            int adet = GetMenuItemCount(hmenu);
            for (uint i = 0; i < adet; i++)
            {
                // MIIM_STATE 1, ID 2, SUBMENU 4, STRING 0x40, BITMAP 0x80, FTYPE 0x100
                var mi = new MENUITEMINFO { cbSize = Marshal.SizeOf<MENUITEMINFO>(), fMask = 0x1C7, dwTypeData = tampon, cch = 519 };
                Marshal.WriteInt16(tampon, 0);
                if (!GetMenuItemInfo(hmenu, i, true, ref mi)) continue;
                if ((mi.fType & 0x800) != 0) { liste.Add(new Kalem("", null, 0, null, true, true, false)); continue; } // ayraç
                string ad = (Marshal.PtrToStringUni(tampon) ?? "").Split('\t')[0].Trim();
                if (ad == "") continue; // kendi çizen (owner-draw) eklenti satırı: yazısı yok, bizim menüde gösterilemez
                List<Kalem>? alt = null;
                if (mi.hSubMenu != IntPtr.Zero)
                {
                    if (derinlik >= 3) continue;
                    try
                    {
                        if (nesne is IContextMenu3 m3) m3.HandleMenuMsg2(0x117 /* WM_INITMENUPOPUP */, mi.hSubMenu, (IntPtr)i, out _);
                        else if (nesne is IContextMenu2 m2) m2.HandleMenuMsg(0x117, mi.hSubMenu, (IntPtr)i);
                    }
                    catch { }
                    alt = Oku(mi.hSubMenu, nesne, derinlik + 1);
                    if (alt.Count == 0) continue;
                }
                else if (derinlik == 0 && mi.wID is >= 1 and <= 0x7FFF && atla.Contains(Fiil(nesne, mi.wID))) continue;
                // Erişim tuşu: Windows "&", WPF "_" kullanır.
                ad = Regex.Replace(ad.Replace("_", "__"), "&(.)", e => e.Groups[1].Value == "&" ? "&" : "_" + e.Groups[1].Value);
                // 1..11 ve -1: Windows'un hazır/çağrıyla çizilen resimleri, bit eşlem değil.
                var simge = (long)mi.hbmpItem is > 11 or < -1 ? Sistem.BitEslem(mi.hbmpItem) : null;
                liste.Add(new Kalem(ad, simge, (int)mi.wID, alt, false, (mi.fState & 3) == 0, (mi.fState & 8) != 0));
            }
        }
        finally { Marshal.FreeCoTaskMem(tampon); }
        return Derle(liste);
    }

    /// Baştaki, sondaki ve art arda gelen ayraçları atar (süzülen komutlardan artakalanlar).
    public static List<Kalem> Derle(List<Kalem> liste)
    {
        var sonuc = new List<Kalem>();
        foreach (var k in liste)
            if (!k.Ayrac || sonuc.Count > 0 && !sonuc[^1].Ayrac) sonuc.Add(k);
        if (sonuc.Count > 0 && sonuc[^1].Ayrac) sonuc.RemoveAt(sonuc.Count - 1);
        return sonuc;
    }

    static string Fiil(object nesne, uint komut)
    {
        var tampon = Marshal.AllocCoTaskMem(520);
        try
        {
            Marshal.WriteInt16(tampon, 0);
            return ((IContextMenu)nesne).GetCommandString((UIntPtr)(komut - 1), 4 /* GCS_VERBW */, IntPtr.Zero, tampon, 260) == 0 ? Marshal.PtrToStringUni(tampon) ?? "" : "";
        }
        catch { return ""; }
        finally { Marshal.FreeCoTaskMem(tampon); }
    }
}
