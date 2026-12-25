param([string]$exe, [string]$cikti = 'cikti', [string]$bolum = 'ilk,kullan,yakala,dosya,yasam,yuk,guncelle,kaldir', [int]$en = 1366, [int]$boy = 768, [int]$olcek = 0, [string]$eski = '')
# Programı baştan sona GERÇEK fare, klavye ve görev çubuğuyla dener: ilk açılış, her pencere, dosya işleri, ekran görüntüsü, çökmeler, eski sürümden geçiş, kaldırma.
# Windows'un ayarlarını değiştirir, süreçleri öldürür: yalnız atılacak bir makinede (GitHub Actions) çalışır.
if (-not $env:GITHUB_ACTIONS) { 'Bu deneme yalnız atılacak bir sanal makinede çalışır.'; exit 2 }
$ErrorActionPreference = 'Continue'
Add-Type -Path "$PSScriptRoot\Uzak.cs" -ReferencedAssemblies System.Drawing, System.Management, System.Core, UIAutomationClient, UIAutomationTypes, WindowsBase
Add-Type -AssemblyName System.Windows.Forms
New-Item -ItemType Directory -Force $cikti | Out-Null; $cikti = (Resolve-Path $cikti).Path
[U]::Baslat($cikti)
$gecen = 0; $kalanlar = New-Object System.Collections.ArrayList
function Yaz($s) { [U]::Yaz($s) }
function Bekle([int]$ms) { Start-Sleep -Milliseconds $ms }
function Resim($ad) { [U]::Resim($ad) }
# Blok, çağrılan işlevin değişkenlerini de görür: buradaki adlar bu yüzden alt çizgili.
function Adim([string]$__ad, [scriptblock]$__is) { Get-Process wsl -ErrorAction SilentlyContinue | Stop-Process -Force; [U]::adim = $__ad; Yaz "== $__ad"; try { & $__is } catch { [void]$kalanlar.Add("$__ad (betik): $($_.Exception.Message)"); Yaz "  BETİK HATASI $($_.Exception.Message) satır $($_.InvocationInfo.ScriptLineNumber)" } }
# Koşul en çok $__sn saniyede gerçekleşmeli; ne kadar sürdüğü yazılır.
function Olsun([string]$__ne, [double]$__sn, [scriptblock]$__k) {
  $__s = [Diagnostics.Stopwatch]::StartNew(); $__o = $false
  do { try { $__o = [bool](& $__k) } catch { $__o = $false }; if ($__o) { break }; Start-Sleep -Milliseconds 40 } while ($__s.Elapsed.TotalSeconds -lt $__sn)
  if ($__o) { $script:gecen++; Yaz "  TAMAM  $__ne ($($__s.ElapsedMilliseconds) ms)" } else { [void]$kalanlar.Add("$([U]::adim): $__ne"); Yaz "  OLMADI $__ne"; Resim "olmadi $__ne" }
}
function Tikla($pen, $ad, $d = 'sol') { [void][U]::Tikla($pen, $ad, $d) }
function Acik($p) { [U]::Var($p) }
function Pencereler { ([U]::Pencereler($false) | ForEach-Object { "$_" }) -join ' ; ' }
function Kucult { (New-Object -ComObject Shell.Application).MinimizeAll(); Bekle 900 }
$BAR = 'Win Bar Desktop'
$o = Get-CimInstance Win32_OperatingSystem; $yapi = [int]$o.BuildNumber
Yaz "$($o.Caption) $($o.Version) $env:PROCESSOR_ARCHITECTURE cekirdek=$env:NUMBER_OF_PROCESSORS dil=$((Get-Culture).Name) defender=$((Get-MpComputerStatus -ErrorAction SilentlyContinue).RealTimeProtectionEnabled)"

