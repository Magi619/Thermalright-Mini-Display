#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use anyhow::{anyhow, Context, Result};
use std::{
    env, ffi::{c_void, OsString}, fs,
    os::windows::{ffi::OsStringExt, process::CommandExt},
    path::{Path, PathBuf},
    process::Command,
    ptr,
    slice,
};
use winreg::{enums::{HKEY_CURRENT_USER, KEY_WRITE}, RegKey};

const APP_NAME: &str = "Thermalright Mini Display";
const APP_EXE: &str = "ThermalrightMiniDisplay.exe";
const UNINSTALL_EXE: &str = "Uninstall.exe";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\ThermalrightMiniDisplay";
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "ThermalrightMiniDisplay";
const CREATE_NO_WINDOW: u32 = 0x08000000;

static APP_PAYLOAD: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/ThermalrightMiniDisplay.exe"));

#[repr(C)]
#[derive(Clone, Copy)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

const FOLDERID_DESKTOP: Guid = Guid {
    data1: 0xB4BFCC3A, data2: 0xDB2C, data3: 0x424C,
    data4: [0xB0, 0x29, 0x7F, 0xE9, 0x9A, 0x87, 0xC6, 0x41],
};
const FOLDERID_PROGRAMS: Guid = Guid {
    data1: 0xA77F5D77, data2: 0x2E2B, data3: 0x44C3,
    data4: [0xA6, 0xA2, 0xAB, 0xA6, 0x01, 0x05, 0x4A, 0x51],
};

#[link(name = "shell32")]
extern "system" {
    fn SHGetKnownFolderPath(
        folder_id: *const Guid,
        flags: u32,
        token: *mut c_void,
        path: *mut *mut u16,
    ) -> i32;
}
#[link(name = "ole32")]
extern "system" {
    fn CoTaskMemFree(memory: *const c_void);
}

fn known_folder(id: &Guid) -> Result<PathBuf> {
    let mut raw: *mut u16 = ptr::null_mut();
    let hr = unsafe { SHGetKnownFolderPath(id, 0, ptr::null_mut(), &mut raw) };
    if hr < 0 || raw.is_null() {
        return Err(anyhow!("Windows could not resolve a required user folder (HRESULT 0x{:08X})", hr as u32));
    }

    let mut length = 0usize;
    unsafe {
        while *raw.add(length) != 0 { length += 1; }
        let wide = slice::from_raw_parts(raw, length);
        let path = PathBuf::from(OsString::from_wide(wide));
        CoTaskMemFree(raw.cast::<c_void>());
        Ok(path)
    }
}

fn local_programs_dir() -> Result<PathBuf> {
    let local = env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .ok_or_else(|| anyhow!("LOCALAPPDATA is unavailable for this Windows user"))?;
    Ok(local.join("Programs").join(APP_NAME))
}

fn ps_quote(value: &str) -> String {
    value.replace('\'', "''")
}

