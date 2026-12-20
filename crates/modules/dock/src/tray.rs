//! Windows'un kendi gizli simgeler penceresi (tepsi taşması), dock'un yanında açılır.
//!
//! Pencere görev çubuğundaki "Gizli simgeleri göster" düğmesine bağlıdır; çubuk saklıyken
//! doğrudan açılamaz ve çubuk saklanınca kapanır. Bu yüzden açarken görev çubuğunun pencere
//! bölgesi boşaltılır (Explorer onu gösterse de ekranda hiçbir şey görünmez, tıklanamaz),
//! Win+B ile odak düğmeye alınır, Enter'la açılır ve pencere dock'un üstüne taşınır. Kapanınca
//! (başka yere ya da yeniden dock'taki düğmeye tıklayınca) çubuk saklanır ve bölgesi geri verilir.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{CreateRectRgn, SetWindowRgn};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_B, VK_ESCAPE, VK_LWIN, VK_RETURN};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

use crate::{Edge, act};

/// Açılıyor ya da açık: görev çubuğu bu sürede saklanmaz.
static OPEN: AtomicBool = AtomicBool::new(false);
/// Son kapanış (ms, süreç başından): dock'a tıklamak pencereyi kapatır, aynı tıklama
/// yeniden açmasın.
static CLOSED_AT: AtomicU64 = AtomicU64::new(0);

fn now_ms() -> u64 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
}

pub fn is_open() -> bool {
    OPEN.load(Ordering::Relaxed)
}

/// Gizli simgeler penceresi: Windows 11'in XAML penceresi ya da Windows 10'un klasik penceresi.
fn overflow() -> Option<HWND> {
    let class = if crate::windows11() { w!("TopLevelWindowForOverflowXamlIsland") } else { w!("NotifyIconOverflowWindow") };
    unsafe { FindWindowW(class, PCWSTR::null()).ok() }
}

/// Windows 10: görev çubuğunun bildirim alanındaki "Gizli simgeleri göster" düğmesine basar
/// (klavyeyle odaklamak gizli görev çubuğunu öne çıkarırdı).
fn win10_chevron(tray: HWND) -> bool {
    unsafe {
        let Ok(notify) = FindWindowExW(Some(tray), None, w!("TrayNotifyWnd"), PCWSTR::null()) else { return false };
        let Ok(button) = FindWindowExW(Some(notify), None, w!("Button"), PCWSTR::null()) else { return false };
        if !IsWindowVisible(button).as_bool() {
            return false;
        }
        let _ = PostMessageW(Some(button), BM_CLICK, WPARAM(0), LPARAM(0));
        true
    }
}

fn visible(h: HWND) -> bool {
    unsafe { IsWindowVisible(h).as_bool() }
}

/// Odaktaki öğe "Gizli simgeleri göster" düğmesi mi.
fn chevron_focused(uia: &IUIAutomation) -> bool {
    unsafe { uia.GetFocusedElement().and_then(|e| e.CurrentAutomationId()).is_ok_and(|id| id == "SystemTrayIcon") }
}