Adim 'hazırlık' {
  # Windows 11 makinesi ilk kurulumunu bitirmemiş: karşılama sayfası, Başlat menüsü ve konsol önümüzden çekilsin, Explorer yeniden başlayınca gizlilik sayfası gelmesin
  $h = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\OOBE'; New-Item $h -Force | Out-Null; Set-ItemProperty $h DisablePrivacyExperience 1 -Type DWord
  # makinenin kendi WSL kurulum penceresi denemenin ortasında açılıp klavyeyi alıyor: hiç açılamasın
  $w = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\wsl.exe'; New-Item $w -Force | Out-Null; Set-ItemProperty $w Debugger "$env:WINDIR\System32\systray.exe"
  Get-Process WWAHost, UserOOBEBroker, CloudExperienceHostBroker, SystemSettings, wsl -ErrorAction SilentlyContinue | Stop-Process -Force
  Yaz "  ekran: $([U]::Cozunurluk($en, $boy))"
  if ($olcek) { Yaz "  olcek +$olcek : $([U]::Olcek($olcek))" }
  # PrtScn sorusu yalnız ilk açılış denenirken gelsin
  if ($bolum -notmatch 'ilk') { Set-ItemProperty 'HKCU:\Control Panel\Keyboard' PrintScreenKeyForSnippingEnabled 0 -Type DWord }
  [U]::Tus('esc'); Kucult; Bekle 800
  Yaz "  çubuk durumu=$([U]::CubukDurum()) alan=$([U]::Alan())"; Resim 'once'
  Yaz "  açık pencereler: $(([U]::Butun() | ForEach-Object { $_.sinif + ' ' + $_ }) -join ' ; ')"
}
$script:ilkDurum = [U]::CubukDurum()
# Türkçe harf, kesme, & ve % içeren klasör: indirilen exe gerçek hayatta böyle yerlerde durur
$ev = "C:\Uğur'un İndirdikleri & %50"; New-Item -ItemType Directory -Force $ev | Out-Null; Copy-Item $exe $ev; $pdb = [IO.Path]::ChangeExtension($exe, 'pdb'); if (Test-Path $pdb) { Copy-Item $pdb $ev }
$wbd = Join-Path $ev 'WinBarDesktop.exe'
function Baslat-Kabuk($arg) { if ($arg) { Start-Process -FilePath $wbd -ArgumentList $arg } else { Start-Process -FilePath $wbd } }
function Kos($arg) { $i = New-Object Diagnostics.ProcessStartInfo $wbd, $arg; $i.UseShellExecute = $false; $i.RedirectStandardOutput = $true; $i.StandardOutputEncoding = [Text.Encoding]::UTF8; $p = [Diagnostics.Process]::Start($i); $m = $p.StandardOutput.ReadToEndAsync(); if (-not $p.WaitForExit(60000)) { $p.Kill(); return 'SÜRE DOLDU' }; $m.Result.Trim() }
function Kabuk-Hazir { Olsun 'bar göründü' 15 { Acik $BAR }; Olsun 'saat göründü' 15 { Acik 'Saat' }; Olsun 'hava kartı göründü' 15 { Acik 'Hava' } }
function Soruyu-Yanitla { Olsun 'görev çubuğu sorusu geldi' 12 { [U]::OgeVar('Soru', 'Böyle kalsın') }; Bekle 400; Resim 'soru'; Tikla 'Soru' 'Böyle kalsın'; Olsun 'soru kapandı' 4 { -not (Acik 'Soru') } }
function Acilis-Kaydi { $g = Get-ScheduledTask -TaskName WinBarDesktop -ErrorAction SilentlyContinue; if ($g) { "$($g.Actions[0].Execute)" } else { "$((Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Run -Name WinBarDesktop -ErrorAction SilentlyContinue).WinBarDesktop)" } }
function Bar-Menusu { [U]::Fare(500, 300); Bekle 200; Tikla $BAR 'Denetim merkezi' 'sag'; Olsun 'bar menüsü açıldı' 3 { Acik 'Menü' }; Bekle 300 }
# Bar hep üstte durur: kendi pencerelerimizin en alt satırı onun altında kalmamalı (bar penceresinin iç üçte biri ışık payıdır)
function Bar-Ortmuyor($p) { Olsun "$p barın altında kalmıyor" 2 { $a = [U]::Bul($p); $b = [U]::Bul($BAR); $a -and $b -and $a.r.B -le $b.r.B - ($b.r.B - $b.r.T) * 0.66 + 10 } }
function Kapat($p) { for ($i = 0; $i -lt 4 -and (Acik $p); $i++) { [void][U]::SetForegroundWindow(([U]::Bul($p)).h); Bekle 200; [U]::Tus('alt+f4'); Bekle 700 }; Olsun "$p kapandı" 4 { -not (Acik $p) } }
# Panel Esc ile kapanınca klavye, ondan önce kullanılan programa döner
function Odak-Doner($durum) {
  $n = [U]::Baska('Notepad'); if (-not $n) { return }
  foreach ($a in @('Uygulamalar', 'Başlatıcı'), @('Denetim merkezi', 'Denetim merkezi')) {
    [void][U]::ShowWindow($n.h, 9); [void][U]::SetForegroundWindow($n.h); Bekle 500; Tikla $BAR $a[0]; Olsun "$($a[1]) açıldı ($durum)" 3 { Acik $a[1] }; Bekle 500; [U]::Tus('esc')
    Olsun "$($a[1]) kapanınca klavye Notepad'de ($durum)" 3 { -not (Acik $a[1]) -and [U]::GetForegroundWindow() -eq $n.h }; if ([U]::GetForegroundWindow() -ne $n.h) { Yaz "  öndeki: $([U]::Butun() | Where-Object { $_.h -eq [U]::GetForegroundWindow() })" }
  }
}
function Izin-Yok { Olsun 'Windows izin penceresi çıkmadı' 0 { $i = [U]::IzinSorusu(); if ($i) { Yaz "  $i" }; -not $i } }

if ($bolum -match 'ilk') {
  Adim 'tanı' { $m = Kos '--tani'; ($m -split "`n") | ForEach-Object { Yaz "  | $($_.TrimEnd())" }; Olsun 'tanı hatasız' 0 { $m -and $m -notmatch 'SÜRE DOLDU|OLMADI|HATA' } }
  Adim 'ilk açılış' {
    $f = [U]::Film('ilk', 5000, 120); Baslat-Kabuk
    Kabuk-Hazir
    Olsun 'Windows görev çubuğu gizlendi' 12 { -not [U]::CubukEkranda() }
    Soruyu-Yanitla
    $f.Join(); Resim 'acildi'
    Yaz "  pencereler: $(Pencereler)"
    foreach ($p in $BAR, 'Saat', 'Hava') { [U]::Agac($p) }
    Olsun 'Windows ile başlama kaydı bu exe' 10 { (Acilis-Kaydi) -like "*$wbd*" }; Yaz "  kayıt: $(Acilis-Kaydi)"
    if ($yapi -ge 22000) {
      Olsun 'PrtScn sorusu geldi' 45 { [U]::OgeVar('Soru', 'Evet, bunu açsın') }; Bekle 400; Resim 'prtscn sorusu'; Tikla 'Soru' 'Evet, bunu açsın'; Olsun 'soru kapandı' 4 { -not (Acik 'Soru') }
      Olsun 'tuş Windows aracından alındı' 5 { (Get-ItemProperty 'HKCU:\Control Panel\Keyboard').PrintScreenKeyForSnippingEnabled -eq 0 }
    }
    Bekle 3000; Yaz "  yük: $([U]::Ozet(3000))"; Izin-Yok
  }
} elseif ($bolum -notmatch 'guncelle') { Adim 'açılış' { Baslat-Kabuk; Kabuk-Hazir; Soruyu-Yanitla; Bekle 1500 } }

