# Thermalright Mini Display — Rust Installer

This crate provides a small Windows installer/uninstaller written in Rust. The existing native C++/Win32 display application is retained unchanged and shipped as the payload.

## Build

Install Rust stable and the MSVC target:

```powershell
rustup target add x86_64-pc-windows-msvc
cargo build --release --target x86_64-pc-windows-msvc
```

Place `ThermalrightMiniDisplay.exe` in the same directory as the installer and launch the installer.

## Install behaviour

- Per-user install to `%LOCALAPPDATA%\Programs\Thermalright Mini Display`.
- Creates Start Menu and Desktop shortcuts.
- Registers DisplayName, DisplayVersion, Publisher, InstallLocation, DisplayIcon and UninstallString under HKCU Uninstall.
- Launches the installed application after setup.
- Does not require administrator elevation.

Run the setup executable with `--uninstall` to remove the installed files and owned shortcuts.

## Architecture

The display engine remains native C++/Win32, retaining its tested USB HID protocol and low runtime overhead. Rust is used for installation and uninstallation only. This avoids an unnecessary rewrite of hardware communication code.
