//! Windows'un birden çok modülde gereken köşeleri: metin, COM, kayıt defteri, süreç başlatma.

use std::cell::Cell;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use windows::Win32::Foundation::{CloseHandle, HWND};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::StationsAndDesktops::{CloseDesktop, DESKTOP_CONTROL_FLAGS, DESKTOP_READOBJECTS, OpenInputDesktop};
use windows::Win32::System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject};
use windows::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNORMAL};
use windows::core::{PCWSTR, w};

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn wide(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    s.as_ref().encode_wide().chain([0]).collect()
}

/// Sıfırla biten geniş metin.
pub fn from_wide(s: &[u16]) -> String {
    String::from_utf16_lossy(&s[..s.iter().position(|c| *c == 0).unwrap_or(s.len())])
}

/// Bu iş parçacığında COM'u (çok iş parçacıklı daire) bir kez başlatır.
pub fn com() {
    thread_local!(static DONE: Cell<bool> = const { Cell::new(false) });
    DONE.with(|d| {
        if !d.replace(true) {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        }
    });
}

/// Penceresiz komut.
pub fn command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut c = Command::new(program);
    c.creation_flags(CREATE_NO_WINDOW).stdin(Stdio::null());
    c
}

/// Yönetici izniyle (Windows'un sorusuyla) çalıştırır ve bitmesini bekler; çıkış kodu döner.
pub fn run_elevated(program: &str, args: &str) -> Result<u32, String> {
    com();
    let (file, params) = (wide(program), wide(args));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    unsafe {
        ShellExecuteExW(&mut info).map_err(|e| {
            const CANCELLED: i32 = 0x8007_04C7_u32 as i32;
            if e.code().0 == CANCELLED { crate::t!("administrator permission was not given", "yönetici izni verilmedi").to_string() } else { e.message() }
        })?;
        if info.hProcess.is_invalid() {
            return Err(crate::t!("could not start", "başlatılamadı").into());
        }
        WaitForSingleObject(info.hProcess, INFINITE);
        let mut code = 0;
        let r = GetExitCodeProcess(info.hProcess, &mut code);
        let _ = CloseHandle(info.hProcess);
        r.map_err(|e| e.message())?;
        Ok(code)
    }
}

/// winloom'ın kendisini yönetici olarak `winloom <modül> <komut>` ile çalıştırır.
pub fn elevate_self(args: &str) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    match run_elevated(&exe.to_string_lossy(), args)? {
        0 => Ok(()),
        _ => Err(crate::t!("the step that needs administrator rights failed; see the log", "yönetici izni isteyen adım başarısız oldu; ayrıntı günlükte").into()),
    }
}

/// Dosya, klasör ya da adres açar.
pub fn open(target: &str) -> Result<(), String> {
    com();
    let t = wide(target);
    let r = unsafe { ShellExecuteW(Some(HWND::default()), w!("open"), PCWSTR(t.as_ptr()), None, None, SW_SHOWNORMAL) };
    if r.0 as usize > 32 { Ok(()) } else { Err(format!("{}: {target}", crate::t!("could not open", "açılamadı"))) }
}

/// Oturum kilitli mi (ya da yönetici izni soruluyor): o sırada giriş masaüstü başkasının.
pub fn locked() -> bool {
    unsafe {
        match OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS) {
            Ok(d) => {
                let _ = CloseDesktop(d);
                false
            }
            Err(_) => true,
        }
    }
}

fn env_dir(name: &str, fallback: &str) -> PathBuf {
    std::env::var_os(name).map_or_else(|| fallback.into(), PathBuf::from)
}

pub fn program_files() -> PathBuf {
    env_dir("ProgramFiles", r"C:\Program Files")
}

pub fn program_data() -> PathBuf {
    env_dir("ProgramData", r"C:\ProgramData")
}

/// Çalışan süreçler: (kimlik, exe adı).
pub fn processes() -> Vec<(u32, String)> {
    let mut out = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snap, &mut e).is_ok();
        while more {
            out.push((e.th32ProcessID, from_wide(&e.szExeFile)));
            more = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
    }
    out
}

// --- Kayıt defteri ---

pub fn reg_string(root: HKEY, path: &str, name: &str) -> Option<String> {
    let (p, n) = (wide(path), wide(name));
    let mut len = 0u32;
    unsafe {
        let (p, n) = (PCWSTR(p.as_ptr()), PCWSTR(n.as_ptr()));
        RegGetValueW(root, p, n, RRF_RT_REG_SZ, None, None, Some(&mut len)).ok().ok()?;
        let mut buf = vec![0u16; len as usize / 2 + 1];
        len = buf.len() as u32 * 2;
        RegGetValueW(root, p, n, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut len)).ok().ok()?;
        Some(from_wide(&buf))
    }
}

pub fn reg_dword(root: HKEY, path: &str, name: &str) -> Option<u32> {
    let (p, n) = (wide(path), wide(name));
    let (mut v, mut len) = (0u32, 4u32);
    unsafe { RegGetValueW(root, PCWSTR(p.as_ptr()), PCWSTR(n.as_ptr()), RRF_RT_REG_DWORD, None, Some((&raw mut v).cast()), Some(&mut len)) }.is_ok().then_some(v)
}

fn set(root: HKEY, path: &str, name: &str, kind: REG_VALUE_TYPE, bytes: &[u8]) -> Result<(), String> {
    let (p, n) = (wide(path), wide(name));
    unsafe { RegSetKeyValueW(root, PCWSTR(p.as_ptr()), PCWSTR(n.as_ptr()), kind.0, Some(bytes.as_ptr().cast()), bytes.len() as u32) }.ok().map_err(|e| e.message())
}

pub fn reg_set_string(root: HKEY, path: &str, name: &str, value: &str) -> Result<(), String> {
    let v = wide(value);
    set(root, path, name, REG_SZ, unsafe { std::slice::from_raw_parts(v.as_ptr().cast(), v.len() * 2) })
}

pub fn reg_set_dword(root: HKEY, path: &str, name: &str, value: u32) -> Result<(), String> {
    set(root, path, name, REG_DWORD, &value.to_le_bytes())
}

pub fn reg_delete_value(root: HKEY, path: &str, name: &str) {
    let (p, n) = (wide(path), wide(name));
    let _ = unsafe { RegDeleteKeyValueW(root, PCWSTR(p.as_ptr()), PCWSTR(n.as_ptr())) };
}

pub fn reg_delete_tree(root: HKEY, path: &str) {
    let p = wide(path);
    let _ = unsafe { RegDeleteTreeW(root, PCWSTR(p.as_ptr())) };
}
