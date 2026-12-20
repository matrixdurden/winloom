//! Kurulum ve kaldırma: Başlat menüsü kısayolu, Windows'un uygulama listesi, oturumla başlama.
//! Hepsi kullanıcının kendi hesabında; yönetici izni istemez.

use std::path::{Path, PathBuf};

use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree, IPersistFile};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::UI::Shell::{FOLDERID_LocalAppData, FOLDERID_Programs, IShellLinkW, KF_FLAG_DEFAULT, SHGetKnownFolderPath, ShellLink};
use windows::core::{GUID, Interface, PCWSTR};
use winloom_core::{log, win};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\winloom";

fn known(id: &GUID) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, Some(HANDLE::default())).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0.cast()));
        s.map(PathBuf::from)
    }
}

pub fn install_dir() -> PathBuf {
    known(&FOLDERID_LocalAppData).unwrap_or_default().join("Programs").join("winloom")
}

fn shortcut() -> PathBuf {
    known(&FOLDERID_Programs).unwrap_or_default().join("winloom.lnk")
}

fn exe() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}

/// Çalışan kopya kurulu olan mı (geliştirme derlemesi sisteme kendini yazmaz).
pub fn installed_copy() -> bool {
    let norm = |p: &Path| p.to_string_lossy().to_lowercase();
    exe().parent().is_some_and(|d| norm(d) == norm(&install_dir()))
}

/// Kurulu kopyanın her açılışında: kısayol ve uygulama kaydı yerinde mi.
pub fn register() {
    if !installed_copy() {
        return;
    }
    let exe = exe();
    let path = exe.to_string_lossy();
    let set = |name: &str, v: &str| {
        if let Err(e) = win::reg_set_string(HKEY_CURRENT_USER, UNINSTALL, name, v) {
            log!("uygulama kaydı ({name}): {e}");
        }
    };
    set("DisplayName", "winloom");
    set("DisplayVersion", env!("CARGO_PKG_VERSION"));
    set("Publisher", "matrixdurden");
    set("DisplayIcon", &path);
    set("InstallLocation", &install_dir().to_string_lossy());
    set("UninstallString", &format!("\"{path}\" --uninstall"));
    for name in ["NoModify", "NoRepair"] {
        let _ = win::reg_set_dword(HKEY_CURRENT_USER, UNINSTALL, name, 1);
    }
    if !shortcut().exists()
        && let Err(e) = write_shortcut(&exe)
    {
        log!("Başlat menüsü kısayolu: {}", e.message());
    }
}

fn write_shortcut(exe: &Path) -> windows::core::Result<()> {
    win::com();
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let target = win::wide(exe);
        link.SetPath(PCWSTR(target.as_ptr()))?;
        let to = win::wide(shortcut());
        link.cast::<IPersistFile>()?.Save(PCWSTR(to.as_ptr()), true)
    }
}

pub fn autostart(on: bool) -> Result<(), String> {
    if !installed_copy() {
        return Ok(());
    }
    if on {
        win::reg_set_string(HKEY_CURRENT_USER, RUN, "winloom", &format!("\"{}\" --hidden", exe().display()))
    } else {
        win::reg_delete_value(HKEY_CURRENT_USER, RUN, "winloom");
        Ok(())
    }
}

/// Kayıtları siler ve süreç kapandıktan sonra program ile veri klasörünü sildirir.
pub fn remove(data: &Path) {
    let _ = autostart(false);
    win::reg_delete_tree(HKEY_CURRENT_USER, UNINSTALL);
    let _ = std::fs::remove_file(shortcut());
    let mut dirs = vec![data.to_path_buf()];
    if installed_copy() {
        dirs.push(install_dir());
    }
    // WebView2'nin kendi klasörü (önbellek) de gider.
    dirs.extend(known(&FOLDERID_LocalAppData).map(|d| d.join("io.github.matrixdurden.winloom")));
    let list = dirs.iter().map(|d| format!("'{}'", d.display().to_string().replace('\'', "''"))).collect::<Vec<_>>().join(",");
    let script = format!(
        "Wait-Process -Id {} -ErrorAction SilentlyContinue; foreach ($d in {list}) {{ foreach ($i in 1..20) {{ if (-not (Test-Path -LiteralPath $d)) {{ break }}; Remove-Item -LiteralPath $d -Recurse -Force -ErrorAction SilentlyContinue; Start-Sleep -Milliseconds 300 }} }}",
        std::process::id()
    );
    if let Err(e) = win::command("powershell.exe").args(["-NoProfile", "-Command", &script]).current_dir(std::env::temp_dir()).spawn() {
        log!("kaldırma: {e}");
    }
}
