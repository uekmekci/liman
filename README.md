<p align="center"><img src="simge.png" width="96" alt="Win Bar Desktop"></p>

# Win Bar Desktop

**English** · [Türkçe](README.tr.md)

### [⬇ Download WinBarDesktop.exe](https://github.com/uekmekci/win-bar-desktop/releases/latest/download/WinBarDesktop.exe)

Windows 10/11, 64-bit · single file, about 71 MB · no install, no .NET needed

Win Bar Desktop is a desktop shell layer for Windows 10/11: a dock that replaces the taskbar, a launcher, a control center and desktop widgets, in one small WPF program.

![Desktop: clock, weather card and dock](docs/desktop.png)

| Launcher | Control center |
|---|---|
| ![Launcher](docs/launcher.png) | ![Control center](docs/control-center.png) |

| Calculator | 14-day forecast |
|---|---|
| ![Calculator](docs/calculator.png) | ![Forecast](docs/forecast.png) |

## Features

- **Dock** – three glass islands with hairline borders (launcher · apps · status): pinned and running apps (drag to reorder, right-click to pin; control-center shortcuts can be pinned too), now-playing card, battery / RAM / CPU ring. Bottom, top, left or right; glass, fully transparent or blurred.
- **Dock folders** – put pinned apps into a folder on the dock (right-click an icon, or drop it onto a folder); click the folder to open it.
- **Settings window** – every option in one place (right-click the dock → Ayarlar): colour, transparency, dock style and position, gauge, clock, weather city, start with Windows.
- **File manager** – own explorer in a modern glass design: tabs in the title bar, sidebar with drive usage bars, command bar, dual pane (F6), preview pane (images, text, audio/video, PDF thumbnails), thumbnail view that stays fast in huge folders, search in subfolders by name or file content, undo / redo for file operations (Ctrl+Z / Ctrl+Y), network places (\\computer shares, mapped drives) and a built-in FTP / FTPS client, shell extension commands (WinRAR, antivirus, Send to…) inside its own dark menu, favourites, instant filter, drag & drop, zip, batch rename; can replace Windows Explorer for opening folders (Settings, off by default).
- **Clock designs** – thin, bold, with seconds, analog, stacked, seconds ring (Settings → Saat).

  ![Clock designs](docs/clocks.png)
- **Window previews** – hover a running app to see live thumbnails of its windows side by side; browsers and File Explorer also list their tabs by name.
- **Launcher** – search, all apps, pinned apps, app groups (folders), recent files, power menu.
- **Control center** – Wi-Fi networks, Bluetooth devices, brightness, volume, media controls, theme color and transparency.
- **Desktop widgets** – a large clock (thin or bold, three sizes) and a weather card with animated conditions, hourly values and a 14-day forecast. The card can be collapsed.
- **Now-playing bar** – a thin bar at the top of the screen, only while something is playing.
- **Calculator** – a clean, keyboard-friendly calculator with live results and history.
- **Repeat last command** – Ctrl+Alt+R (or the control-center button, which can also be pinned to the dock) runs again the last app, file or shortcut you opened. Remembered across restarts.
- **Screenshot tool** – select an area, draw on it (pen, highlighter, box, arrow), copy or save. Opens with PrtSc or from the control center.

## Install

1. [Download WinBarDesktop.exe](https://github.com/uekmekci/win-bar-desktop/releases/latest/download/WinBarDesktop.exe) (older versions are under [Releases](../../releases)). No .NET install is needed.
2. Put it in a permanent folder (settings are stored next to the exe) and run it.
3. Right-click the dock → **Açılışta başlat** to start it with Windows.

While it runs, the Windows taskbar is hidden; right-click the dock to bring it back or to quit. If the taskbar ever stays hidden, run `WinBarDesktop.exe --geri`.

The interface is currently in Turkish.

## Build

Requires the .NET 11 SDK on Windows.

```
dotnet publish -c Release -r win-x64 --self-contained false -p:PublishSingleFile=true -o yayin
yayin\WinBarDesktop.exe --test
```

Portable single file (no runtime needed):

```
dotnet publish -c Release -r win-x64 --self-contained true -p:PublishSingleFile=true -p:IncludeAllContentForSelfExtract=true -p:EnableCompressionInSingleFile=true -o tasinabilir
```

## Author

Made by [uekmekci](https://uekmekci.github.io) — more apps and games on the site.

## Privacy

Weather comes from [Open-Meteo](https://open-meteo.com); the city name from BigDataCloud's reverse geocoding. The program sends them your approximate location (rounded to about 1 km) and nothing else. To use a fixed city instead, put its name in a `sehir.txt` file next to the exe.

## License

[MIT](LICENSE)
