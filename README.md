<p align="center"><img src="app/icons/128.png" width="96" alt=""></p>
<h1 align="center">winloom</h1>
<p align="center">Your Windows tools in one app. <a href="README.tr.md">Türkçe</a></p>

Every small need on Windows tends to bring its own program, tray icon and leftovers. In winloom each tool is a
**module**: turn on the ones you want, and the rest neither run nor show up. A module you turn off puts back what it
changed on the system.

## Modules

| | |
| --- | --- |
| **VPN** | Runs [tunnel](https://github.com/matrixdurden/tunnel): VPN, DPI or off. A weekly plan, special dates, and rules by network and by app |
| **Screenshot** | Freezes the screen; pick an area or a window, draw on it, copy, save, or pin it to the screen |
| **Dock** | A dock and a top bar in place of the taskbar |
| **Wallpaper** | Videos, pictures and slideshows, separately for each screen |
| **Sound** | Switch devices with one key, set the volume and output per app, save presets |
| **Soundboard** | Plays sounds straight into your microphone, with no virtual microphone |
| **Lights** | Matches your lights to the screen, the music or the hour |
| **Battery** | Three gears: plugged in, out, survival. Learns the time left from how you use it |
| **Clicker** | Repeats a click, the wheel, a key or a recording while you hold a key |

## The weekly plan

Give each day a mode: VPN, DPI, off or free. Add hours within a day and special dates, or rules such as "VPN on the
school Wi-Fi" and "DPI while this game runs". When you pick a mode by hand, the plan waits until its next change, or for
as long as you choose. If the server does not answer, it can fall back to DPI.

Windows asks for administrator permission **once**, so the mode can change while you are away.

## Appearance

Eight themes to start from; the background, accent, density, corners, font, transparency and weave each have their own
setting. Themes can be shared as files.

## Build

Built for Windows from inside WSL (`x86_64-pc-windows-gnu`, MinGW, Node 22+, Rust 1.90+).

```bash
make test      # checks
make build     # winloom.exe + WebView2Loader.dll
make install   # %LOCALAPPDATA%\Programs\winloom; no administrator rights
```

Writing a module: [docs/MODUL.md](docs/MODUL.md) (Turkish).

## Uninstall

Settings › Uninstall, or Windows' list of apps. Settings, tasks and registry entries go too; `tunnel` stays.

[MIT](LICENSE)
