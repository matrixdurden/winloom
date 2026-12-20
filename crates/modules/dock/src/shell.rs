//! Dock'un iş parçacığı: görünmez bir pencere, Windows'un bildirimleri ona gelir. Boştayken hiçbir şey
//! çalışmaz; pencere listesi WinEvent kancaları ve kabuk kancasıyla değişince yenilenir.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicIsize, Ordering};

use windows::Win32::Foundation::*;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

use crate::status::{self, Status};
use crate::{Dock, taskbar, wins};
use winloom_core::log;

const CLASS: PCWSTR = w!("winloom-dock");

/// Pencere listesi değişti; art arda gelenler birleştirilir.
pub const REFRESH: u32 = WM_APP + 1;
/// Öndeki pencere yer değiştirdi: dock'un üstüne geldi mi.
const COVER: u32 = WM_APP + 2;
/// wParam: `status::NET`…
pub const STATUS: u32 = WM_APP + 3;
/// lParam: Box<String>, bildirimi gönderen uygulamanın kimliği.
pub const TOAST: u32 = WM_APP + 4;
/// wParam: Win+rakam, 0'dan.
pub const KEY: u32 = WM_APP + 5;
/// Ekranlar ya da ayarlar değişti: pencereler yeniden yerleşir.
pub const LAYOUT: u32 = WM_APP + 6;
/// Ayrılan yer (appbar) güncellenir.
pub const RESERVE: u32 = WM_APP + 7;
/// wParam: ses düzeyi adımı (yüzde, işaretli); 0 sessize alır.
pub const VOLUME: u32 = WM_APP + 8;
const STOP: u32 = WM_APP + 9;

const T_REFRESH: usize = 1;
/// Açılıştan ve Explorer yeniden başladıktan sonra görev çubuğunun gerçekten saklı kaldığına bakılır.
pub const T_TRAY: usize = 2;
/// Açılmayan uygulamanın zıplaması biter.
pub const T_LAUNCH: usize = 3;
const T_LAYOUT: usize = 4;

static HELPER: AtomicIsize = AtomicIsize::new(0);

thread_local! {
    static DOCK: RefCell<Option<Arc<Dock>>> = const { RefCell::new(None) };
    static STATE: RefCell<Option<Status>> = const { RefCell::new(None) };
    /// Listedeki pencereler: kanca hangi pencerenin bizi ilgilendirdiğini buradan bilir.
    static KNOWN: RefCell<HashSet<isize>> = RefCell::default();
    static COVER_POSTED: Cell<bool> = const { Cell::new(false) };
    /// Yer değişimi dinlenen süreç ve kancası.
    static MOVES: Cell<(u32, isize)> = const { Cell::new((0, 0)) };
    static MESSAGES: Cell<(u32, u32)> = const { Cell::new((0, 0)) };
}

pub fn post(msg: u32, wp: usize, lp: isize) -> bool {
    let h = HELPER.load(Ordering::Relaxed);
    h != 0 && unsafe { PostMessageW(Some(wins::h(h)), msg, WPARAM(wp), LPARAM(lp)) }.is_ok()
}

pub fn timer(id: usize, ms: u32) {
    let h = HELPER.load(Ordering::Relaxed);
    if h != 0 {
        unsafe { SetTimer(Some(wins::h(h)), id, ms, None) };
    }
}

pub fn set_known(list: impl Iterator<Item = isize>) {
    KNOWN.with_borrow_mut(|k| {
        k.clear();
        k.extend(list);
    });
}

fn known(hwnd: HWND) -> bool {
    KNOWN.with_borrow(|k| k.contains(&(hwnd.0 as isize)))
}

fn dock() -> Option<Arc<Dock>> {
    DOCK.with_borrow(|d| d.clone())
}

