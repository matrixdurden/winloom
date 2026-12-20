//! Uygulamaları açmak, öne getirmek, kapatmak.

use windows::Win32::Foundation::*;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

use crate::pins::shell_item;
use crate::wins;
use winloom_core::win::wide;

/// Kabuğun açtığı her şeyi açar: kısayol, exe, klasör, `shell:` adı.
pub fn open(target: &str) {
    let Some(item) = shell_item(target) else {
        winloom_core::log!("dock: açılamadı (bulunamadı): {target}");
        return;
    };
    unsafe {
        let Ok(pidl) = SHGetIDListFromObject(&item) else { return };
        let mut info = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_IDLIST | SEE_MASK_FLAG_NO_UI | SEE_MASK_ASYNCOK,
            lpIDList: pidl as *mut _,
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        if let Err(e) = ShellExecuteExW(&mut info) {
            winloom_core::log!("dock: açılamadı: {target}: {e}");
        }
        CoTaskMemFree(Some(pidl as *const _));
    }
}

/// Pencereyi öne getirir. Tıklama WebView2'nin sürecine gittiğinden Windows bu süreci "girdiyi alan" saymaz ve
/// öne getirmeye izin vermeyebilir; boş bir fare girdisi göndermek hakkı geri verir.
pub fn activate(hwnd: HWND) {
    unsafe {
        SendInput(&[INPUT { r#type: INPUT_MOUSE, ..Default::default() }], size_of::<INPUT>() as i32);
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindowAsync(hwnd, SW_RESTORE);
        }
        let _ = SetForegroundWindow(hwnd);
    }
}

pub fn minimize(hwnd: HWND) {
    unsafe {
        let _ = ShowWindowAsync(hwnd, SW_MINIMIZE);
    }
}

pub fn close(hwnd: HWND) {
    unsafe {
        let _ = PostMessageW(Some(hwnd), WM_SYSCOMMAND, WPARAM(SC_CLOSE as usize), LPARAM(0));
    }
}

/// Store uygulamasının exe'si mi (WindowsApps altında: klasörü korumalı, yönetici olarak
/// çalıştırılamaz).
pub fn is_packaged(exe: &str) -> bool {
    exe.to_lowercase().contains(r"\windowsapps\")
}

/// Kısayolu ya da exe'yi yönetici olarak çalıştırır (Windows izin ister).
pub fn run_as_admin(target: &str) {
    let t = wide(target);
    unsafe {
        let _ = ShellExecuteW(None, w!("runas"), PCWSTR(t.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
    }
}

/// Dosyayı klasöründe seçili gösterir.
pub fn show_in_folder(path: &str) {
    let args = wide(&format!("/select,\"{path}\""));
    unsafe {
        let _ = ShellExecuteW(None, w!("open"), w!("explorer.exe"), PCWSTR(args.as_ptr()), PCWSTR::null(), SW_SHOWNORMAL);
    }
}

/// Pencerelerin süreçlerini sonlandırır (yanıt vermeyen uygulama için). Kabuk (explorer.exe)
/// ve winloom'un kendisi atlanır.
pub fn force_quit(windows: &[isize]) {
    let me = std::process::id();
    let mut done = Vec::new();
    for h in windows.iter().map(|&w| wins::h(w)) {
        let mut pid = 0u32;
        unsafe {
            GetWindowThreadProcessId(h, Some(&mut pid));
        }
        if pid == 0 || pid == me || done.contains(&pid) {
            continue;
        }
        done.push(pid);
        if wins::win(h).is_some_and(|w| w.exe_name() == "explorer.exe") {
            continue;
        }
        unsafe {
            if let Ok(p) = OpenProcess(PROCESS_TERMINATE, false, pid) {
                if let Err(e) = TerminateProcess(p, 1) {
                    winloom_core::log!("dock: zorla kapatılamadı (pid {pid}): {e}");
                }
                let _ = CloseHandle(p);
            }
        }
    }
}

/// Tuş birleşimini basıp bırakır.
pub fn press(keys: &[VIRTUAL_KEY]) {
    let key = |vk: VIRTUAL_KEY, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() }, ..Default::default() } },
    };
    let mut v: Vec<INPUT> = keys.iter().map(|&k| key(k, false)).collect();
    v.extend(keys.iter().rev().map(|&k| key(k, true)));
    unsafe { SendInput(&v, size_of::<INPUT>() as i32) };
}
