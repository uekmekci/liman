"""takilma.txt / hata.txt içindeki "yığın: modül+adres ..." satırlarını işlev adlarına çevirir.

Kullanım:  python arac/yigin_coz.py <WinBarDesktop.exe> [takilma.txt]     (dosya verilmezse standart girdi)
Exe'nin yanında aynı derlemenin .pdb dosyası olmalı (yayında: yayin/semboller/<sürüm>/). Windows kitaplıklarında yalnız dışa açık adlar görünür
ve yalnız yığın bu bilgisayarda alındıysa doğrudur.
"""
import ctypes, os, re, sys
from ctypes import c_uint32 as U32, c_uint64 as U64, c_void_p as P, c_wchar_p as W

class Sembol(ctypes.Structure):
    _fields_ = [("boy", U32), ("tur", U32), ("ayrik", U64 * 2), ("sira", U32), ("buyukluk", U32), ("taban", U64), ("bayrak", U32), ("deger", U64), ("adres", U64),
                ("yazmac", U32), ("kapsam", U32), ("etiket", U32), ("ad_boyu", U32), ("en_cok", U32), ("ad", ctypes.c_wchar * 1024)]
class Satir(ctypes.Structure):
    _fields_ = [("boy", U32), ("anahtar", P), ("no", U32), ("dosya", W), ("adres", U64)]

d = ctypes.WinDLL("dbghelp")
d.SymLoadModuleExW.restype = U64
d.SymLoadModuleExW.argtypes = [P, P, W, W, U64, U32, P, U32]
d.SymFromAddrW.argtypes = [P, U64, ctypes.POINTER(U64), ctypes.POINTER(Sembol)]
d.SymGetLineFromAddrW64.argtypes = [P, U64, ctypes.POINTER(U32), ctypes.POINTER(Satir)]
S = P(0x5157)
d.SymSetOptions(0x2 | 0x10)  # ad sadeleştir, satır numaraları
d.SymInitializeW(S, None, False)
tabanlar = {}

def taban(modul, exe):
    if modul not in tabanlar:
        yol = exe if modul.lower() == os.path.splitext(os.path.basename(exe))[0].lower() else next(
            (y for u in (".dll", ".exe", ".drv") for y in [os.path.join(os.environ["SystemRoot"], "System32", modul + u)] if os.path.exists(y)), None)
        tabanlar[modul] = d.SymLoadModuleExW(S, None, yol, None, 0x100000000 * (len(tabanlar) + 1), 0, None, 0) if yol else 0
    return tabanlar[modul]

def coz(parca, exe):
    m = re.fullmatch(r"(.+)\+([0-9a-f]+)", parca)
    b = taban(m.group(1), exe) if m else 0
    if not b: return parca
    a, s, kay, st, k2 = b + int(m.group(2), 16), Sembol(), U64(), Satir(), U32()
    s.boy, s.en_cok, st.boy = 88, 1023, ctypes.sizeof(Satir)  # 88: adı tek harflik özgün yapının boyu
    if not d.SymFromAddrW(S, a, ctypes.byref(kay), ctypes.byref(s)): return parca
    ad = re.sub(r"^WinBarDesktop::|::h[0-9a-f]{16}$", "", s.ad)
    return ad + (f" ({os.path.basename(st.dosya)}:{st.no})" if d.SymGetLineFromAddrW64(S, a, ctypes.byref(k2), ctypes.byref(st)) else "") if m.group(1) in exe else f"{m.group(1)}!{ad}"

if __name__ == "__main__":
    exe = os.path.abspath(sys.argv[1])
    for satir in (open(sys.argv[2], encoding="utf-8", errors="replace") if len(sys.argv) > 2 else sys.stdin):
        m = re.search(r"yığın: (.*)", satir)
        print(satir.rstrip() if not m else satir[:m.start()] + "yığın:\n" + "\n".join("      " + coz(p, exe) for p in m.group(1).split()))
