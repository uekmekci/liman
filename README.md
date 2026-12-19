<p align="center"><img src="simge.png" width="96" alt="Liman"></p>

# Liman

**English** · [Türkçe](README.tr.md)

### [⬇ Download Liman.exe](https://github.com/uekmekci/liman/releases/latest/download/Liman.exe)

Windows 10/11, 64-bit · single file, about 71 MB · no install, no .NET needed

Liman ("harbor" in Turkish) is a desktop shell layer for Windows 10/11: a dock that replaces the taskbar, a launcher, a control center and desktop widgets, in one small WPF program.

## Features

- **Dock** – pinned and running apps, now-playing card, battery / RAM / CPU ring. Bottom, top, left or right; glass, fully transparent or blurred.
- **Window previews** – hover a running app to see live thumbnails of its windows side by side; browsers and File Explorer also list their tabs by name.
- **Launcher** – search, all apps, pinned apps, app groups (folders), recent files, power menu.
- **Control center** – Wi-Fi networks, Bluetooth devices, brightness, volume, media controls, theme color and transparency.
- **Desktop widgets** – a large clock (thin or bold, three sizes) and a weather card with animated conditions, hourly values and a 14-day forecast. The card can be collapsed.
- **Now-playing bar** – a thin bar at the top of the screen, only while something is playing.
- **Calculator** – a clean, keyboard-friendly calculator with live results and history.
- **Screenshot tool** – select an area, draw on it (pen, highlighter, box, arrow), copy or save. Opens with PrtSc or from the control center.

## Install

1. [Download Liman.exe](https://github.com/uekmekci/liman/releases/latest/download/Liman.exe) (older versions are under [Releases](../../releases)). No .NET install is needed.
2. Put it in a permanent folder (settings are stored next to the exe) and run it.
3. Right-click the dock → **Açılışta başlat** to start it with Windows.

While Liman runs, the Windows taskbar is hidden; right-click the dock to bring it back or to quit. If the taskbar ever stays hidden, run `Liman.exe --geri`.

The interface is currently in Turkish.

## Build

Requires the .NET 11 SDK on Windows.

```
dotnet publish -c Release -r win-x64 --self-contained false -p:PublishSingleFile=true -o yayin
yayin\Liman.exe --test
```

Portable single file (no runtime needed):

```
dotnet publish -c Release -r win-x64 --self-contained true -p:PublishSingleFile=true -p:IncludeAllContentForSelfExtract=true -p:EnableCompressionInSingleFile=true -o tasinabilir
```

## Author

Made by [uekmekci](https://uekmekci.github.io) — more apps and games on the site.

## Privacy

Weather comes from [Open-Meteo](https://open-meteo.com); the city name from BigDataCloud's reverse geocoding. Liman sends them your approximate location (rounded to about 1 km) and nothing else. To use a fixed city instead, put its name in a `sehir.txt` file next to the exe.

## License

[MIT](LICENSE)
