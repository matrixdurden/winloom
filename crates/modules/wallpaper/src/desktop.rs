//! Pencerenin masaüstü simgelerinin arkasına yerleşmesi ve masaüstünün o anki hâli.
//!
//! Progman'a belgelenmemiş 0x052C iletisi gidince Explorer, simge katmanının (SHELLDLL_DefView) arkasında
//! boş bir `WorkerW` oluşturur. İki düzen var:
//! - Eski (Windows 11 23H2 ve öncesi): DefView üst düzey bir WorkerW'ye taşınır, hemen arkasında ikinci
//!   bir üst düzey WorkerW oluşur; onun çocuğu oluruz.
//! - Yükseltilmiş (24H2+): Progman `WS_EX_NOREDIRECTIONBITMAP` ile yaratılır, DefView onun katmanlı bir
//!   çocuğudur, duvar kâğıdını DefView'ın altındaki `WorkerW` çocuğu çizer. Katmanlı (alfa 255) çocuk
//!   olarak Progman'a, DefView'ın altına ve WorkerW'nin üstüne gireriz.
//!
//! Windows'un duvar kâğıdı ayarına dokunulmaz: pencere kapanınca (süreç çökse de) altındaki görünür.

use std::time::{Duration, Instant};

use serde::Serialize;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Threading::AttachThreadInput;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, PCWSTR, w};
use winloom_core::{t, win};

/// Oturum açılışında Explorer masaüstünü bizden sonra kurabilir.
const SETUP_WAIT: Duration = Duration::from_secs(30);
const KEEP: SET_WINDOW_POS_FLAGS = SET_WINDOW_POS_FLAGS(SWP_NOMOVE.0 | SWP_NOSIZE.0 | SWP_NOACTIVATE.0);

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Screen {
    /// Yeniden başlatınca da aynı kalan kimlik.
    pub id: String,
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    pub primary: bool,
}

pub fn screens() -> Vec<Screen> {
    unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> BOOL {
        unsafe {
            let mut mi = MONITORINFOEXW::default();
            mi.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
            if GetMonitorInfoW(m, &mut mi.monitorInfo).as_bool() {
                let mut d = DISPLAY_DEVICEW { cb: size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
                const INTERFACE_NAME: u32 = 1;
                let found = EnumDisplayDevicesW(PCWSTR(mi.szDevice.as_ptr()), 0, &mut d, INTERFACE_NAME).as_bool();
                let r = mi.monitorInfo.rcMonitor;
                (*(out.0 as *mut Vec<Screen>)).push(Screen {
                    id: win::from_wide(if found { &d.DeviceID } else { &mi.szDevice }),
                    x: r.left,
                    y: r.top,
                    w: (r.right - r.left) as u32,
                    h: (r.bottom - r.top) as u32,
                    primary: mi.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
                });
            }
        }
        BOOL(1)
    }
    let mut v: Vec<Screen> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&raw mut v as isize));
    }
    v.sort_by_key(|s| (!s.primary, s.x, s.y));
    v
}

fn find(parent: Option<HWND>, after: Option<HWND>, class: PCWSTR) -> Option<HWND> {
    unsafe { FindWindowExW(parent, after, class, PCWSTR::null()).ok() }
}

fn progman() -> Option<HWND> {
    find(None, None, w!("Progman"))
}

pub fn class(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    let n = unsafe { GetClassNameW(hwnd, &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..n])
}

fn style(hwnd: HWND, which: WINDOW_LONG_PTR_INDEX) -> u32 {
    unsafe { GetWindowLongPtrW(hwnd, which) as u32 }
}

fn raised() -> bool {
    progman().is_some_and(|p| style(p, GWL_EXSTYLE) & WS_EX_NOREDIRECTIONBITMAP.0 != 0)
}

fn wait<T>(probe: impl Fn() -> Option<T>) -> Option<T> {
    let start = Instant::now();
    loop {
        let v = probe();
        if v.is_some() || start.elapsed() > SETUP_WAIT {
            return v;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// Eski düzen: simgeleri taşıyan üst düzey pencerenin hemen arkasındaki WorkerW.
fn legacy_host() -> Option<HWND> {
    unsafe extern "system" fn each(top: HWND, out: LPARAM) -> BOOL {
        if find(Some(top), None, w!("SHELLDLL_DefView")).is_some()
            && let Some(worker) = find(None, Some(top), w!("WorkerW"))
        {
            unsafe { *(out.0 as *mut Option<HWND>) = Some(worker) };
            return BOOL(0);
        }
        BOOL(1)
    }
    let mut host = None;
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&raw mut host as isize));
    }
    host
}

