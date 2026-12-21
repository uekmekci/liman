using System.IO;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Interop;

namespace WinBarDesktop;

/// Windows'un kendi sağ tık menüsü (7-Zip, antivirüs, "Gönder", "Birlikte aç", "Yeni" gibi eklentilerle birlikte).
/// Menüyü kabuk doldurur ve seçilen komutu kabuk çalıştırır; biz yalnız gösteririz.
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

    // Alt menüleri ("Gönder", "Birlikte aç", "Yeni") kabuk, menü açılırken bu arayüzlere gelen iletilerle doldurur.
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

    [DllImport("shell32", CharSet = CharSet.Unicode)] static extern int SHParseDisplayName(string ad, IntPtr pbc, out IntPtr pidl, uint istenen, out uint gelen);
    [DllImport("shell32")] static extern int SHBindToParent(IntPtr pidl, ref Guid riid, [MarshalAs(UnmanagedType.Interface)] out IShellFolder? ust, out IntPtr sonPidl);
    [DllImport("shell32")] static extern int SHBindToObject(IShellFolder? ust, IntPtr pidl, IntPtr pbc, ref Guid riid, [MarshalAs(UnmanagedType.IUnknown)] out object? ppv);
    [DllImport("shell32")] static extern IntPtr ILFindLastID(IntPtr pidl);
    [DllImport("user32")] static extern IntPtr CreatePopupMenu();
    [DllImport("user32")] static extern bool DestroyMenu(IntPtr hmenu);
    [DllImport("user32")] static extern int TrackPopupMenuEx(IntPtr hmenu, uint bayrak, int x, int y, IntPtr hwnd, IntPtr tpm);
    [DllImport("user32")] static extern bool GetCursorPos(out NOKTA p);

    /// Menüyü fare konumunda gösterir. yollar: aynı klasördeki seçili öğeler; boşsa arkaKlasor'ün boş alan menüsü.
    /// genis: Shift ile açılan uzun menü. Dönüş: bizim yapmamız gereken fiil ("rename": kabuğun görünümü olmadan çalışmaz) ya da null.
    public static string? Goster(Window pencere, IReadOnlyList<string> yollar, string? arkaKlasor, bool genis)
    {
        IntPtr hwnd = new WindowInteropHelper(pencere).Handle, hmenu = IntPtr.Zero;
        var pidller = new List<IntPtr>();
        try
        {
            Guid iidMenu = typeof(IContextMenu).GUID, iidKlasor = typeof(IShellFolder).GUID;
            object? nesne;
            string? dizin = arkaKlasor;
            if (yollar.Count > 0)
            {
                // Kabuk menüsü tek klasörün öğeleri için kurulur: ilk öğeyle aynı klasörde olmayanlar (arama sonuçları) dışarıda kalır.
                dizin = Path.GetDirectoryName(yollar[0].TrimEnd('\\'));
                IShellFolder? ust = null;
                var cocuklar = new List<IntPtr>();
                foreach (var y in yollar.Where(y => string.Equals(Path.GetDirectoryName(y.TrimEnd('\\')), dizin, StringComparison.OrdinalIgnoreCase)))
                {
                    if (SHParseDisplayName(y, IntPtr.Zero, out var pidl, 0, out _) != 0) continue;
                    pidller.Add(pidl);
                    if (ust != null) { cocuklar.Add(ILFindLastID(pidl)); continue; }
                    if (SHBindToParent(pidl, ref iidKlasor, out ust, out var son) != 0 || ust == null) return null;
                    cocuklar.Add(son);
                }
                if (ust == null || ust.GetUIObjectOf(hwnd, (uint)cocuklar.Count, cocuklar.ToArray(), ref iidMenu, IntPtr.Zero, out nesne) != 0) return null;
            }
            else
            {
                if (arkaKlasor == null || SHParseDisplayName(arkaKlasor, IntPtr.Zero, out var pidl, 0, out _) != 0) return null;
                pidller.Add(pidl);
                if (SHBindToObject(null, pidl, IntPtr.Zero, ref iidKlasor, out var klasor) != 0 || klasor is not IShellFolder kf) return null;
                if (kf.CreateViewObject(hwnd, ref iidMenu, out nesne) != 0) return null;
            }
            if (nesne is not IContextMenu menu) return null;
            hmenu = CreatePopupMenu();
            // 0x4 CMF_EXPLORE, 0x10 CMF_CANRENAME, 0x100 CMF_EXTENDEDVERBS
            if (menu.QueryContextMenu(hmenu, 0, 1, 0x7FFF, 0x4 | 0x10 | (genis ? 0x100u : 0)) < 0) return null;

            var menu2 = nesne as IContextMenu2;
            var menu3 = nesne as IContextMenu3;
            IntPtr Kanca(IntPtr h, int ileti, IntPtr w, IntPtr l, ref bool islendi)
            {
                // WM_INITMENUPOPUP, WM_DRAWITEM, WM_MEASUREITEM, WM_MENUCHAR
                if (ileti is not (0x117 or 0x2B or 0x2C or 0x120) || menu2 == null && menu3 == null) return IntPtr.Zero;
                IntPtr sonuc = IntPtr.Zero;
                try { if (menu3 != null) menu3.HandleMenuMsg2((uint)ileti, w, l, out sonuc); else menu2!.HandleMenuMsg((uint)ileti, w, l); } catch { }
                islendi = true;
                return ileti is 0x2B or 0x2C ? 1 : sonuc;
            }
            var kaynak = HwndSource.FromHwnd(hwnd);
            GetCursorPos(out var p);
            int komut;
            kaynak?.AddHook(Kanca);
            try { komut = TrackPopupMenuEx(hmenu, 0x100 /* TPM_RETURNCMD */ | 0x2 /* TPM_RIGHTBUTTON */, p.X, p.Y, hwnd, IntPtr.Zero); }
            finally { kaynak?.RemoveHook(Kanca); }
            if (komut <= 0) return null;

            string fiil = "";
            var tampon = Marshal.AllocCoTaskMem(520);
            try { Marshal.WriteInt16(tampon, 0); if (menu.GetCommandString((UIntPtr)(uint)(komut - 1), 4 /* GCS_VERBW */, IntPtr.Zero, tampon, 260) == 0) fiil = Marshal.PtrToStringUni(tampon) ?? ""; }
            catch { }
            finally { Marshal.FreeCoTaskMem(tampon); }
            if (fiil.Equals("rename", StringComparison.OrdinalIgnoreCase)) return "rename";

            var bilgi = new CMINVOKECOMMANDINFOEX
            {
                cbSize = Marshal.SizeOf<CMINVOKECOMMANDINFOEX>(), fMask = 0x4000 /* UNICODE */ | 0x20000000 /* PTINVOKE */, hwnd = hwnd,
                lpVerb = komut - 1, lpVerbW = komut - 1, nShow = 1, lpDirectory = dizin, lpDirectoryW = dizin, ptInvoke = p,
            };
            menu.InvokeCommand(ref bilgi);
            return null;
        }
        catch { return null; } // bozuk bir kabuk eklentisi gezgini düşürmesin
        finally
        {
            if (hmenu != IntPtr.Zero) DestroyMenu(hmenu);
            foreach (var pidl in pidller) Marshal.FreeCoTaskMem(pidl);
        }
    }
}