fn run_powershell(script: &str) -> Result<String> {
    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .context("Could not start Windows PowerShell")?;

    if !output.status.success() {
        return Err(anyhow!(
            "Windows integration command failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn show_message(text: &str, title: &str, buttons: &str, icon: &str) -> Result<String> {
    let button_enum = match buttons {
        "YesNo" => "YesNo",
        _ => "OK",
    };
    let icon_enum = match icon {
        "Question" => "Question",
        "Information" => "Information",
        "Error" => "Error",
        _ => "None",
    };
    let script = format!(
        "Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.MessageBox]::Show('{}','{}',[System.Windows.Forms.MessageBoxButtons]::{},[System.Windows.Forms.MessageBoxIcon]::{})",
        ps_quote(text), ps_quote(title), button_enum, icon_enum
    );
    run_powershell(&script)
}

fn create_shortcut(link: &Path, target: &Path, arguments: &str) -> Result<()> {
    if let Some(parent) = link.parent() {
        fs::create_dir_all(parent).with_context(|| format!("Cannot create {}", parent.display()))?;
    }

    let script = format!(
        "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{}'); \
         $s.TargetPath='{}'; $s.WorkingDirectory='{}'; $s.Arguments='{}'; \
         $s.IconLocation='{},0'; $s.Save()",
        ps_quote(&link.to_string_lossy()),
        ps_quote(&target.to_string_lossy()),
        ps_quote(&target.parent().unwrap_or(Path::new(".")).to_string_lossy()),
        ps_quote(arguments),
        ps_quote(&target.to_string_lossy())
    );
    run_powershell(&script)?;
    if !link.is_file() {
        return Err(anyhow!("Windows did not create shortcut {}", link.display()));
    }
    Ok(())
}

fn stop_display_app() {
    let _ = Command::new("taskkill")
        .args(["/F", "/IM", APP_EXE])
        .creation_flags(CREATE_NO_WINDOW)
        .status();
}

fn register_uninstaller(install_dir: &Path, app_path: &Path, uninstaller: &Path) -> Result<()> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (key, _) = hkcu.create_subkey(UNINSTALL_KEY)
        .context("Could not register the application in Windows Installed Apps")?;

    key.set_value("DisplayName", &APP_NAME)?;
    key.set_value("DisplayVersion", &VERSION)?;
    key.set_value("Publisher", &"Magi619")?;
    key.set_value("InstallLocation", &install_dir.to_string_lossy().to_string())?;
    key.set_value("DisplayIcon", &app_path.to_string_lossy().to_string())?;
    key.set_value(
        "UninstallString",
        &format!("\"{}\" --uninstall", uninstaller.display()),
    )?;
    key.set_value("NoModify", &1u32)?;
    key.set_value("NoRepair", &1u32)?;
    Ok(())
}

fn install() -> Result<()> {
    let confirmation = show_message(
        "Install Thermalright Mini Display for the current Windows user?\n\nNo administrator permission is required.",
        APP_NAME,
        "YesNo",
        "Question",
    )?;
    if confirmation != "Yes" {
        return Ok(());
    }

    let install_dir = local_programs_dir()?;
    fs::create_dir_all(&install_dir)
        .with_context(|| format!("Cannot create {}", install_dir.display()))?;

    stop_display_app();

    let app_path = install_dir.join(APP_EXE);
    fs::write(&app_path, APP_PAYLOAD).context("Could not extract the embedded display application")?;

    let setup_path = env::current_exe().context("Cannot locate the setup executable")?;
    let uninstaller_path = install_dir.join(UNINSTALL_EXE);
    fs::copy(&setup_path, &uninstaller_path)
        .context("Could not install the uninstaller")?;

    let start_menu = known_folder(&FOLDERID_PROGRAMS)?.join(APP_NAME);
    create_shortcut(&start_menu.join("Thermalright Mini Display.lnk"), &app_path, "")?;
    create_shortcut(&start_menu.join("Uninstall Thermalright Mini Display.lnk"), &uninstaller_path, "--uninstall")?;
    create_shortcut(&known_folder(&FOLDERID_DESKTOP)?.join("Thermalright Mini Display.lnk"), &app_path, "")?;

    register_uninstaller(&install_dir, &app_path, &uninstaller_path)?;

    show_message(
        "Installation completed successfully. Thermalright Mini Display will now start.\n\nYour display settings are kept separately in your Windows user profile.",
        APP_NAME,
        "OK",
        "Information",
    )?;

    Command::new(&app_path)
        .spawn()
        .context("The application was installed, but Windows could not launch it")?;
    Ok(())
}

fn remove_uninstall_registration() {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let _ = hkcu.delete_subkey_all(UNINSTALL_KEY);
    if let Ok(run_key) = hkcu.open_subkey_with_flags(RUN_KEY, KEY_WRITE) {
        let _ = run_key.delete_value(RUN_VALUE);
    }
}

fn uninstall() -> Result<()> {
    let install_dir = local_programs_dir()?;
    let current_exe = env::current_exe().context("Cannot locate the uninstaller")?;
    let expected_uninstaller = install_dir.join(UNINSTALL_EXE);

    let actual = current_exe.canonicalize().unwrap_or(current_exe.clone());
    let expected = expected_uninstaller.canonicalize().unwrap_or(expected_uninstaller.clone());
    if !actual.to_string_lossy().eq_ignore_ascii_case(&expected.to_string_lossy()) {
        return Err(anyhow!("Run Uninstall.exe from the installed Thermalright Mini Display folder."));
    }

    let confirmation = show_message(
        "Uninstall Thermalright Mini Display?\n\nYour saved settings will be kept.",
        APP_NAME,
        "YesNo",
        "Question",
    )?;
    if confirmation != "Yes" {
        return Ok(());
    }

    stop_display_app();

    let start_menu = known_folder(&FOLDERID_PROGRAMS)?.join(APP_NAME);
    let _ = fs::remove_dir_all(&start_menu);
    let _ = fs::remove_file(known_folder(&FOLDERID_DESKTOP)?.join("Thermalright Mini Display.lnk"));
    remove_uninstall_registration();

    let cleanup = format!(
        "Start-Sleep -Seconds 2; Remove-Item -LiteralPath '{}' -Recurse -Force -ErrorAction SilentlyContinue",
        ps_quote(&install_dir.to_string_lossy())
    );
    Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &cleanup])
        .current_dir(env::temp_dir())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .context("Could not schedule removal of the installed program files")?;

    show_message(
        "Thermalright Mini Display has been removed. Your saved settings were left in your Windows user profile.",
        APP_NAME,
        "OK",
        "Information",
    )?;
    Ok(())
}

fn main() {
    let result = if env::args().any(|arg| arg == "--uninstall") {
        uninstall()
    } else {
        install()
    };

    if let Err(error) = result {
        let _ = show_message(
            &format!("The operation could not be completed.\n\n{error:#}"),
            APP_NAME,
            "OK",
            "Error",
        );
        std::process::exit(1);
    }
}