if ($bolum -match 'kullan') {
  Adim 'başlatıcı' {
    $f = [U]::Film('baslatici', 900, 60); Tikla $BAR 'Uygulamalar'; Olsun 'başlatıcı açıldı' 3 { Acik 'Başlatıcı' }; $f.Join(); Bekle 700; Resim 'baslatici'; [U]::Agac('Başlatıcı')
    [U]::Metin('notep'); Bekle 900; Resim 'baslatici arama'; [U]::Agac('Başlatıcı')
    Olsun 'arama Notepad buldu' 8 { [U]::OgeVar('Başlatıcı', 'Notepad') }
    [U]::Tus('enter'); Olsun 'Notepad açıldı' 40 { [U]::Baska('Notepad') }; Olsun 'başlatıcı kapandı' 3 { -not (Acik 'Başlatıcı') }
    Olsun 'barda Notepad simgesi var' 6 { [U]::OgeVar($BAR, 'Notepad') }; Bekle 600; Resim 'notepad acik'
  }
  Adim 'odak geri döner' { Odak-Doner 'yalnız Notepad'; $n = [U]::Baska('Notepad'); if ($n) { [void][U]::SetForegroundWindow($n.h) }; Bekle 300 }
  Adim 'art arda tıklama' {
    Tikla $BAR 'Uygulamalar'; foreach ($i in 1..6) { Bekle 60; [U]::Tik('sol') }; Bekle 1200; Resim 'art arda tiklama'; for ($i = 0; $i -lt 3 -and (Acik 'Başlatıcı'); $i++) { [U]::Tus('esc'); Bekle 400 }
    Olsun 'kapanıyor' 2 { -not (Acik 'Başlatıcı') }; Tikla $BAR 'Uygulamalar'; Olsun 'tek tıkla yine açılıyor' 3 { Acik 'Başlatıcı' }; Bekle 300; [U]::Tus('esc'); Olsun 'Esc ile kapanıyor' 3 { -not (Acik 'Başlatıcı') }
  }
  Adim 'pencere önizleme' {
    Tikla $BAR 'Notepad' 'fare'; Olsun 'önizleme açıldı' 4 { Acik 'Açık pencereler' }; Bekle 500; Resim 'onizleme'; [U]::Agac('Açık pencereler')
    [U]::Fare(500, 200); Olsun 'uzaklaşınca kapandı' 4 { -not (Acik 'Açık pencereler') }
    Tikla $BAR 'Notepad'; Olsun 'simgeye tık: küçültüldü' 3 { $n = [U]::Baska('Notepad'); -not $n -or [U]::IsIconic($n.h) }; Bekle 600
    [U]::Fare(500, 200); Bekle 300; Tikla $BAR 'Notepad'; Olsun 'yeniden tık: geri geldi' 3 { $n = [U]::Baska('Notepad'); $n -and -not [U]::IsIconic($n.h) -and [U]::GetForegroundWindow() -eq $n.h }
  }
  Adim 'simge menüsü, sabitleme, sürükleme' {
    [U]::Fare(500, 200); Bekle 400; Tikla $BAR 'Notepad' 'sag'; Olsun 'menü açıldı' 3 { Acik 'Menü' }; Bekle 300; Resim 'simge menu'; [U]::Agac('Menü')
    Tikla 'Menü' 'Bara sabitle'; Olsun 'menü kapandı' 3 { -not (Acik 'Menü') }
    Olsun 'sabit.txt yazıldı' 5 { (Get-Content "$ev\sabit.txt" -Encoding UTF8 -ErrorAction SilentlyContinue) -match 'notepad' }
    $ilk = ([U]::Adlar($BAR))[1]; $b = [U]::OgeYeri($BAR, $ilk); $n = [U]::OgeYeri($BAR, 'Notepad'); Yaz "  Notepad, '$ilk' önüne sürükleniyor"
    [U]::Surukle($n[0], $n[1], $b[0] - 22, $b[1], 600); Bekle 700; Resim 'suruklendi'; Olsun 'simge yer değiştirdi' 3 { ([U]::Adlar($BAR))[1] -like '*Notepad*' }
  }
  Adim 'bar menüsü' { Bar-Menusu; Bekle 900; Resim 'bar menu'; [U]::Agac('Menü'); Olsun 'menünün üstünde ipucu yok' 1 { -not (Acik 'İpucu') }; [U]::Tus('esc'); Olsun 'Esc ile kapandı' 3 { -not (Acik 'Menü') } }
  Adim 'denetim merkezi' {
    $f = [U]::Film('denetim', 900, 60); Tikla $BAR 'Denetim merkezi'; Olsun 'açıldı' 3 { Acik 'Denetim merkezi' }; $f.Join(); Bekle 1500; Resim 'denetim'; [U]::Agac('Denetim merkezi')
    foreach ($d in 'Ses çıkışlarını göster', 'Ekranları göster') { if ([U]::OgeVar('Denetim merkezi', $d)) { Tikla 'Denetim merkezi' $d; Bekle 900; Resim "denetim $d"; [U]::Agac('Denetim merkezi') } }
    for ($i = 0; $i -lt 3 -and (Acik 'Denetim merkezi'); $i++) { [U]::Tus('esc'); Bekle 350 }; Olsun 'Esc ile kapandı' 3 { -not (Acik 'Denetim merkezi') }
  }
  Adim 'hava ve tahmin' { Kucult; [void][U]::TiklaYer('Hava', 100, 60, 'sol'); Olsun 'tahmin açıldı' 4 { Acik '14 günlük tahmin' }; Bekle 1500; Resim 'tahmin'; [U]::Agac('14 günlük tahmin'); [U]::Tus('esc'); Olsun 'kapandı' 3 { -not (Acik '14 günlük tahmin') } }
  Adim 'ayarlar' {
    Bar-Menusu; Tikla 'Menü' 'Ayarlar'; Olsun 'ayarlar açıldı' 5 { Acik 'Ayarlar' }; Bekle 800; Bar-Ortmuyor 'Ayarlar'
    foreach ($s in 'Görünüm', 'Saat', 'Hava', 'Sistem', 'Hakkında', 'Bar') { Tikla 'Ayarlar' $s; Bekle 700; Resim "ayarlar $s"; [U]::Agac('Ayarlar') }
    foreach ($y in 'Üstte', 'Solda', 'Sağda', 'Altta') {
      Tikla 'Ayarlar' $y; Olsun "bar $y" 4 { $r = ([U]::Bul($BAR)).r; switch ($y) { 'Üstte' { $r.T -le 1 -and $r.En -gt $r.Boy } 'Altta' { $r.B -ge $boy - 1 -and $r.En -gt $r.Boy } 'Solda' { $r.L -le 1 -and $r.Boy -gt $r.En } 'Sağda' { $r.Rr -ge $en - 1 -and $r.Boy -gt $r.En } } }
      Bekle 600; Resim "bar $y"
    }
    Tikla $BAR 'Uygulamalar'; Olsun 'başlatıcı açıldı' 3 { Acik 'Başlatıcı' }; [U]::Tus('esc'); Olsun 'başlatıcı kapandı' 3 { -not (Acik 'Başlatıcı') }
    Odak-Doner 'Ayarlar arkada açıkken'; $a = [U]::Bul('Ayarlar'); if ($a) { [void][U]::SetForegroundWindow($a.h); Bekle 500 }
    # bembeyaz duvar kâğıdı: saydam barın yazıları okunur kalmalı
    $w = "$env:TEMP\beyaz.png"; $b = New-Object Drawing.Bitmap 640, 360; $g = [Drawing.Graphics]::FromImage($b); $g.Clear('White'); $b.Save($w); $g.Dispose(); $b.Dispose(); [void][U]::Kagit($w); Bekle 2500
    foreach ($y in 'Şeffaf', 'Buzlu', 'Cam') { Tikla 'Ayarlar' $y; Bekle 900; Resim "beyaz kagit $y" }
    Kapat 'Ayarlar'; Olsun 'bar duruyor' 1 { Acik $BAR }
  }
  # Saat ve hava kartı Win+D'de simgelerin önünde kalmalı. Masaüstü zaten öndeyken Windows "öne geldi" haberi vermez: iki hâl ayrı ayrı denenir.
  function Masada($n) {
    [U]::Tus('win+d'); $y = [U]::MasadaYok(2500, @('Saat', 'Hava')); Yaz "  ${n}: simgelerin arkasında $y ms kaldı"; Resim "win d $n"
    Olsun "saat ve hava masaüstünde ($n)" 0 { $y -ge 0 -and $y -lt 400 -and [U]::MasadaYok(60, @('Saat', 'Hava')) -eq 0 }; Olsun 'bar duruyor' 2 { Acik $BAR }
    [U]::Tus('win+d'); Bekle 1500
  }
  Adim 'masaüstünü göster' {
    $n = [U]::Baska('Notepad'); if ($n) { [void][U]::ShowWindow($n.h, 9); [void][U]::SetForegroundWindow($n.h); Bekle 800 }; Masada 'program öndeyken'
    Kucult; [U]::Fare(250, 650); [U]::Tik('sol'); Bekle 600; Masada 'masaüstü öndeyken'
  }
  Adim 'kaplanmış pencere' { $n = [U]::Baska('Notepad'); if ($n) { [void][U]::SetForegroundWindow($n.h); [void][U]::ShowWindow($n.h, 3); Bekle 1500; Resim 'kaplandi'; [U]::Fare([int]($en / 2), $boy - 1); Bekle 1300; Resim 'kenardan cagrildi'; [U]::Fare(600, 300); Bekle 1200; [void][U]::ShowWindow($n.h, 9) } }
  Adim 'hesap makinesi' { Baslat-Kabuk '--hesap'; Olsun 'açıldı' 8 { Acik 'Hesap makinesi' }; Bekle 600; Bar-Ortmuyor 'Hesap makinesi'; [U]::Metin('12,5*4+3='); Bekle 500; Resim 'hesap'; Olsun '12,5*4+3 = 53' 2 { ([U]::Adlar('Hesap makinesi') -join '|') -match 'Sonuç: 53' }; Kapat 'Hesap makinesi' }
}