/// Gizli pencereyi simgelerin arkasına yerleştirir; `show` gösterir.
pub fn attach(hwnd: isize, s: &Screen) -> Result<(), String> {
    let hwnd = HWND(hwnd as _);
    let lost = || t!("the desktop was not found; is Explorer running?", "masaüstü bulunamadı; Explorer çalışıyor mu?").to_string();
    let progman = wait(progman).ok_or_else(lost)?;
    if raised() {
        wait(|| find(Some(progman), None, w!("SHELLDLL_DefView")));
    }
    unsafe {
        for (wp, lp) in [(0xD, 1), (0, 0)] {
            SendMessageTimeoutW(progman, 0x052C, WPARAM(wp), LPARAM(lp), SMTO_NORMAL, 1000, None);
        }
        let parent = legacy_host().unwrap_or(progman);
        let st = WS_CHILD | WS_CLIPSIBLINGS | WS_CLIPCHILDREN | WS_DISABLED;
        SetWindowLongPtrW(hwnd, GWL_STYLE, st.0 as isize);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, (WS_EX_LAYERED | WS_EX_NOACTIVATE).0 as isize);
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
        SetParent(hwnd, Some(parent)).map_err(|e| e.message())?;
        // Üst pencerenin girdi kuyruğuna bağlanmayalım: bizim takılmamız masaüstünü takmasın.
        let (ours, theirs) = (GetWindowThreadProcessId(hwnd, None), GetWindowThreadProcessId(parent, None));
        let _ = AttachThreadInput(ours, theirs, false);
    }
    place(hwnd.0 as isize, s);
    restack(hwnd.0 as isize);
    Ok(())
}

/// Pencereyi ekranının üstüne oturtur (koordinatlar üst pencereye göre).
pub fn place(hwnd: isize, s: &Screen) {
    let hwnd = HWND(hwnd as _);
    unsafe {
        let mut p = POINT { x: s.x, y: s.y };
        if let Ok(parent) = GetParent(hwnd) {
            let _ = ScreenToClient(parent, &mut p);
        }
        let _ = SetWindowPos(hwnd, None, p.x, p.y, s.w as i32, s.h as i32, SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
    }
}

pub fn show(hwnd: isize) {
    unsafe {
        let _ = ShowWindow(HWND(hwnd as _), SW_SHOWNA);
    }
}

/// Explorer yeniden başlayınca pencere de gider.
pub fn alive(hwnd: isize) -> bool {
    unsafe { IsWindow(Some(HWND(hwnd as _))).as_bool() }
}

pub fn fits(hwnd: isize, s: &Screen) -> bool {
    let mut r = RECT::default();
    unsafe {
        let _ = GetWindowRect(HWND(hwnd as _), &mut r);
    }
    (r.left, r.top, r.right - r.left, r.bottom - r.top) == (s.x, s.y, s.w as i32, s.h as i32)
}

/// Simge katmanının altında ve Explorer'ın WorkerW'sinin üstünde mi. Explorer duvar kâğıdını yeniden
/// uygulayınca (tema, Spotlight) WorkerW'yi yeniden yaratır ve yenisi üstümüze gelir.
pub fn in_place(hwnd: isize) -> bool {
    let hwnd = HWND(hwnd as _);
    let Some(p) = progman().filter(|p| unsafe { GetParent(hwnd) }.ok() == Some(*p)) else { return true };
    let mut next = find(Some(p), None, w!("SHELLDLL_DefView"));
    while let Some(x) = next.and_then(|x| unsafe { GetWindow(x, GW_HWNDNEXT) }.ok()) {
        if x == hwnd {
            return true;
        }
        if class(x) == "WorkerW" {
            return false;
        }
        next = Some(x);
    }
    false
}

pub fn restack(hwnd: isize) {
    let hwnd = HWND(hwnd as _);
    unsafe {
        let Some(p) = progman().filter(|p| GetParent(hwnd).ok() == Some(*p)) else { return };
        if let Some(icons) = find(Some(p), None, w!("SHELLDLL_DefView")) {
            let _ = SetWindowPos(hwnd, Some(icons), 0, 0, 0, 0, KEEP);
        }
        if let Some(worker) = find(Some(p), None, w!("WorkerW")) {
            let _ = SetWindowPos(worker, Some(HWND_BOTTOM), 0, 0, 0, 0, KEEP);
        }
    }
}

/// Eski düzende WorkerW pencere gidince son kareyi tutabilir: kullanıcının kendi duvar kâğıdı aynen yeniden
/// uygulanır. Yükseltilmiş masaüstünde gerekmez (zaten alttadır) ve WorkerW'yi yok edip yeniden yaratır.
pub fn restore() {
    if raised() {
        return;
    }
    let mut buf = [0u16; 1024];
    unsafe {
        if SystemParametersInfoW(SPI_GETDESKWALLPAPER, buf.len() as u32, Some(buf.as_mut_ptr().cast()), Default::default()).is_ok() {
            let _ = SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, Some(buf.as_mut_ptr().cast()), Default::default());
        }
    }
}

