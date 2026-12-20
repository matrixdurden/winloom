//! Windows'un görev çubuğunu gizler, bırakırken eski haline getirir.
//!
//! Çubuk iki adımda kaybolur: otomatik gizlemeye alınır (pencereler ekranın kenarına kadar uzansın) ve
//! penceresi saklanır (fare kenara değince çıkmasın). Otomatik gizleme kalıcı bir ayar olduğu için önceki
//! hali `taskbar.json`'a yazılır.
//!
//! winloom düzgün kapanmazsa (çökme, görev yöneticisi) çubuğu bekçi geri getirir: `winloom dock guard <pid>`,
//! winloom'un ölmesini bekleyen penceresiz ikinci süreç. Explorer'ın çocuğu olarak açılır, "işlem ağacını
//! sonlandır" onu da götürmesin; kendisi ölürse winloom yenisini açar. İkisi birden ölürse bir sonraki
//! açılışta ve kaldırırken dosyadan dönülür.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::SetWindowRgn;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::{ABM_GETSTATE, ABM_SETSTATE, ABS_AUTOHIDE, APPBARDATA, SHAppBarMessage};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, PWSTR, w};

use crate::{tray, wins};
use winloom_core::win::wide;
use winloom_core::{Store, log};

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    hidden: bool,
    /// Kullanıcının kendi "otomatik gizle" ayarı.
    autohide: bool,
}

/// Çubuk şu an bizim tarafımızdan saklı mı.
static HIDDEN: AtomicBool = AtomicBool::new(false);
/// Gizleme ve geri getirme birbirine karışmasın.
static LOCK: Mutex<()> = Mutex::new(());
/// Bekçinin süreç tutamacı; bekçiyi bekleyen iş parçacığı tektir.
static GUARD: AtomicIsize = AtomicIsize::new(0);
static GUARDING: AtomicBool = AtomicBool::new(false);

fn file(dir: &Path) -> PathBuf {
    dir.join("taskbar.json")
}

/// Ana ve ikincil ekranlardaki görev çubukları.
fn trays() -> Vec<HWND> {
    unsafe extern "system" fn each(hwnd: HWND, lp: LPARAM) -> windows::core::BOOL {
        if is_tray(hwnd) {
            unsafe { &mut *(lp.0 as *mut Vec<HWND>) }.push(hwnd);
        }
        true.into()
    }
    let mut v = Vec::new();
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut v as *mut _ as isize)) };
    v
}

pub fn is_tray(hwnd: HWND) -> bool {
    matches!(wins::class_name(hwnd).as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
}

fn appbar_data() -> APPBARDATA {
    let hwnd = unsafe { FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) }.unwrap_or_default();
    APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: hwnd, ..Default::default() }
}

fn autohide() -> bool {
    unsafe { SHAppBarMessage(ABM_GETSTATE, &mut appbar_data()) as u32 & ABS_AUTOHIDE != 0 }
}

fn set_autohide(on: bool) {
    let mut d = appbar_data();
    d.lParam = LPARAM(if on { ABS_AUTOHIDE as isize } else { 0 });
    unsafe { SHAppBarMessage(ABM_SETSTATE, &mut d) };
}

pub fn hidden() -> bool {
    HIDDEN.load(Ordering::Relaxed)
}

/// Görev çubuğunu saklar. Explorer yeniden başlayınca da çağrılır.
pub fn hide(dir: &Path) {
    let _one = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let store: Store<Saved> = Store::open(file(dir));
    // Önceki oturum geri alamadan bittiyse gerçek ayar dosyadakidir.
    if !store.with(|s| s.hidden) {
        store.set(Saved { hidden: true, autohide: autohide() });
    }
    HIDDEN.store(true, Ordering::Relaxed);
    if !GUARDING.swap(true, Ordering::Relaxed) {
        guard(file(dir));
    }
    if !autohide() {
        set_autohide(true);
    }
    for t in trays() {
        let _ = unsafe { ShowWindow(t, SW_HIDE) };
    }
}

/// Explorer çubuğu bazen kendisi yeniden gösterir (otomatik gizlemeye geçerken, ayar değişince).
pub fn keep_hidden() {
    if !hidden() || tray::is_open() {
        return;
    }
    for t in trays() {
        if unsafe { IsWindowVisible(t) }.as_bool() {
            let _ = unsafe { ShowWindow(t, SW_HIDE) };
        }
    }
}