if ($bolum -match 'yakala') {
  Adim 'ekran görüntüsü' {
    [U]::Tus('prtscn'); Olsun 'PrtScn aracı açtı' 5 { Acik 'Ekran görüntüsü' }
    if (-not (Acik 'Ekran görüntüsü')) { [U]::Tus('esc'); Bekle 500; [U]::Tus('esc'); Bekle 300; Baslat-Kabuk '--yakala'; Olsun 'araç açıldı' 6 { Acik 'Ekran görüntüsü' } }
    Bekle 500; [U]::Surukle(200, 150, 900, 560, 500); Bekle 700; Resim 'alan secildi'; [U]::Agac('Ekran görüntüsü')
    foreach ($a in @('Kalem', 300, 250, 500, 350), @('Kutu', 520, 220, 700, 330), @('Ok', 300, 450, 480, 400), @('Mozaik', 720, 400, 860, 500)) { Tikla 'Ekran görüntüsü' $a[0]; Bekle 200; [U]::Surukle($a[1], $a[2], $a[3], $a[4], 350); Bekle 250 }
    Resim 'cizildi'; [U]::Tus('ctrl+z'); Bekle 400; Resim 'cizim geri alindi'
    [System.Windows.Forms.Clipboard]::Clear(); [U]::Tus('ctrl+c'); Olsun 'panoda resim var' 5 { [System.Windows.Forms.Clipboard]::ContainsImage() }; Resim 'kopyalandi'
    $i = [System.Windows.Forms.Clipboard]::GetImage(); if ($i) { $i.Save("$cikti\panodaki.png"); Yaz "  panodaki resim $($i.Width)x$($i.Height)" }
    for ($i = 0; $i -lt 3 -and (Acik 'Ekran görüntüsü'); $i++) { [U]::Tus('esc'); Bekle 400 }; Olsun 'araç kapandı' 6 { -not (Acik 'Ekran görüntüsü') }
  }
  Adim 'Ctrl+S basılı tutulunca' {
    $p = [Environment]::GetFolderPath('MyPictures'); $say = { @(Get-ChildItem $p -Recurse -Filter *.png -ErrorAction SilentlyContinue).Count }; $o = & $say
    Bekle 500; Baslat-Kabuk '--yakala'; Olsun 'araç açıldı' 8 { Acik 'Ekran görüntüsü' }; Bekle 500; [U]::Surukle(250, 150, 700, 450, 400); Bekle 500; [U]::Basili('ctrl+s', 1500)
    Olsun 'dosya yazıldı' 6 { (& $say) -gt $o }; Bekle 1500; Olsun 'tek dosya yazıldı' 0 { (& $say) -eq $o + 1 }; Resim 'kaydedildi'; Olsun 'araç kapandı' 6 { -not (Acik 'Ekran görüntüsü') }
  }
}