/// Daha açılışını bitirmemiş dock'u da bekler.
pub fn stop() {
    for _ in 0..40 {
        if post(STOP, 0, 0) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// `winloom dock pin <yol>` (sağ tık menüsünden): yolu çalışan dock'a verir.
pub fn send_pin(path: &str) {
    let text = winloom_core::win::wide(path);
    let data = COPYDATASTRUCT { dwData: 1, cbData: (text.len() * 2) as u32, lpData: text.as_ptr() as *mut _ };
    unsafe {
        if let Ok(h) = FindWindowW(CLASS, PCWSTR::null()) {
            SendMessageW(h, WM_COPYDATA, None, Some(LPARAM(&data as *const _ as isize)));
        }
    }
}

pub fn run(d: Arc<Dock>) {
    let hwnd = unsafe {
        // Çok iş parçacıklı daire: COM çağrısı beklerken mesaj işlenmez, kilit altındayken iç içe girilmez.
        winloom_core::win::com();
        let inst = GetModuleHandleW(None).unwrap_or_default();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: CLASS, ..Default::default() });
        MESSAGES.set((RegisterWindowMessageW(w!("SHELLHOOK")), RegisterWindowMessageW(w!("TaskbarCreated"))));
        CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, CLASS, w!("dock"), WS_POPUP, 0, 0, 0, 0, None, None, Some(inst.into()), None)
    };
    let hwnd = match hwnd {
        Ok(h) => h,
        Err(e) => return log!("dock: pencere kurulamadı: {e}"),
    };
    HELPER.store(hwnd.0 as isize, Ordering::Relaxed);
    DOCK.with_borrow_mut(|x| *x = Some(d.clone()));
    let status = Status::new(hwnd);
    d.live().status = status.view.clone();
    STATE.with_borrow_mut(|s| *s = Some(status));
    let hooks: Vec<HWINEVENTHOOK> = unsafe {
        let _ = RegisterShellHookWindow(hwnd);
        [
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZEEND),
            (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
            (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE),
            (EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_NAMECHANGE),
            (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
        ]
        .map(|(a, b)| SetWinEventHook(a, b, None, Some(on_event), 0, 0, WINEVENT_OUTOFCONTEXT))
        .into()
    };
    watch_moves(unsafe { GetForegroundWindow() });
    d.refresh();
    d.layout();

    let mut msg = MSG::default();
    while unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
        unsafe { DispatchMessageW(&msg) };
    }

    HELPER.store(0, Ordering::Relaxed);
    DOCK.with_borrow_mut(|x| *x = None);
    STATE.with_borrow_mut(|s| *s = None);
    d.release();
    unsafe {
        for h in hooks.into_iter().chain([HWINEVENTHOOK(MOVES.take().1 as *mut _)]) {
            let _ = UnhookWinEvent(h);
        }
        let _ = DeregisterShellHookWindow(hwnd);
        let _ = DestroyWindow(hwnd);
    }
}

/// Yer değişimi yalnızca öndeki pencerenin sürecinden dinlenir: bütün sistemden dinlenirse farenin her
/// kımıldaması buraya gelir.
fn watch_moves(front: HWND) {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(front, Some(&mut pid)) };
    let (old, hook) = MOVES.get();
    if pid == old || pid == 0 {
        return;
    }
    unsafe {
        let _ = UnhookWinEvent(HWINEVENTHOOK(hook as *mut _));
        let new = SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, None, Some(on_event), pid, 0, WINEVENT_OUTOFCONTEXT);
        MOVES.set((pid, new.0 as isize));
    }
}

