//! Perde: donmuş ekranı gösteren düz Windows penceresi ve üstündeki seçim sayfası.
//!
//! İkisi de modül açıkken hep hazır durur, yalnızca DWM'de örtülüdür (`DWMWA_CLOAK`): örtülü pencere çizilmeye
//! devam eder ama görünmez. Açmak bir pencere yaratmayı ya da sayfanın uyanmasını beklemez, örtüyü kaldırır.

use std::sync::{Arc, Mutex, mpsc};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAK, DWMWA_TRANSITIONS_FORCEDISABLED, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, PAINTSTRUCT, UpdateWindow};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, w};

use crate::grab::{Frame, Scene};

type Shared = Mutex<Option<Arc<Frame>>>;

pub struct Veil {
    hwnd: isize,
    frame: Arc<Shared>,
}

fn win(h: isize) -> HWND {
    HWND(h as *mut _)
}

/// Pencereyi görünmeden "açık" yapar ya da örtüyü kaldırır.
pub fn cloak(h: isize, on: bool) {
    let on = BOOL(on as i32);
    let _ = unsafe { DwmSetWindowAttribute(win(h), DWMWA_CLOAK, (&raw const on).cast(), 4) };
}

/// Örtülü olarak açar: sayfa çizmeyi sürdürür. Görev çubuğunda ve Alt+Tab'da hiç görünmez.
pub fn ready(h: isize) {
    let off = BOOL(1);
    cloak(h, true);
    unsafe {
        let _ = DwmSetWindowAttribute(win(h), DWMWA_TRANSITIONS_FORCEDISABLED, (&raw const off).cast(), 4);
        let ex = GetWindowLongPtrW(win(h), GWL_EXSTYLE) as u32;
        SetWindowLongPtrW(win(h), GWL_EXSTYLE, ((ex & !WS_EX_APPWINDOW.0) | WS_EX_TOOLWINDOW.0) as isize);
        let _ = ShowWindow(win(h), SW_SHOWNOACTIVATE);
    }
}

/// Öne getirir: Esc ve kısayollar seçime gitsin. Windows bunu yalnızca son girdiyi alan sürece bırakır;
/// tepsiden ya da paletten başlatılınca o biz olmayız, bu yüzden hiçbir karşılığı olmayan bir tuş gönderilir.
pub fn focus(h: isize) {
    unsafe {
        let _ = SetForegroundWindow(win(h));
        if GetForegroundWindow() != win(h) {
            let up = KEYBDINPUT { wVk: VIRTUAL_KEY(0xE8), dwFlags: KEYEVENTF_KEYUP, ..Default::default() };
            SendInput(&[INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: up } }], size_of::<INPUT>() as i32);
            let _ = SetForegroundWindow(win(h));
        }
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut ps);
                let shared = GetWindowLongPtrW(h, GWLP_USERDATA) as *const Shared;
                if let Some(f) = shared.as_ref().and_then(|s| s.lock().unwrap().clone()) {
                    f.paint(dc);
                }
                let _ = EndPaint(h, &ps);
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_CLOSE => {
                let _ = DestroyWindow(h);
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(h, m, wp, lp),
        }
    }
}

impl Veil {
    pub fn new() -> Result<Veil, String> {
        let frame: Arc<Shared> = Arc::default();
        let (tx, rx) = mpsc::channel();
        let shared = frame.clone();
        std::thread::spawn(move || unsafe {
            let class = w!("winloom-perde");
            let module = GetModuleHandleW(None).unwrap_or_default();
            let c = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: module.into(), lpszClassName: class, hCursor: LoadCursorW(None, IDC_CROSS).unwrap_or_default(), ..Default::default() };
            RegisterClassW(&c);
            let made = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class, w!("winloom"), WS_POPUP, 0, 0, 1, 1, None, None, Some(module.into()), None);
            if let Ok(h) = made {
                SetWindowLongPtrW(h, GWLP_USERDATA, Arc::as_ptr(&shared) as isize);
                ready(h.0 as isize);
            }
            let ok = made.is_ok();
            let _ = tx.send(made.map(|h| h.0 as isize).map_err(|e| e.message()));
            let mut m = MSG::default();
            while ok && GetMessageW(&mut m, None, 0, 0).as_bool() {
                DispatchMessageW(&m);
            }
            drop(shared);
        });
        let hwnd = rx.recv().map_err(|e| e.to_string())??;
        Ok(Veil { hwnd, frame })
    }

    /// Kareyi önce örtünün altında çizer, sonra gösterir: eski kare parlamaz.
    pub fn show(&self, s: &Scene, f: Arc<Frame>) {
        *self.frame.lock().unwrap() = Some(f);
        unsafe {
            let _ = SetWindowPos(win(self.hwnd), Some(HWND_TOPMOST), s.origin.0, s.origin.1, s.size.0, s.size.1, SWP_NOACTIVATE);
            let _ = InvalidateRect(Some(win(self.hwnd)), None, false);
            let _ = UpdateWindow(win(self.hwnd));
        }
        cloak(self.hwnd, false);
    }

    pub fn hide(&self) {
        cloak(self.hwnd, true);
        *self.frame.lock().unwrap() = None;
    }
}

impl Drop for Veil {
    fn drop(&mut self) {
        let _ = unsafe { PostMessageW(Some(win(self.hwnd)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
}