if ($bolum -match 'dosya') {
  $k = 'C:\Deneme Klasörü ığş'; Remove-Item $k -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory -Force "$k\Alt klasör\Derin", "$k\Hedef" | Out-Null
  1..40 | ForEach-Object { Set-Content "$k\Belge $_.txt" "satır $_ Türkçe ığüşöç" -Encoding UTF8 }; Set-Content "$k\Alt klasör\Derin\gizli hazine.txt" 'aranan sözcük: papatya' -Encoding UTF8; Copy-Item C:\Windows\Web\Wallpaper\Windows\*.jpg $k -ErrorAction SilentlyContinue
  Adim 'dosyalar' {
    Baslat-Kabuk "--dosya `"$k`""; Olsun 'açıldı' 8 { Acik 'Dosyalar' }; Olsun 'klasör listelendi' 6 { [U]::OgeVar('Dosyalar', 'Belge 1.txt') }; Bekle 900; Bar-Ortmuyor 'Dosyalar'; Resim 'dosyalar'; [U]::Agac('Dosyalar')
    Tikla 'Dosyalar' 'Belge 1.txt'; Bekle 900; Resim 'dosyalar onizleme'
    Tikla 'Dosyalar' 'Belge 1.txt' 'sag'; Olsun 'sağ tık menüsü açıldı' 4 { Acik 'Menü' }; Bekle 1500; Resim 'dosyalar menu'; [U]::Agac('Menü')
    Tikla 'Menü' 'Diğer seçenekler'; Bekle 2500; Resim 'windows menusu'; Yaz "  pencereler: $(Pencereler)"; for ($i = 0; $i -lt 3 -and (Acik 'Menü'); $i++) { [U]::Tus('esc'); Bekle 400 }; Olsun 'menü kapandı' 3 { -not (Acik 'Menü') }
  }
  Adim 'dosya işleri' {
    Tikla 'Dosyalar' 'Belge 2.txt'; Bekle 200; [U]::Tus('f2'); Bekle 500; [U]::Metin('Yeni ad ğ'); Bekle 200; Resim 'yeniden adlandir'; [U]::Tus('enter'); Olsun 'yeniden adlandırıldı' 5 { Test-Path "$k\Yeni ad ğ.txt" }
    Bekle 300; [U]::Tus('ctrl+z'); Olsun 'geri alındı' 5 { Test-Path "$k\Belge 2.txt" }
    Tikla 'Dosyalar' 'Belge 3.txt'; Bekle 200; [U]::Tus('sil'); Olsun 'silindi' 8 { if ([U]::OgeVar('Dosyalar', 'Kalıcı olarak sil')) { Resim 'silme'; [U]::Tus('enter'); Bekle 500 }; -not (Test-Path "$k\Belge 3.txt") }
    Bekle 300; [U]::Tus('ctrl+z'); Olsun 'çöpten geri geldi' 8 { Test-Path "$k\Belge 3.txt" }
    Tikla 'Dosyalar' 'Belge 4.txt'; Bekle 200; [U]::Tus('ctrl+c'); Bekle 400; [U]::Tus('home'); Bekle 300; Tikla 'Dosyalar' 'Hedef' 'cift'; Bekle 900; [U]::Tus('ctrl+v'); Olsun 'kopyalandı' 6 { Test-Path "$k\Hedef\Belge 4.txt" }; Resim 'yapistirildi'
    Bekle 300; [U]::Tus('ctrl+z'); Olsun 'kopya geri alındı' 6 { -not (Test-Path "$k\Hedef\Belge 4.txt") }; [U]::Tus('alt+sol'); Olsun 'geri: klasör yeniden listelendi' 5 { [U]::OgeVar('Dosyalar', 'Belge 5.txt') }
  }
  Adim 'fareyle taşıma' {
    [U]::Tus('home'); Bekle 400; $a = [U]::OgeYeri('Dosyalar', 'Belge 5.txt'); $b = [U]::OgeYeri('Dosyalar', 'Hedef')
    [U]::Surukle($a[0], $a[1], $b[0], $b[1], 800); Olsun 'klasöre bırakılan dosya taşındı' 6 { (Test-Path "$k\Hedef\Belge 5.txt") -and -not (Test-Path "$k\Belge 5.txt") }; Bekle 400; Resim 'tasindi'
    [U]::Tus('ctrl+z'); Olsun 'taşıma geri alındı' 6 { (Test-Path "$k\Belge 5.txt") -and -not (Test-Path "$k\Hedef\Belge 5.txt") }
    [U]::Tus('end'); Bekle 1500; Resim 'resim onizleme'
  }
  Adim 'içerikte arama' { [U]::Tus('ctrl+f'); Bekle 400; [U]::Metin('hazine'); Bekle 300; [U]::Tus('enter'); Olsun 'alt klasördeki dosya bulundu' 8 { [U]::OgeVar('Dosyalar', 'gizli hazine.txt') }; Resim 'arama'; [U]::Tus('esc'); Bekle 500 }
  Adim 'büyük klasör' { Baslat-Kabuk '--dosya "C:\Windows\System32"'; Olsun 'System32 listelendi' 8 { ([U]::Adlar('System32') -join '|') -match 'ListItem|\.(exe|dll|txt)|0409' }; Bekle 1500; Resim 'system32'; [U]::Teker(-30); Bekle 500; Resim 'system32 kaydi'; Yaz "  yük: $([U]::Ozet(0))" }
  Adim 'dosyalar kapanış' { Kapat 'Dosyalar'; Izin-Yok }
  Adim 'pano kapanınca durur' {
    [System.Windows.Forms.Clipboard]::Clear(); Baslat-Kabuk "--dosya `"$k`""; Olsun 'listelendi' 8 { [U]::OgeVar('Dosyalar', 'Belge 6.txt') }; Bekle 500; Tikla 'Dosyalar' 'Belge 6.txt'; Bekle 200; [U]::Tus('ctrl+c'); Bekle 300; Kapat 'Dosyalar'
    Olsun 'kopyalanan dosya hâlâ panoda' 4 { ([System.Windows.Forms.Clipboard]::GetFileDropList() -join '|') -like '*Belge 6.txt*' }
  }
}

