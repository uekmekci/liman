<p align="center"><img src="simge.png" width="96" alt="Win Bar Desktop"></p>

# Win Bar Desktop

**English** · [Türkçe](README.tr.md)

### [⬇ Download WinBarDesktop.exe](https://github.com/uekmekci/win-bar-desktop/releases/latest/download/WinBarDesktop.exe)

Windows 10 (1809 or later) and 11, 64-bit · one file, about 8.8 MB · no install, no runtime, no graphics driver needed

A desktop shell layer for Windows: a bar that replaces the taskbar, a launcher, a control center, a desktop clock with weather, a file manager, a calculator and a screenshot tool, all in one small program written in Rust.

![Desktop with the clock, the weather card and the bar](docs/desktop.png)

**The bar is a horizon line.** A light travels along it the way the sun, and at night the moon, moves over your city. Panels rise out of the line. The digits of the desktop clock stand on it and the sun passes behind them. Drag the light and the whole desktop, weather included, shows that hour; let go and it returns to now.

![Dragging the light across a day](docs/day.webp)

| Launcher | Control center |
|---|---|
| ![Launcher](docs/launcher.png) | ![Control center](docs/control-center.png) |

| File manager | 14-day forecast |
|---|---|
| ![File manager](docs/files.png) | ![14-day forecast](docs/forecast.png) |

| Calculator | Screenshot tool |
|---|---|
| ![Calculator](docs/calculator.png) | ![Screenshot tool](docs/screenshot.png) |

## Built not to freeze

Version 3 is a complete rewrite in Rust. The old .NET version could stall on slow PCs, so the new one follows one rule: the interface never waits for anything.

- **Slow work happens elsewhere.** Files, the registry, the network, icons and other programs' windows are handled in the background, each with a time limit.
- **Other vendors' code stays outside.** Shell extensions and icon handlers run in a helper process. If one hangs, the helper is closed and started again; the bar does not notice.
- **No graphics driver needed.** Everything is drawn on the processor, on a thread of its own, so a missing or faulty driver cannot stop it.
- **Idle means idle.** When nothing changes, nothing is drawn.
- **The taskbar always comes back.** A small guard process restores the Windows taskbar and restarts the bar if the program is ever killed.

Measured with the released file:

- Idle: 0.0 ms of processor time per second. The main process uses about 30–50 MB of memory.
- Limited to two processor cores while the launcher, the control center and the bar were in use, the interface never took longer than 6 ms to answer.
- Every push runs the full set of tests and real clicks on three machines that are not mine: Windows Server 2022, Windows Server 2025 and Windows 11 on ARM. Explorer is frozen, the program is crashed on purpose, the resolution and the scale are changed, and the taskbar has to come back every time.

You can run the same check on your own PC: `WinBarDesktop.exe --tani` writes the results to `tani.txt`.

## Features

- **Bar** – pinned and running apps (drag to reorder, drag onto the desktop to take one out), folders, the playing track with its controls, and a battery, memory or processor gauge that lists the five heaviest programs when you hover over it. Bottom, top, left or right; glass, frosted or fully transparent. When a window is maximized, the bar steps back to a thin line of light.
- **Window previews** – hover over a running app to see its windows side by side; browser and File Explorer tabs are listed by name.
- **Launcher** – one box that finds apps, files and Windows settings and does sums. Pinned apps, groups, recent files, and a strip of letters that jumps through the full list. Ctrl+Alt+Space opens it from anywhere.
- **Control center** – Wi-Fi networks, Bluetooth devices, volume per output and per app, brightness of built-in and external screens, power mode, night light, media.
- **Desktop** – six clock designs in three sizes, and a weather card with a live sky, hourly values and a 14-day forecast.

  ![Clock designs](docs/clocks.png)
- **File manager** – tabs, two panes (F6), preview for pictures, text, audio, video and PDF, search by name or content in subfolders, undo and redo, zip, batch rename, network places, a built-in FTP / FTPS client, and the commands of your shell extensions. It can open folders in place of File Explorer (Ayarlar → Sistem, off by default).
- **Calculator** – made for the keyboard, with history, unit conversion and exact decimals.
- **Screenshot tool** (PrtScn) – select an area or a window, draw, cover private parts, number the steps, take the text out of the picture, then copy, save or pin it on top of the screen.
- **Repeat last command** – Ctrl+Alt+R runs again the last app, file or shortcut you opened.
- **Folder looks** – keep the Windows folder icon or pick one of five designs: Ufuk (takes the colours of the sky), Kâğıtlı (yellow, with paper), Mavi (blue), Cam (glass) and Çizgi (outline). Used in the file manager, the launcher and the bar.
- **Updates itself** – when a new version is out a card says so; one click downloads it, checks it and replaces the old one. If anything goes wrong the old version stays.
- **Settings** – every option in one searchable window (right-click the bar → Ayarlar).

The interface is in Turkish. Everything can be reached with the keyboard and has a name for screen readers.

## Install

1. [Download WinBarDesktop.exe](https://github.com/uekmekci/win-bar-desktop/releases/latest/download/WinBarDesktop.exe) and put it in a folder where it can stay; settings are kept next to it.
2. Run it. It hides the Windows taskbar and asks whether that is fine; if you do not answer, the taskbar comes back. If you choose "Böyle kalsın" (keep it), the program also starts with Windows from then on (turn it off in Ayarlar → Sistem → **Windows ile başlat**).

**Coming from 2.x:** run the new exe while the old version is running. It offers to close it and takes over your settings, pinned apps, folders and groups, even from another folder.

The exe is not code-signed yet, so Windows may show a warning at the first start. The SHA-256 of each version is on its [release page](../../releases), and you can build the program yourself.

**To remove it:** Ayarlar → Hakkında → **Bilgisayardan kaldır** (or `WinBarDesktop.exe --kaldir`) puts back everything that was changed in Windows; then delete the folder. If the taskbar ever stays hidden, run `WinBarDesktop.exe --geri`.

## Build

You need [Rust](https://rustup.rs) and the Visual Studio C++ build tools. The only dependency is Microsoft's own `windows` crate.

```
cargo build --release
cargo test --profile hizli
```

The program is `target\release\WinBarDesktop.exe`. [MIMARI.md](MIMARI.md) (in Turkish) explains how it is put together and which rules the code keeps.

## Privacy

No account, no telemetry. The program uses the network for two things of its own. A few times a day it asks GitHub for the latest version number; nothing about you is sent, and you can turn it off in Ayarlar → Hakkında. The other is the weather: [Open-Meteo](https://open-meteo.com) gets your approximate location (rounded to about 1 km) or the city you typed. BigDataCloud turns the location into a city name; if Windows location is off, it estimates the city from your internet address. To use a fixed city, enter it in Ayarlar → Hava.

## Author

Made by [uekmekci](https://uekmekci.github.io); more apps and games are on the site.

## License

[MIT](LICENSE)
