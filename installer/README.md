# Thermalright Mini Display — Standalone Rust Installer

The setup program is written in Rust. It embeds the existing native C++/Win32 display application at build time and ships as **one standalone Windows x64 Setup EXE**. The C++ display engine and its USB HID protocol are not rewritten.

## Build on Windows

Requirements:
- Visual Studio 2022 or newer with the Desktop development with C++ workload and Windows 10/11 SDK.
- Rust stable with the `x86_64-pc-windows-msvc` target.

From the repository root:

```powershell
BUILD_CPP_APP.bat
New-Item -ItemType Directory -Force installer\assets | Out-Null
Copy-Item publish\ThermalrightMiniDisplay.exe installer\assets\ThermalrightMiniDisplay.exe
cargo build --manifest-path installer\Cargo.toml --release --target x86_64-pc-windows-msvc
```

Output:
`installer\target\x86_64-pc-windows-msvc\release\ThermalrightMiniDisplaySetup.exe`

The payload in `installer\assets` is generated during the build and is intentionally not committed to source control. `build.rs` embeds it into the Rust executable using `include_bytes!`.

## Install experience

- One standalone Setup EXE; no sidecar application EXE or runtime download is required.
- Per-user installation at `%LOCALAPPDATA%\Programs\Thermalright Mini Display`.
- No administrator elevation.
- Start Menu shortcuts for the application and uninstaller, plus a Desktop shortcut.
- Registration in Windows Settings → Apps → Installed apps.
- Launches the display app after successful installation.
- The setup binary is copied into the installation folder as `Uninstall.exe`, so the original download can be deleted.

## Uninstall behaviour

Use Windows Installed apps or the Start Menu uninstaller. The uninstaller closes the display process, removes the app shortcuts and uninstall registration, and then removes the installed program directory. The app's user settings are deliberately preserved in the separate Local AppData settings folder.

## Architecture

Rust is responsible for setup/uninstall, Windows shortcuts and registry integration. The existing C++/Win32 program remains responsible for the Thermalright BA120 display, USB HID communication, image/GIF decoding and tray operation. Installer code therefore does not add CPU or memory overhead while the display application is running.
