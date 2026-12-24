<p align="center"><img src="app/icons/128.png" width="96" alt=""></p>
<h1 align="center">winloom</h1>
<p align="center">Your Windows tools in one app. Turn on what you need; what you turn off leaves no trace.</p>
<p align="center">
  <a href="https://github.com/matrixdurden/winloom/releases/latest"><img src="https://img.shields.io/github/v/release/matrixdurden/winloom?label=version&color=e2654a" alt="Latest version"></a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-2b2b2b" alt="Windows 10 and 11">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-2b2b2b" alt="MIT license"></a>
  · <a href="README.tr.md">Türkçe</a>
</p>

<p align="center"><img src="docs/img/home.png" width="860" alt="winloom's home page: the VPN status and weekly plan, with cards for sound, battery, clicker and dock"></p>

## Install

Open PowerShell and paste:

```powershell
irm https://github.com/matrixdurden/winloom/raw/main/install.ps1 | iex
```

It downloads the latest release, checks its SHA-256 and installs it into `%LOCALAPPDATA%\Programs\winloom`. No
administrator rights, no setup wizard. Running the same line again repairs or updates it.

**It updates itself.** winloom looks at its GitHub releases every few hours, downloads a new version in the background,
verifies it, and installs it the next time it starts, or right away from *Settings › Updates*. Nothing changes while
you work, and an update that fails puts the old files back.

## Why

Every small need on Windows tends to bring its own program, tray icon and leftovers. In winloom each tool is a
**module**. Turn on the ones you want; the rest neither run nor show up. A module you turn off puts back what it
changed: the taskbar, your wallpaper, your power settings.

## Modules

### VPN and anti-censorship

<img src="docs/img/vpn.png" width="430" align="right" alt="VPN page">

Runs [tunnel](https://github.com/matrixdurden/tunnel): **VPN**, **DPI** (past the filter, over your own connection)
or **off**.

- A **weekly plan**: give each day a mode, split days into hours, add special dates.
- **Rules** such as "VPN on the school Wi-Fi" and "DPI while this game runs".
- A mode picked by hand holds until the plan's next change, or for as long as you choose.
- Falls back to DPI when the server does not answer.
- Live speed, data used by day and by app, and a network test.
- Windows asks for administrator permission **once**, so the mode can change while you are away.

<br clear="right">

### Sound

<img src="docs/img/sound.png" width="430" align="right" alt="Sound page">

- Switch the output or the microphone with one key; mute every microphone at once.
- Volume and output device **for each app**.
- Presets such as "headphones + headset mic" or "speakers + webcam mic".
- Pauses the music when the headphones are unplugged.

<br clear="right">

### Soundboard

<img src="docs/img/soundboard.png" width="430" align="right" alt="Soundboard page">

- Plays sounds **straight into your microphone**, with no virtual microphone driver.
- A shortcut for each sound, folders, and a filter.
- Saves the last 10 seconds of what you heard as a new sound.
- Finds new sounds to add.

<br clear="right">

### Screenshot

<img src="docs/img/screenshot.png" width="430" align="right" alt="Screenshot page">

- Freezes the screen the moment you press: drag an area or click a window.
- Draw on it: pen, marker, line, arrow, box, circle, text, numbered steps and blur.
- Copy it, save it, or **pin** it on top of everything.
- The same area again, the whole screen, a delay, the pointer.

<br clear="right">

### Dock

<img src="docs/img/dock.png" width="430" align="right" alt="Dock page">

- A dock in place of the taskbar, on one screen or on each.
- Pinned and open apps, badges, folders that open as a stack.
- Network, volume, battery, the clock and hidden icons.
- Size, edge, magnifier, and whether it keeps its space, steps aside or hides. The taskbar comes back when the dock
  closes, even if winloom crashes.

<br clear="right">

### Battery

<img src="docs/img/battery.png" width="430" align="right" alt="Battery page">

- Three gears: **plugged in**, **out** and **survival**, picked by themselves as you plug in and out.
- Learns how long a charge lasts from how you use it.
- Rules for apps: a game gets full power, a browser the efficient graphics.
- Warns when it runs low, and tells you when to unplug to keep the battery healthy.

<br clear="right">

### Lights

<img src="docs/img/lights.png" width="430" align="right" alt="Lights page">

- Colour, brightness, effects and scenes for your Bluetooth lights.
- Follow the screen or the music, or change by the hour.

<br clear="right">

### Clicker

<img src="docs/img/clicker.png" width="430" align="right" alt="Clicker page">

- Repeats a click, the wheel, a key or a recording while you hold a key, or until you press it again.
- Speed and limits; triggers that work only in one app.

<br clear="right">

### Wallpaper

<img src="docs/img/wallpaper.png" width="430" align="right" alt="Shader studio">

- Videos, pictures, slideshows and shaders behind your icons, separately for each screen.
- **A shader studio like Shadertoy**: Common, Buffer A–D, Cube A, Image and Sound passes, and four channels for each.
- A channel takes your pictures, videos and music, 360° photos, what is playing, the microphone, the camera, the
  keyboard, or built-in textures, surroundings and 3D noise.
- Examples to start from: a 3D scene, your picture in 3D, a mirror in the sky, a cloud, water, music, sound.
- One for the day and one for the night, or one for each weekday.
- Clocks and widgets on the desktop.
- Rests when a window covers the desktop or when you are on battery.

<br clear="right">

## Make it yours

<img src="docs/img/themes.png" width="430" align="right" alt="Appearance page">

- Eight themes to start from, dark and light.
- Accent, background, depth, contrast, density, corners, font, transparency and the loom weave each have their own
  setting.
- Themes can be shared as files.
- Global shortcuts for any module's action; Ctrl K searches every page and setting.
- English and Turkish.

<br clear="right">

## Uninstall

*Settings › Uninstall*, or Windows' list of apps. Settings, scheduled tasks and registry entries go too. The `tunnel`
program stays; `tunnel remove` takes it away.

## Build

Built for Windows from inside WSL (Rust 1.90+, MinGW for `x86_64-pc-windows-gnu`, Node 22+) with Tauri 2, Rust and
Svelte 5.

```bash
make ui        # the interface in a browser, with a fake back end
make test      # checks and tests
make install   # build and install into %LOCALAPPDATA%\Programs\winloom
make release   # publish v<version> on GitHub, with docs/notes/<version>.md as its notes
```

Writing a module: [docs/MODUL.md](docs/MODUL.md) (Turkish). What changed in each version:
[releases](https://github.com/matrixdurden/winloom/releases).

[MIT](LICENSE)
