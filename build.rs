//! Exe kaynakları (simge, bildirim, sürüm bilgisi): .res dosyası elle üretilir, rc.exe gerekmez.
use std::{env, fs, path::Path};

fn u16s(s: &str) -> Vec<u8> { s.encode_utf16().chain([0]).flat_map(|c| c.to_le_bytes()).collect() }
fn hizala(v: &mut Vec<u8>) { while v.len() % 4 != 0 { v.push(0) } }

fn kaynak(tur: u16, ad: u16, veri: &[u8]) -> Vec<u8> {
    let mut v = Vec::new();
    v.extend((veri.len() as u32).to_le_bytes());
    v.extend(32u32.to_le_bytes());
    for k in [0xFFFF, tur, 0xFFFF, ad] { v.extend((k as u16).to_le_bytes()) }
    v.extend(0u32.to_le_bytes()); // veri sürümü
    v.extend(0x1030u16.to_le_bytes());
    v.extend(0x041Fu16.to_le_bytes()); // Türkçe
    v.extend([0u8; 8]);
    v.extend(veri);
    hizala(&mut v);
    v
}
/// Sürüm bilgisi düğümü: uzunluk, değer uzunluğu, tür, ad, değer, çocuklar.
fn dugum(ad: &str, deger: &[u8], metin: bool, cocuk: &[Vec<u8>]) -> Vec<u8> {
    let mut v = vec![0u8; 2];
    v.extend(((if metin { deger.len() / 2 } else { deger.len() }) as u16).to_le_bytes());
    v.extend((metin as u16).to_le_bytes());
    v.extend(u16s(ad));
    hizala(&mut v);
    v.extend(deger);
    for c in cocuk { hizala(&mut v); v.extend(c) }
    let n = v.len() as u16;
    v[..2].copy_from_slice(&n.to_le_bytes());
    v
}

fn main() {
    println!("cargo:rerun-if-changed=simge.ico");
    println!("cargo:rerun-if-changed=uygulama.manifest");
    println!("cargo:rerun-if-env-changed=CARGO_PKG_VERSION");
    let ico = fs::read("simge.ico").expect("simge.ico");
    let mut r = kaynak(0, 0, &[]);
    r[4..8].copy_from_slice(&32u32.to_le_bytes());
    r[20..].fill(0);
    // simgeler + grup
    let n = u16::from_le_bytes([ico[4], ico[5]]);
    let mut grup = ico[..6].to_vec();
    for i in 0..n as usize {
        let e = &ico[6 + i * 16..22 + i * 16];
        let (boy, yer) = (u32::from_le_bytes(e[8..12].try_into().unwrap()) as usize, u32::from_le_bytes(e[12..16].try_into().unwrap()) as usize);
        r.extend(kaynak(3, i as u16 + 1, &ico[yer..yer + boy]));
        grup.extend(&e[..12]);
        grup.extend((i as u16 + 1).to_le_bytes());
    }
    r.extend(kaynak(14, 1, &grup));
    r.extend(kaynak(24, 1, &fs::read("uygulama.manifest").expect("bildirim")));
    // sürüm
    let s = env::var("CARGO_PKG_VERSION").unwrap();
    let p: Vec<u32> = s.split('.').map(|x| x.parse().unwrap_or(0)).chain([0, 0, 0, 0]).take(4).collect();
    let (ms, ls) = (p[0] << 16 | p[1], p[2] << 16 | p[3]);
    let sabit: Vec<u8> = [0xFEEF_04BDu32, 0x1_0000, ms, ls, ms, ls, 0x3F, 0, 0x4_0004, 1, 0, 0, 0].iter().flat_map(|x| x.to_le_bytes()).collect();
    let yazi = |a: &str, d: &str| dugum(a, &u16s(d), true, &[]);
    let tablo = dugum("041F04B0", &[], true, &[yazi("CompanyName", "uekmekci"), yazi("FileDescription", "Win Bar Desktop"), yazi("FileVersion", &s), yazi("InternalName", "WinBarDesktop"), yazi("LegalCopyright", "MIT"), yazi("OriginalFilename", "WinBarDesktop.exe"), yazi("ProductName", "Win Bar Desktop"), yazi("ProductVersion", &s)]);
    let v = dugum("VS_VERSION_INFO", &sabit, false, &[dugum("StringFileInfo", &[], true, &[tablo]), dugum("VarFileInfo", &[], true, &[dugum("Translation", &[0x1F, 0x04, 0xB0, 0x04], false, &[])])]);
    r.extend(kaynak(16, 1, &v));
    let y = Path::new(&env::var("OUT_DIR").unwrap()).join("kaynak.res");
    fs::write(&y, r).unwrap();
    println!("cargo:rustc-link-arg-bins={}", y.display());
    println!("cargo:rustc-link-arg-bins=/MANIFEST:NO");
    // yalnız gerektiğinde yüklenen kitaplıklar: her süreç hepsini açılışta yüklemesin
    for d in ["winhttp", "wlanapi", "mpr", "netapi32", "setupapi", "cfgmgr32", "mf", "mfplat", "propsys", "wtsapi32", "powrprof", "imm32", "crypt32", "secur32", "bluetoothapis", "dxva2", "uiautomationcore"] { println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{d}.dll") }
    println!("cargo:rustc-link-arg-bins=/IGNORE:4199");
    // DLL yalnız System32'den: exe İndirilenler'deyken yanına düşmüş bir dxgi.dll yüklenmesin
    println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    // ağdan / USB'den çalışırken bağlantı koparsa süreç çökmesin: exe belleğe alınır
    println!("cargo:rustc-link-arg-bins=/SWAPRUN:NET");
    println!("cargo:rustc-link-arg-bins=/SWAPRUN:CD");
    println!("cargo:rustc-link-arg-bins=delayimp.lib");
}