fn wait(ms: u64, mut done: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < end {
        if done() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    done()
}

/// Açılan pencereyi bekler; Explorer onu ilk seferinde yeni kurar, uzun sürebilir.
fn opened() -> Option<HWND> {
    let find = || overflow().filter(|&h| visible(h));
    wait(2500, || find().is_some());
    find()
}

/// Taşma penceresini açar ya da açıksa kapatır; `at` dock'taki düğmenin yanı (fiziksel piksel).
pub fn toggle(edge: Edge, at: (i32, i32)) {
    if OPEN.load(Ordering::Relaxed) {
        // Dock odak almadığından ona tıklamak pencereyi kapatmaz; pencere öndeyken Esc
        // kapatır. Bekleyen iş parçacığı gerisini toparlar.
        if let Some(h) = overflow().filter(|&h| visible(h)) {
            unsafe {
                if GetForegroundWindow() != h {
                    let _ = SetForegroundWindow(h);
                }
            }
            act::press(&[VK_ESCAPE]);
        }
        return;
    }
    // Başka yere tıklanıp az önce kapandıysa aynı tıklama yeniden açmasın.
    let closed = CLOSED_AT.load(Ordering::Relaxed);
    if (closed != 0 && now_ms().saturating_sub(closed) < 250) || OPEN.swap(true, Ordering::Relaxed) {
        return;
    }
    std::thread::spawn(move || {
        winloom_core::win::com();
        let before = unsafe { GetForegroundWindow() };
        let Ok(tray) = (unsafe { FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) }) else {
            OPEN.store(false, Ordering::Relaxed);
            return;
        };
        unsafe {
            SetWindowRgn(tray, Some(CreateRectRgn(0, 0, 0, 0)), false);
        }
        let ovf = if !crate::windows11() {
            // Bölgesi boş: gösterilse de görünmez, ama düğmesi çalışır.
            unsafe {
                let _ = ShowWindow(tray, SW_SHOWNA);
            }
            if win10_chevron(tray) {
                opened()
            } else {
                winloom_core::log!("dock: gizli simgeler düğmesi bulunamadı");
                None
            }
        } else if let Some(u) = unsafe { CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }.ok()
            && {
                act::press(&[VK_LWIN, VK_B]);
                // Gizli simge yoksa düğme de yoktur; Enter o zaman başka bir simgeye basardı.
                wait(800, || chevron_focused(&u))
            }
        {
            act::press(&[VK_RETURN]);
            opened()
        } else {
            winloom_core::log!("dock: gizli simgeler düğmesi bulunamadı");
            act::press(&[VK_ESCAPE]);
            None
        };
        if let Some(h) = ovf {
            // Pencere içerik değişince boyunu ve yerini kendisi yeniler: kapanana dek yerinde tutulur.
            // Explorer ipuçlarını pencerenin kendi koyduğu yere göre çizer; onlar da aynı kadar kaydırılır.
            let mut delta = (0, 0);
            let mut moved: Vec<(HWND, RECT)> = Vec::new();
            while visible(h) {
                let mut r = RECT::default();
                unsafe {
                    let _ = GetWindowRect(h, &mut r);
                }
                let (nx, ny) = edge.beside(at, (r.right - r.left, r.bottom - r.top));
                if (r.left - nx).abs() > 1 || (r.top - ny).abs() > 1 {
                    delta = (nx - r.left, ny - r.top);
                    unsafe {
                        let _ = SetWindowPos(h, None, nx, ny, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                    }
                }
                if delta != (0, 0) {
                    follow_popups(h, delta, &mut moved);
                }
                std::thread::sleep(Duration::from_millis(15));
            }
            // Explorer ipuçlarını (gizli çubuktaki düğmeninki de) pencere kapanınca saklamıyor: ekranda kalmasınlar.
            for w in popups(h) {
                let _ = unsafe { ShowWindow(w, SW_HIDE) };
            }
            // Odak gizli görev çubuğunda kalmasın.
            if unsafe { GetForegroundWindow() } == tray || unsafe { GetForegroundWindow() } == h {
                act::activate(before);
            }
            CLOSED_AT.store(now_ms(), Ordering::Relaxed);
        }
        unsafe {
            let _ = ShowWindow(tray, if crate::taskbar::hidden() { SW_HIDE } else { SW_SHOWNA });
            SetWindowRgn(tray, None, true);
        }
        OPEN.store(false, Ordering::Relaxed);
    });
}

/// Explorer'ın görünen ipucu pencereleri.
fn popups(ovf: HWND) -> Vec<HWND> {
    struct Ctx {
        pid: u32,
        ovf: HWND,
        found: Vec<HWND>,
    }
    unsafe extern "system" fn each(hwnd: HWND, lp: LPARAM) -> windows::core::BOOL {
        let c = unsafe { &mut *(lp.0 as *mut Ctx) };
        let mut pid = 0;
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
        }
        if pid == c.pid && hwnd != c.ovf && visible(hwnd) {
            let owned = unsafe { GetWindow(hwnd, GW_OWNER) }.is_ok_and(|o| o == c.ovf);
            if owned || matches!(crate::wins::class_name(hwnd).as_str(), "Xaml_WindowedPopupClass" | "tooltips_class32") {
                c.found.push(hwnd);
            }
        }
        true.into()
    }
    let mut c = Ctx { pid: 0, ovf, found: Vec::new() };
    unsafe {
        GetWindowThreadProcessId(ovf, Some(&mut c.pid));
        let _ = EnumWindows(Some(each), LPARAM(&mut c as *mut _ as isize));
    }
    c.found
}

/// Pencere taşındıysa ipuçlarını da taşır. Windows sürümüne göre Explorer ipucunu ya taşınan pencerenin yanına
/// ya da pencerenin eski yerine koyar; yalnızca uzakta kalanlar (`moved`'da zaten taşınmış olmayanlar) kaydırılır.
fn follow_popups(ovf: HWND, delta: (i32, i32), moved: &mut Vec<(HWND, RECT)>) {
    let found = popups(ovf);
    let mut o = RECT::default();
    unsafe {
        let _ = GetWindowRect(ovf, &mut o);
    }
    moved.retain(|(w, _)| found.contains(w));
    for w in found {
        let mut r = RECT::default();
        unsafe {
            let _ = GetWindowRect(w, &mut r);
        }
        let near = r.right > o.left - 120 && r.left < o.right + 120 && r.bottom > o.top - 120 && r.top < o.bottom + 120;
        if near || moved.iter().any(|(m, mr)| *m == w && *mr == r) {
            continue;
        }
        let nr = RECT { left: r.left + delta.0, top: r.top + delta.1, right: r.right + delta.0, bottom: r.bottom + delta.1 };
        unsafe {
            let _ = SetWindowPos(w, None, nr.left, nr.top, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
        moved.retain(|(m, _)| *m != w);
        moved.push((w, nr));
    }
}
