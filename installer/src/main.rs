#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use anyhow::{anyhow, Context, Result};
use std::{env, fs, path::{Path, PathBuf}, process::Command};
use windows::{
    core::PCWSTR,
    Win32::{
        Foundation::HKEY,
        System::Registry::{
            RegCloseKey, RegCreateKeyExW, RegDeleteKeyW, RegSetValueExW, HKEY_CURRENT_USER,
            KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ,
        },
        UI::Shell::{FOLDERID_Desktop, FOLDERID_Programs, SHGetKnownFolderPath, KF_FLAG_DEFAULT},
    },
};

const APP_NAME: &str = "Thermalright Mini Display";
const EXE_NAME: &str = "ThermalrightMiniDisplay.exe";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\ThermalrightMiniDisplay";

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }

fn known_folder(id: &windows::core::GUID) -> Result<PathBuf> {
    let p = unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None) }
        .context("Could not locate Windows known folder")?;
    let s = unsafe { p.to_string() }.context("Invalid Windows folder path")?;
    Ok(PathBuf::from(s))
}

fn ps_quote(s: &str) -> String { s.replace('\'', "''") }

fn create_shortcut(link: &Path, target: &Path, working_dir: &Path) -> Result<()> {
    let script = format!(
        "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{}');$s.TargetPath='{}';$s.WorkingDirectory='{}';$s.Save()",
        ps_quote(&link.to_string_lossy()), ps_quote(&target.to_string_lossy()), ps_quote(&working_dir.to_string_lossy())
    );
    let status = Command::new("powershell.exe")
        .args(["-NoProfile","-NonInteractive","-ExecutionPolicy","Bypass","-Command",&script])
        .status().context("Could not create Windows shortcut")?;
    if !status.success() { return Err(anyhow!("Windows shortcut creation failed")); }
    Ok(())
}

fn reg_string(subkey: &str, name: &str, value: &str) -> Result<()> {
    let key_name = wide(subkey);
    let value_name = wide(name);
    let data = wide(value);
    let mut key = HKEY::default();
    unsafe {
        RegCreateKeyExW(HKEY_CURRENT_USER, PCWSTR(key_name.as_ptr()), 0, None,
            REG_OPTION_NON_VOLATILE, KEY_WRITE, None, &mut key, None)
            .ok().context("Cannot create uninstall registry key")?;
        let result = RegSetValueExW(key, PCWSTR(value_name.as_ptr()), 0, REG_SZ,
            Some(std::slice::from_raw_parts(data.as_ptr().cast::<u8>(), data.len()*2)));
        let _ = RegCloseKey(key);
        result.ok().context("Cannot write uninstall registry value")?;
    }
    Ok(())
}

fn install(source: &Path) -> Result<()> {
    let base = env::var_os("LOCALAPPDATA").map(PathBuf::from)
        .ok_or_else(|| anyhow!("LOCALAPPDATA is not available"))?;
    let install_dir = base.join("Programs").join("Thermalright Mini Display");
    fs::create_dir_all(&install_dir).context("Cannot create installation directory")?;
    let src = source.join(EXE_NAME);
    if !src.is_file() { return Err(anyhow!("{} was not found beside the installer", EXE_NAME)); }
    let dest = install_dir.join(EXE_NAME);
    fs::copy(&src, &dest).context("Cannot copy application")?;

    let programs_dir = known_folder(&FOLDERID_Programs)?.join("Thermalright Mini Display");
    fs::create_dir_all(&programs_dir)?;
    create_shortcut(&programs_dir.join("Thermalright Mini Display.lnk"), &dest, &install_dir)?;
    create_shortcut(&known_folder(&FOLDERID_Desktop)?.join("Thermalright Mini Display.lnk"), &dest, &install_dir)?;

    let uninstaller = env::current_exe()?.to_string_lossy().to_string();
    reg_string(UNINSTALL_KEY, "DisplayName", APP_NAME)?;
    reg_string(UNINSTALL_KEY, "DisplayVersion", VERSION)?;
    reg_string(UNINSTALL_KEY, "Publisher", "Magi619")?;
    reg_string(UNINSTALL_KEY, "InstallLocation", &install_dir.to_string_lossy())?;
    reg_string(UNINSTALL_KEY, "DisplayIcon", &dest.to_string_lossy())?;
    reg_string(UNINSTALL_KEY, "UninstallString", &format!("\"{}\" --uninstall", uninstaller))?;

    Command::new(&dest).spawn().context("Installed, but could not launch the application")?;
    Ok(())
}

fn uninstall() -> Result<()> {
    let programs = known_folder(&FOLDERID_Programs)?.join("Thermalright Mini Display");
    let _ = fs::remove_file(programs.join("Thermalright Mini Display.lnk"));
    let _ = fs::remove_dir(&programs);
    let _ = fs::remove_file(known_folder(&FOLDERID_Desktop)?.join("Thermalright Mini Display.lnk"));

    let local = env::var_os("LOCALAPPDATA").map(PathBuf::from)
        .ok_or_else(|| anyhow!("LOCALAPPDATA missing"))?;
    let install_dir = local.join("Programs").join("Thermalright Mini Display");
    if install_dir.exists() { fs::remove_dir_all(&install_dir).context("Cannot remove installed application")?; }

    let key = wide(UNINSTALL_KEY);
    unsafe { let _ = RegDeleteKeyW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr())); }
    Ok(())
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let result = if args.iter().any(|a| a == "--uninstall") { uninstall() }
        else {
            match env::current_exe() {
                Ok(exe) => install(exe.parent().unwrap_or(Path::new("."))),
                Err(e) => Err(anyhow!(e)),
            }
        };
    if let Err(e) = result {
        let message = format!("{}\n\n{}", APP_NAME, e).replace('\'', "''");
        let script = format!("Add-Type -AssemblyName PresentationFramework;[System.Windows.MessageBox]::Show('{}','Thermalright Mini Display') | Out-Null", message);
        let _ = Command::new("powershell.exe").args(["-NoProfile","-Command",&script]).status();
        std::process::exit(1);
    }
}
