<p align="center">
  <a href="README.md">English</a> · <a href="README.ru.md">Русский</a>
</p>

<div align="center">
  <img src="crates/desktop-reveal/assets/app-icon.png" width="104" alt="DesktopReveal app icon">
  <h1>DesktopReveal</h1>
  <p>macOS-inspired desktop reveal for Windows 11, written in Rust.</p>
  <a href="https://github.com/DimaSelovek/DesktopReveal/releases"><strong>Download for Windows x64</strong></a>
</div>

## Features

DesktopReveal hides the current windows when you click an empty area of the desktop, then restores the same windows on the next click. It runs independently of RustShell and does not replace Windows Explorer.

- Choose a regular click, Ctrl + click, or hotkey-only mode. Optional Ctrl + Alt + D.
- Animate windows towards the nearest edge or a fixed direction, with adjustable duration, spacing and window limit.
- Apply the effect to all monitors or the primary monitor, with configurable process exclusions.
- Native Win32 / DirectComposition visuals, glass-style settings and draggable spring switches.
- Optional startup and tray operation. Fullscreen/game safeguards remain enabled.

## Install

Download the Windows x64 ZIP from Releases, extract it, and run `DesktopReveal.exe`. Select the settings and click **Применить** (Apply). The settings UI is currently in Russian. No installer or administrator privileges are required. The executable is unsigned.

The optional double-animation setting temporarily suppresses the Windows minimize animation only during the custom transition, then restores the prior setting. It is off by default. The final handoff may keep a single displayed transition frame in volatile RAM for a fraction of a second; it is never saved or transmitted. Configuration is stored in `%LOCALAPPDATA%\DesktopReveal\config.json`.

## Build from source

Windows x64, Rust MSVC (1.90+), Visual Studio C++ Build Tools, and Windows SDK:

```powershell
cargo test --release --locked -p desktop-reveal
cargo build --release --locked -p desktop-reveal
```

The executable is in `target/release/DesktopReveal.exe`. No RustShell checkout is required.

## License & credits

DesktopReveal is distributed under GPL-3.0-only. See [LICENSE](LICENSE) and [THIRD_PARTY.md](THIRD_PARTY.md). Includes selected components from Smooth and WinRust, with their original licenses retained. Interface design by DimaSelovek; development assisted by Astra and Gipitik.