unsafe extern "system" fn on_event(_: HWINEVENTHOOK, event: u32, hwnd: HWND, object: i32, child: i32, _: u32, _: u32) {
    if object != OBJID_WINDOW.0 || child != CHILDID_SELF as i32 || hwnd.is_invalid() {
        return;
    }
    let top = || unsafe { GetAncestor(hwnd, GA_PARENT) == GetDesktopWindow() };
    match event {
        EVENT_OBJECT_LOCATIONCHANGE => {
            if unsafe { GetForegroundWindow() } == hwnd && !COVER_POSTED.replace(true) {
                post(COVER, 0, 0);
            }
        }
        EVENT_SYSTEM_FOREGROUND => {
            watch_moves(hwnd);
            if let Some(d) = dock() {
                d.front_changed(hwnd);
            }
            post(REFRESH, 0, 0);
        }
        EVENT_SYSTEM_MINIMIZESTART | EVENT_SYSTEM_MINIMIZEEND | EVENT_SYSTEM_MOVESIZEEND => drop(post(REFRESH, 0, 0)),
        EVENT_OBJECT_SHOW if top() => {
            if taskbar::is_tray(hwnd) {
                taskbar::keep_hidden();
            } else if wins::listed(hwnd) {
                post(REFRESH, 0, 0);
            }
        }
        EVENT_OBJECT_UNCLOAKED if top() => drop(post(REFRESH, 0, 0)),
        EVENT_OBJECT_HIDE | EVENT_OBJECT_DESTROY | EVENT_OBJECT_CLOAKED if known(hwnd) => drop(post(REFRESH, 0, 0)),
        // Başlık sık değişir (terminal, müzik): yalnızca listeye yeni girecek pencere için yenilenir.
        EVENT_OBJECT_NAMECHANGE if !known(hwnd) && top() && wins::listed(hwnd) => drop(post(REFRESH, 0, 0)),
        _ => {}
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let pass = || unsafe { DefWindowProcW(hwnd, msg, wp, lp) };
    let Some(d) = dock() else { return pass() };
    match msg {
        REFRESH => timer(T_REFRESH, 30),
        COVER => {
            COVER_POSTED.set(false);
            d.update_cover();
        }
        LAYOUT => timer(T_LAYOUT, 60),
        RESERVE => d.reserve(),
        STATUS => with_status(&d, |s| s.read(wp.0)),
        VOLUME => with_status(&d, |s| s.change_volume(wp.0 as isize as i32)),
        WM_POWERBROADCAST => {
            with_status(&d, |s| s.read(status::POWER));
            return LRESULT(1);
        }
        TOAST => d.toast(&unsafe { Box::from_raw(lp.0 as *mut String) }),
        KEY => d.press_key(wp.0),
        STOP => unsafe { PostQuitMessage(0) },
        WM_TIMER => {
            let _ = unsafe { KillTimer(Some(hwnd), wp.0) };
            match wp.0 {
                T_TRAY => taskbar::keep_hidden(),
                T_LAYOUT => d.layout(),
                _ => d.refresh(),
            }
        }
        WM_COPYDATA => {
            let c = unsafe { &*(lp.0 as *const COPYDATASTRUCT) };
            let text = unsafe { std::slice::from_raw_parts(c.lpData as *const u16, c.cbData as usize / 2) };
            if let Err(e) = d.pin(&winloom_core::win::from_wide(text), None) {
                log!("dock: {e}");
            }
            return LRESULT(1);
        }
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE => drop(post(LAYOUT, 0, 0)),
        _ => {
            let (shellhook, created) = MESSAGES.get();
            if msg == created {
                // Explorer yeniden başladı: görev çubuğu geri geldi, ayrılan yer gitti.
                d.explorer_restarted();
                timer(T_TRAY, 1500);
            } else if msg == shellhook {
                shell_event(&d, wp.0 as u32, lp.0);
            } else {
                return pass();
            }
        }
    }
    LRESULT(0)
}

fn shell_event(d: &Dock, event: u32, target: isize) {
    const FLASH: u32 = HSHELL_REDRAW | HSHELL_HIGHBIT;
    const RUDE_ACTIVATED: u32 = HSHELL_WINDOWACTIVATED | HSHELL_HIGHBIT;
    match event {
        FLASH => d.attention(target),
        // Explorer kabukken yanıp sönme bize çoğu zaman "yeniden çizildi" olarak gelir. Başlık değişmediyse
        // dikkat isteği, değiştiyse sıradan güncellemedir.
        HSHELL_REDRAW => d.redrawn(target),
        HSHELL_WINDOWACTIVATED | RUDE_ACTIVATED | HSHELL_WINDOWCREATED | HSHELL_WINDOWDESTROYED => drop(post(REFRESH, 0, 0)),
        _ => {}
    }
}

fn with_status(d: &Dock, f: impl FnOnce(&mut Status)) {
    let view = STATE.with_borrow_mut(|s| {
        s.as_mut().map(|s| {
            f(s);
            s.view.clone()
        })
    });
    if let Some(v) = view {
        d.live().status = v;
        d.push();
    }
}