pub fn battery() -> bool {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s).is_ok() && s.ACLineStatus == 0 }
}

/// Tam ekran ya da büyütülmüş bir pencere bu ekranı kaplıyor mu.
pub fn covered(s: &Screen) -> bool {
    struct Look<'a> {
        screen: &'a Screen,
        front: HWND,
        yes: bool,
    }
    unsafe extern "system" fn each(hwnd: HWND, out: LPARAM) -> BOOL {
        let l = unsafe { &mut *(out.0 as *mut Look) };
        l.yes = unsafe { covers(hwnd, l.screen, hwnd == l.front) };
        BOOL(!l.yes as i32)
    }
    let mut l = Look { screen: s, front: unsafe { GetForegroundWindow() }, yes: false };
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&raw mut l as isize));
    }
    l.yes
}

unsafe fn covers(hwnd: HWND, s: &Screen, front: bool) -> bool {
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return false;
        }
        let ex = style(hwnd, GWL_EXSTYLE);
        // Üstte duran saydam katmanlar (oyun içi gösterge, ekran alıntısı) masaüstünü örtmez.
        if ex & WS_EX_TRANSPARENT.0 != 0 || ex & (WS_EX_LAYERED | WS_EX_NOREDIRECTIONBITMAP).0 != 0 && !front && !IsZoomed(hwnd).as_bool() {
            return false;
        }
        let mut r = RECT::default();
        if GetWindowRect(hwnd, &mut r).is_err() {
            return false;
        }
        let (right, bottom) = (s.x + s.w as i32, s.y + s.h as i32);
        let full = r.left <= s.x && r.top <= s.y && r.right >= right && r.bottom >= bottom;
        // Büyütülmüş pencerenin dışında yalnızca görev çubuğu kalır.
        let zoomed = || IsZoomed(hwnd).as_bool() && { let c = ((r.left + r.right) / 2, (r.top + r.bottom) / 2); c.0 >= s.x && c.0 < right && c.1 >= s.y && c.1 < bottom };
        if !full && !zoomed() {
            return false;
        }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, (&raw mut cloaked).cast(), 4);
        cloaked == 0 && !matches!(class(hwnd).as_str(), "Progman" | "WorkerW")
    }
}

fn held(key: i32) -> bool {
    unsafe { GetAsyncKeyState(key) < 0 }
}

/// İmleç masaüstünün üstündeyse yeri (ekran koordinatında) ve sol düğmenin basılı olup olmadığı.
pub fn cursor() -> Option<(i32, i32, bool)> {
    unsafe {
        let mut p = POINT::default();
        GetCursorPos(&mut p).ok()?;
        let top = GetAncestor(WindowFromPoint(p), GA_ROOT);
        matches!(class(top).as_str(), "Progman" | "WorkerW").then(|| {
            // Düğmeleri değiştirilmiş farede "sol", sağdakidir.
            let left = if GetSystemMetrics(SM_SWAPBUTTON) != 0 { VK_RBUTTON } else { VK_LBUTTON };
            (p.x, p.y, held(left.0 as i32))
        })
    }
}

/// Klavye okuyan shader için basılı tuşlar. Yalnızca masaüstü öndeyken: başka pencereye yazılan görülmez.
pub fn keys() -> Vec<i32> {
    let front = class(unsafe { GetForegroundWindow() });
    if !matches!(front.as_str(), "Progman" | "WorkerW") {
        return Vec::new();
    }
    // Sol/sağ ayrımı olan kopyalar (160–165) sayfadaki kodlarda yok.
    (8..160).chain(166..255).filter(|k| held(*k)).collect()
}