if ($bolum -match 'yasam') {
  $cokme = -1073741819 # 0xC0000005
  Adim 'kabuk çöktü' { $e = [U]::Pid('kabuk'); [void][U]::Oldur('kabuk', $cokme); Olsun 'kabuk yeniden açıldı' 15 { $y = [U]::Pid('kabuk'); $y -and $y -ne $e -and (Acik $BAR) }; Olsun 'görev çubuğu gizli' 12 { -not [U]::CubukEkranda() }; Bekle 1500; Resim 'cokme sonrasi' }
  Adim 'bekçi öldü' { $e = [U]::Pid('--bekci'); [void][U]::Oldur('--bekci', 1); Olsun 'bekçi yeniden başladı' 15 { $y = [U]::Pid('--bekci'); $y -and $y -ne $e }; Olsun 'görev çubuğu gizli' 5 { -not [U]::CubukEkranda() } }
  Adim 'yardımcı çöktü' { [void][U]::Oldur('--konak', $cokme); Bekle 800; Tikla $BAR 'Uygulamalar'; Olsun 'başlatıcı yine açılıyor' 4 { Acik 'Başlatıcı' }; Bekle 1200; Resim 'yardimci sonrasi'; [U]::Tus('esc'); Bekle 500 }
  Adim 'görev yöneticisinden kapatıldı' {
    [void][U]::Oldur('kabuk', 1); Olsun 'görev çubuğu geri geldi' 8 { [U]::CubukEkranda() }; Bekle 4000; Olsun 'kendiliğinden açılmadı' 0 { [U]::Pid('kabuk') -eq 0 }; Olsun 'otomatik gizleme eski hâlinde' 3 { [U]::CubukDurum() -eq $script:ilkDurum }; Resim 'gorev yoneticisi'
    Baslat-Kabuk; Kabuk-Hazir; Olsun 'görev çubuğu yeniden gizlendi' 12 { -not [U]::CubukEkranda() }; Bekle 1500; Olsun 'soru yeniden sorulmadı' 0 { -not (Acik 'Soru') }
  }
  Adim 'Explorer yeniden başladı' {
    Stop-Process -Name explorer -Force; Bekle 1500; if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer }
    Olsun 'Explorer görev çubuğunu kurdu' 30 { [U]::Cubuk() -ne [IntPtr]::Zero }; Bekle 3000; Olsun 'görev çubuğu yine gizli' 15 { -not [U]::CubukEkranda() }; Olsun 'saat duruyor' 8 { Acik 'Saat' }; Olsun 'hava duruyor' 8 { Acik 'Hava' }; Olsun 'bar duruyor' 3 { Acik $BAR }; Bekle 1500; Resim 'explorer sonrasi'
    Kucult; Resim 'explorer sonrasi masaustu'
  }
  Adim 'ikinci kopya' { Baslat-Kabuk; Bekle 2000; Olsun 'tek kabuk var' 5 { @([U]::Surecler() | Where-Object { [U]::Rol($_) -eq 'kabuk' }).Count -eq 1 }; if (Acik 'Başlatıcı') { [U]::Tus('esc') } }
  Adim 'çözünürlük değişti' { Yaz "  $([U]::Cozunurluk(1024, 768))"; Bekle 2500; Resim '1024'; Olsun 'bar ekranın içinde' 4 { $p = [U]::Bul($BAR); $p.r.L -ge -40 -and $p.r.Rr -le 1064 -and $p.r.B -le 808 }; Yaz "  $([U]::Cozunurluk($en, $boy))"; Bekle 2500; Resim 'cozunurluk geri' }
  Adim 'ölçek değişti' {
    Yaz "  iki basamak büyük: $([U]::Olcek(2))"; Bekle 3500; Resim 'olcek buyuk'; Yaz "  pencereler: $(Pencereler)"
    Tikla $BAR 'Uygulamalar'; Olsun 'başlatıcı açıldı' 3 { Acik 'Başlatıcı' }; Bekle 900; Resim 'olcek buyuk baslatici'; [U]::Tus('esc'); Bekle 400; Tikla $BAR 'Denetim merkezi'; Olsun 'denetim açıldı' 3 { Acik 'Denetim merkezi' }; Bekle 900; Resim 'olcek buyuk denetim'; [U]::Tus('esc'); Bekle 400
    Baslat-Kabuk '--dosya C:\Windows'; Olsun 'Dosyalar açıldı' 8 { Acik 'Dosyalar' }; Bekle 900; Bar-Ortmuyor 'Dosyalar'; Resim 'olcek buyuk dosyalar'; [void][U]::Olcek(0); Bekle 3000; Resim 'olcek geri'; Kapat 'Dosyalar'
  }
  Adim 'art arda dört çökme' {
    foreach ($i in 1..3) { $e = [U]::Pid('kabuk'); [void][U]::Oldur('kabuk', $cokme); Olsun "$i. çökmeden sonra açıldı" 40 { $y = [U]::Pid('kabuk'); $y -and $y -ne $e -and (Acik $BAR) }; Bekle 1500 }
    [void][U]::Oldur('kabuk', $cokme); Olsun 'dördüncüde durup söyledi' 25 { [U]::Kutu() }; Bekle 400; Resim 'dort cokme'; $m = [U]::KutuYazisi(); Yaz "  $($m -replace '\s+', ' ')"
    Olsun 'gösterdiği hata dosyası var' 0 { $m -match '([A-Z]:\\[^\r\n]*hata\.txt)' -and (Test-Path -LiteralPath $Matches[1]) }; Olsun 'görev çubuğu görünür' 5 { [U]::CubukEkranda() }; [U]::Tus('enter'); Olsun 'ileti kapandı' 4 { -not [U]::Kutu() }
  }
  Adim 'küçük ekran, büyük yazı, büyük saat' {
    $f = "$ev\ayarlar.txt"; [IO.File]::WriteAllText($f, ([IO.File]::ReadAllText($f) -replace 'saat_boyut=\d', 'saat_boyut=2')); Yaz "  $([U]::Cozunurluk(1366, 768)) ölçek $([U]::Olcek(2))"; Bekle 2500; Baslat-Kabuk; Kabuk-Hazir; Bekle 2500; Resim 'kucuk ekran'; Yaz "  pencereler: $(Pencereler)"
    Olsun 'hava kartı barın üstünde bitiyor' 3 { $h = [U]::Bul('Hava'); $b = [U]::Bul($BAR); $h.r.T -ge 0 -and $h.r.B -le $b.r.B - ($b.r.B - $b.r.T) * 0.6 }
    [void][U]::Olcek(0); Yaz "  $([U]::Cozunurluk($en, $boy))"; Bekle 2500
  }
}

if ($bolum -match 'yuk') {
  Adim 'boşta' { Kucult; [U]::Fare(500, 200); Bekle 6000; $y = [U]::Bosta('kabuk', 10000); if ($y -ge 5) { Yaz "  ilk ölçüm $y; dakika değişimi olabilir, yeniden"; $y = [U]::Bosta('kabuk', 10000) }; Yaz "  boştaki yük: $y ms/sn"; Yaz "  $([U]::Ozet(0))"; Olsun 'boşta işlemci yükü 5 ms/sn altında' 0 { $y -ge 0 -and $y -lt 5 } }
  Adim 'aç kapa döngüsü' {
    Yaz "  önce: $([U]::Ozet(0))"
    for ($i = 1; $i -le 25; $i++) {
      Tikla $BAR 'Uygulamalar'; Bekle 350; [U]::Metin('no'); Bekle 250; [U]::Tus('esc'); Bekle 250
      Tikla $BAR 'Denetim merkezi'; Bekle 400; [U]::Tus('esc'); Bekle 250
      [void][U]::TiklaYer('Hava', 100, 60, 'sol'); Bekle 400; [U]::Tus('esc'); Bekle 250
    }
    Bekle 2500; Yaz "  sonra: $([U]::Ozet(0))"; Olsun 'açık panel kalmadı' 2 { -not (Acik 'Başlatıcı') -and -not (Acik 'Denetim merkezi') -and -not (Acik '14 günlük tahmin') }; Resim 'dongu sonrasi'
  }
  Adim 'dolu bilgisayar' {
    $l = 1..([int]$env:NUMBER_OF_PROCESSORS * 2) | ForEach-Object { Start-Process powershell -ArgumentList '-NoProfile', '-Command', 'while ($true) { [math]::Sqrt(2) | Out-Null }' -WindowStyle Hidden -PassThru }; Bekle 4000
    foreach ($a in 'Uygulamalar', 'Denetim merkezi') { $hedef = if ($a -eq 'Uygulamalar') { 'Başlatıcı' } else { $a }; Tikla $BAR $a; Olsun "$a yük altında açıldı" 4 { Acik $hedef }; Bekle 700; Resim "dolu $a"; [U]::Tus('esc'); Bekle 500 }
    $l | Stop-Process -Force -ErrorAction SilentlyContinue; Bekle 2000; Izin-Yok
  }
}