/// Saklanmışsa her şeyi eski haline döndürür.
pub fn restore(dir: &Path) {
    let _one = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    HIDDEN.store(false, Ordering::Relaxed);
    put_back(&file(dir));
    let guard = GUARD.swap(0, Ordering::Relaxed);
    if guard != 0 {
        let _ = unsafe { TerminateProcess(HANDLE(guard as *mut _), 0) };
    }
}

fn put_back(file: &Path) {
    if !file.exists() {
        return;
    }
    let store: Store<Saved> = Store::open(file.into());
    let saved = store.get();
    if saved.hidden {
        set_autohide(saved.autohide);
        for t in trays() {
            unsafe {
                // Gizli simgeler açıkken kalmışsa çubuğun bölgesi boş kalmasın.
                SetWindowRgn(t, None, true);
                let _ = ShowWindow(t, SW_SHOWNA);
            }
        }
        store.set(Saved::default());
    }
}

/// Görünen görev çubuğunun bu ekranda kapladığı yer (otomatik gizlenen yer kaplamaz).
pub fn rect_on(monitor: RECT) -> Option<RECT> {
    if hidden() || autohide() {
        return None;
    }
    trays().into_iter().find_map(|t| {
        let mut r = RECT::default();
        unsafe { GetWindowRect(t, &mut r) }.ok()?;
        (r.left >= monitor.left && r.right <= monitor.right && r.top >= monitor.top && r.bottom <= monitor.bottom).then_some(r)
    })
}

// --- Bekçi ---

/// Bekçiyi açar ve o ölürse yenisini açar; çubuk geri gelince bırakır.
fn guard(file: PathBuf) {
    std::thread::spawn(move || {
        while hidden() {
            let Some(p) = spawn_guard(&file) else {
                log!("dock: bekçi açılamadı: {}", windows::core::Error::from_thread());
                break;
            };
            GUARD.store(p.0 as isize, Ordering::Relaxed);
            unsafe { WaitForSingleObject(p, INFINITE) };
            GUARD.store(0, Ordering::Relaxed);
            let _ = unsafe { CloseHandle(p) };
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        GUARDING.store(false, Ordering::Relaxed);
    });
}

fn spawn_guard(file: &Path) -> Option<HANDLE> {
    let exe = std::env::current_exe().ok()?;
    let mut line = wide(format!("\"{}\" dock guard {} \"{}\"", exe.display(), std::process::id(), file.display()));
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(GetShellWindow(), Some(&mut pid));
        let parent = [OpenProcess(PROCESS_CREATE_PROCESS, false, pid).ok()?];
        let mut size = 0;
        let _ = InitializeProcThreadAttributeList(None, 1, None, &mut size);
        let mut buf = vec![0u64; size / 8 + 1];
        let list = LPPROC_THREAD_ATTRIBUTE_LIST(buf.as_mut_ptr().cast());
        InitializeProcThreadAttributeList(Some(list), 1, None, &mut size).ok()?;
        UpdateProcThreadAttribute(list, 0, PROC_THREAD_ATTRIBUTE_PARENT_PROCESS as usize, Some(parent.as_ptr().cast()), size_of::<HANDLE>(), None, None).ok()?;
        let mut si = STARTUPINFOEXW::default();
        si.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        si.lpAttributeList = list;
        let mut pi = PROCESS_INFORMATION::default();
        let flags = EXTENDED_STARTUPINFO_PRESENT | CREATE_NO_WINDOW;
        let made = CreateProcessW(None, Some(PWSTR(line.as_mut_ptr())), None, None, false, flags, None, None, &si.StartupInfo, &mut pi);
        DeleteProcThreadAttributeList(list);
        let _ = CloseHandle(parent[0]);
        made.ok()?;
        let _ = CloseHandle(pi.hThread);
        Some(pi.hProcess)
    }
}

/// `winloom dock guard <pid> <dosya>`
pub fn run_guard(pid: u32, file: &Path) {
    unsafe {
        if let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            WaitForSingleObject(p, INFINITE);
            let _ = CloseHandle(p);
        }
    }
    put_back(file);
}