if ($bolum -match 'guncelle') {
  $e = 'C:\Eski yer'; New-Item -ItemType Directory -Force $e | Out-Null; Copy-Item $eski "$e\WinBarDesktop.exe"
  # 2.2.0'ın kendi dosyaları: bar üstte, iki program ve Dosyalar sabitli
  [IO.File]::WriteAllText("$e\tema.txt", '#143A2A;0.10;0;1;1;0;1;0'); [IO.File]::WriteAllText("$e\sehir.txt", 'Ankara'); [IO.File]::WriteAllText("$e\sabit.txt", "Not Defteri|C:\Windows\notepad.exe`r`nKomut|C:\Windows\System32\cmd.exe`r`nDosyalar|wbd:dosya`r`n")
  Adim 'eski sürüm (2.2.0)' {
    Start-Process "$e\WinBarDesktop.exe"; Olsun '2.2.0 açıldı' 60 { @([U]::Pencereler($false)).Count -ge 2 }; Bekle 8000; Resim 'eski surum'; Yaz "  pencereler: $(Pencereler)"; Yaz "  açılış kaydı: $(Acilis-Kaydi) ; dosyalar: $((Get-ChildItem $e).Name -join ', ')"
  }
  Adim 'yeni sürüm başka klasörden' {
    $es = @([U]::Surecler()); Baslat-Kabuk; Olsun 'geçiş sorusu geldi' 15 { [U]::Kutu() }; Bekle 500; Resim 'gecis sorusu'; [U]::Tus('enter')
    Olsun 'eski sürüm kapandı' 10 { -not ([U]::Surecler() | Where-Object { $es -contains $_ }) }; Kabuk-Hazir; Soruyu-Yanitla; Bekle 1500; Resim 'gecis sonrasi'; [U]::Agac($BAR)
    Yaz "  gelen dosyalar: $((Get-ChildItem $ev).Name -join ', ')"
    Olsun 'sabitlenenler geldi' 3 { $a = [U]::Adlar($BAR) -join '|'; $a -match 'Not Defteri' -and $a -match 'Komut' -and $a -match 'Dosyalar' }; Olsun 'bar eski yerinde (üstte)' 2 { ([U]::Bul($BAR)).r.T -le 1 }
    Olsun 'açılış kaydı yeni exe' 30 { (Acilis-Kaydi) -like "*$wbd*" }; Yaz "  kayıt: $(Acilis-Kaydi)"; Olsun 'görev çubuğu gizli' 5 { -not [U]::CubukEkranda() }
  }
  # Tarayıcının "Aç"ı ya da zip'in içinden çift tık exe'yi geçici klasörden çalıştırır: kurulu kopyanın ayarlarını gösterir, kayıtlarına dokunmaz
  function Cik { Bar-Menusu; Tikla 'Menü' 'Çıkış'; Olsun 'program kapandı' 12 { [U]::Surecler().Count -eq 0 } }
  Adim 'zip içinden açılan kopya' {
    $z = "$env:TEMP\Temp1_indirilen.zip"; New-Item -ItemType Directory -Force $z | Out-Null; Copy-Item $exe $z; $once = Acilis-Kaydi
    foreach ($i in 1..2) {
      Cik; if ($i -eq 2) { [IO.File]::AppendAllText("$ev\sabit.txt", "Sonradan|C:\Windows\regedit.exe`r`n") } # bu arada kurulu kopyada bir program daha sabitlendi
      Start-Process "$z\WinBarDesktop.exe"; Kabuk-Hazir; Olsun "kurulu kopyanın sabitledikleri ($i)" 4 { $a = [U]::Adlar($BAR) -join '|'; $a -match 'Not Defteri' -and $a -match 'Komut' -and ($i -eq 1 -or $a -match 'Sonradan') }
    }
    Resim 'zip icinden'; Bekle 12000; Olsun 'açılış kaydı kurulu kopyada kaldı' 0 { (Acilis-Kaydi) -eq $once -and $once -like "*$wbd*" }; Olsun 'soru sorulmadı' 0 { -not (Acik 'Soru') }
    Cik; Baslat-Kabuk; Kabuk-Hazir; Bekle 1500
  }
  # Yayındaki sürüm yerine bir klasör: ayrı ayarlarla çalışan kopya kendini 2.9.0 sanır, "9.9.9"u bulur, sorar, indirir, denetler, yerine geçirir
  Adim 'kendini güncelleme' {
    Cik; $g = "C:\Güncel & yeni"; $k = "$g\kaynak"; New-Item -ItemType Directory -Force $k, "$g\ayar" | Out-Null; $p = "$g\WinBarDesktop.exe"; Copy-Item $exe $p
    $asil = (Get-FileHash $p).Hash; $surum = (Kos '--surum').Trim(); Yaz "  --surum: $surum"; Olsun 'exe sürümünü söylüyor' 0 { $surum -match '^\d+\.\d+\.\d+$' }
    function Yayin($dosya, $ozet) { Copy-Item $dosya "$k\WinBarDesktop.exe" -Force; if (-not $ozet) { $ozet = (Get-FileHash $dosya).Hash }; [IO.File]::WriteAllText("$k\surum.json", "{`"tag_name`":`"v$surum`",`"assets`":[{`"name`":`"WinBarDesktop.exe`",`"size`":$((Get-Item $dosya).Length),`"digest`":`"sha256:$ozet`",`"browser_download_url`":`"https://github.com/uekmekci/win-bar-desktop/releases/download/v$surum/WinBarDesktop.exe`"}]}") }
    function Eskiyi-Ac { $env:WBD_KLASOR = "$g\ayar"; $env:WBD_SURUM = '2.9.0'; $env:WBD_GUNCELLE = $k; Start-Process $p; $env:WBD_KLASOR = $env:WBD_SURUM = $env:WBD_GUNCELLE = $null; Olsun 'bar göründü' 15 { Acik $BAR }; Olsun 'yeni sürüm kartı geldi' 60 { if ([U]::OgeVar('Soru', 'Böyle kalsın')) { Tikla 'Soru' 'Böyle kalsın'; Bekle 800 }; [U]::OgeVar('Soru', 'İndir ve kur') }; Bekle 500 }
    function Olmaz($ne) { Tikla 'Soru' 'İndir ve kur'; Olsun "$ne söylendi" 70 { [U]::OgeVar('Soru', 'İndirme sayfasını aç') }; Bekle 400; Resim "guncelleme $ne"; Olsun "$ne exe değişmedi" 0 { (Get-FileHash $p).Hash -eq $asil }; Olsun "$ne artık kalmadı" 3 { @(Get-ChildItem $g -File).Count -eq 1 }; Tikla 'Soru' 'Kapat'; Olsun 'kart kapandı' 4 { -not (Acik 'Soru') }; Cik }
    Yayin $exe ('0' * 64); Eskiyi-Ac; Resim 'guncelleme karti'; Olmaz 'bozuk dosya'
    Yayin "$env:WINDIR\System32\where.exe"; Eskiyi-Ac; Olmaz 'açılmayan sürüm'
    # sonuna bayt eklenmiş exe: çalışır ama özeti farklıdır, gerçekten değiştiği böyle anlaşılır
    $y = "$g\ayar\yeni.exe"; [IO.File]::WriteAllBytes($y, [IO.File]::ReadAllBytes($exe) + [byte[]](1, 2, 3)); $yeni = (Get-FileHash $y).Hash; Yayin $y; Eskiyi-Ac; $e = [U]::Pid('kabuk'); Tikla 'Soru' 'İndir ve kur'
    Olsun 'yeni sürüm yerini aldı' 90 { $n = [U]::Pid('kabuk'); $n -and $n -ne $e -and (Get-FileHash $p).Hash -eq $yeni -and (Acik $BAR) }; Olsun 'kurulduğunu söyledi' 12 { [U]::OgeVar('Soru', 'Neler değişti') }; Bekle 400; Resim 'guncellendi'; Olsun 'tek kabuk var' 5 { @([U]::Surecler() | Where-Object { [U]::Rol($_) -eq 'kabuk' }).Count -eq 1 }
    Olsun 'eski exe temizlendi' 40 { @(Get-ChildItem $g -File).Count -eq 1 }; Yaz "  dosyalar: $((Get-ChildItem $g).Name -join ', ')"; Cik; Baslat-Kabuk; Kabuk-Hazir; Bekle 1500
  }
}

# takılma ve hata kaydı; --kaldir yerel klasörü sildiği için ondan önce de alınır
function Kanit {
  $y = "$env:LOCALAPPDATA\Win Bar Desktop"
  if (Test-Path "$y\takilma.txt") { Copy-Item "$y\takilma.txt" $cikti; Yaz '--- takilma.txt'; $env:PYTHONIOENCODING = 'utf-8'; [Console]::OutputEncoding = [Text.Encoding]::UTF8; & python "$PSScriptRoot\..\yigin_coz.py" $wbd "$y\takilma.txt" | Select-Object -Last 160 | ForEach-Object { Yaz "  | $_" } }
  if (Test-Path "$y\hata.txt") { Yaz '--- hata.txt'; Get-Content "$y\hata.txt" -Encoding UTF8 -Tail 60 | ForEach-Object { Yaz "  | $_" } }
}
if ($bolum -match 'kaldir') {
  Adim 'çıkış' { Bar-Menusu; Tikla 'Menü' 'Çıkış'; Olsun 'program kapandı' 10 { -not (Acik $BAR) }; Olsun 'görev çubuğu geri geldi' 8 { [U]::CubukEkranda() }; Olsun 'otomatik gizleme eski hâlinde' 5 { [U]::CubukDurum() -eq $script:ilkDurum }; Olsun 'süreç kalmadı' 8 { [U]::Surecler().Count -eq 0 }; Resim 'cikis' }
  Adim 'gezgin yerine' { Yaz "  aç: $(Kos '--gezgin 1')"; Start-Process 'C:\Windows\Web'; Olsun 'klasör bizimle açıldı' 10 { Acik 'Dosyalar' }; Bekle 700; Resim 'gezgin yerine'; Kapat 'Dosyalar'; Yaz "  kapa: $(Kos '--gezgin 0')"; Start-Process 'C:\Windows\Web'; Olsun 'kapatınca Gezgin açıyor' 15 { [U]::Butun() | Where-Object { $_.sinif -eq 'CabinetWClass' } }; Olsun 'bizimki açılmadı' 0 { -not (Acik 'Dosyalar') } }
  Adim 'açılış görevi' { Start-ScheduledTask -TaskName WinBarDesktop -ErrorAction SilentlyContinue; Kabuk-Hazir; Bekle 1500; Olsun 'soru yeniden sorulmuyor' 0 { -not (Acik 'Soru') }; Olsun 'görev çubuğu gizlendi' 10 { -not [U]::CubukEkranda() }; Resim 'gorevle acildi' }
  Kanit
  Adim 'Gezgin takılıyken kaldırma' {
    $i = New-Object Diagnostics.ProcessStartInfo $wbd, '--kaldir'; $i.UseShellExecute = $false; [U]::Dondur($true); [void][Diagnostics.Process]::Start($i); Olsun 'nedenini söyledi' 70 { [U]::Kutu() }; Bekle 400; Resim 'gezgin takili'; $m = [U]::KutuYazisi(); Yaz "  $($m -replace '\s+', ' ')"; [U]::Dondur($false)
    Olsun 'neden: Gezgin yanıt vermiyor' 0 { $m -match 'Gezgini yanıt vermediği' }; Olsun 'kayıt silinmedi' 0 { Acilis-Kaydi }; Olsun 'Gezgin çözülünce çubuk geldi' 40 { [U]::CubukEkranda() }
    $q = [U]::Kutu(); if ($q) { [void][U]::PostMessageW($q.h, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) }; Olsun 'süreç kalmadı' 40 { [U]::Surecler().Count -eq 0 }; Olsun 'otomatik gizleme eski hâlinde' 5 { [U]::CubukDurum() -eq $script:ilkDurum }
    Baslat-Kabuk; Kabuk-Hazir; Olsun 'görev çubuğu yeniden gizlendi' 12 { -not [U]::CubukEkranda() }
  }
  Adim 'kaldırma' {
    Baslat-Kabuk '--kaldir'; Olsun 'kaldırma ne yaptığını söyledi' 25 { [U]::Kutu() }; Bekle 400; Resim 'kaldirildi'; [U]::Tus('enter'); Olsun 'süreç kalmadı' 12 { [U]::Surecler().Count -eq 0 }
    Olsun 'açılış kaydı silindi' 4 { -not (Acilis-Kaydi) }; Olsun 'görev çubuğu ekranda' 5 { [U]::CubukEkranda() }; Olsun 'otomatik gizleme eski hâlinde' 3 { [U]::CubukDurum() -eq $script:ilkDurum }; Yaz "  kalan yerel klasör: $(Test-Path "$env:LOCALAPPDATA\Win Bar Desktop") ; exe'nin yanında: $((Get-ChildItem $ev).Name -join ', ')"; Izin-Yok
  }
}

[U]::Bitir()
Kanit
Get-WinEvent -FilterHashtable @{ LogName = 'Application'; Id = 1000, 1002; StartTime = (Get-Date).AddMinutes(-30) } -ErrorAction SilentlyContinue | Where-Object { $_.Message -match 'WinBarDesktop' } | ForEach-Object { Yaz "  WINDOWS HATA KAYDI: $($_.Message -replace '\s+', ' ')" }
Yaz "SONUÇ: $gecen tamam, $($kalanlar.Count) olmadı"; $kalanlar | ForEach-Object { Yaz "  - $_" }
if ($kalanlar.Count) { exit 1 }
