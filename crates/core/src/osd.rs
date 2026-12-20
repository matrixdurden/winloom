//! Ekran bildirimi: kısayolla yapılan işin sonucunu (çıkış değişti, mikrofon kapandı) imlecin olduğu
//! ekranın altında bir saniyeliğine gösterir. Odak almaz, tıklamayı geçirir. Windows bildiriminden
//! farkı: ses çıkarmaz, bildirim merkezinde birikmez.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, OnceLock};

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

const BACK: u32 = 0x1c1a18;
const TEXT: u32 = 0xeceae6;
const SHOWN_MS: u32 = 1400;
const WAKE: u32 = WM_APP + 1;

#[derive(Clone)]
struct Card {
    icon: char,
    color: u32,
    text: String,
}

static NOW: Mutex<Card> = Mutex::new(Card { icon: ' ', color: 0, text: String::new() });

/// `icon`: Segoe MDL2 karakteri; `color`: ikonun rengi, 0xRRGGBB.
pub fn show(icon: char, color: u32, text: &str) {
    static WORKER: OnceLock<(Mutex<Sender<Card>>, u32)> = OnceLock::new();
    let (tx, thread) = WORKER.get_or_init(|| {
        let (tx, rx) = channel();
        let (id_tx, id_rx) = channel();
        std::thread::spawn(move || run(rx, id_tx));
        (Mutex::new(tx), id_rx.recv().unwrap_or(0))
    });
    let _ = tx.lock().unwrap().send(Card { icon, color, text: text.into() });
    let _ = unsafe { PostThreadMessageW(*thread, WAKE, WPARAM(0), LPARAM(0)) };
}

fn run(rx: Receiver<Card>, id: Sender<u32>) {
    unsafe {
        let mut msg = MSG::default();
        // Mesaj kuyruğu ilk bakışta oluşur; kimlik ondan sonra verilir.
        let _ = PeekMessageW(&mut msg, None, WM_USER, WM_USER, PM_NOREMOVE);
        let hwnd = window();
        let _ = id.send(GetCurrentThreadId());
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if msg.message == WAKE && msg.hwnd.is_invalid() {
                if let (Some(card), Some(hwnd)) = (rx.try_iter().last(), hwnd) {
                    place(hwnd, card);
                }
            } else {
                DispatchMessageW(&msg);
            }
        }
    }
}

fn window() -> Option<HWND> {
    unsafe {
        let inst = GetModuleHandleW(None).ok()?;
        let class = w!("winloom-osd");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: class, ..Default::default() });
        let style = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT;
        let hwnd = CreateWindowExW(style, class, None, WS_POPUP, 0, 0, 0, 0, None, None, Some(inst.into()), None).ok()?;
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 244, LWA_ALPHA);
        Some(hwnd)
    }
}

fn px(v: i32) -> i32 {
    v * unsafe { GetDpiForSystem() } as i32 / 96
}

/// COLORREF: 0x00BBGGRR.
fn colorref(c: u32) -> COLORREF {
    COLORREF(((c & 0xff) << 16) | (c & 0xff00) | (c >> 16))
}

fn font(face: PCWSTR, size: i32, weight: i32) -> HFONT {
    unsafe { CreateFontW(-px(size), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, face) }
}

fn text_font() -> HFONT {
    font(w!("Segoe UI Semibold"), 15, 600)
}

const PAD: i32 = 18;
const HEIGHT: i32 = 48;
/// Yazının başladığı yer: kenar, ikon ve ikisinin arası.
const TEXT_X: i32 = PAD + 18 + 12;

fn place(hwnd: HWND, card: Card) {
    unsafe {
        let mut size = SIZE::default();
        let dc = GetDC(None);
        let f = text_font();
        let old = SelectObject(dc, f.into());
        let _ = GetTextExtentPoint32W(dc, &card.text.encode_utf16().collect::<Vec<_>>(), &mut size);
        SelectObject(dc, old);
        ReleaseDC(None, dc);
        let _ = DeleteObject(f.into());
        *NOW.lock().unwrap() = card;

        let (w, h) = ((px(TEXT_X + PAD) + size.cx).min(px(560)), px(HEIGHT));
        let mut at = POINT::default();
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetCursorPos(&mut at);
        let _ = GetMonitorInfoW(MonitorFromPoint(at, MONITOR_DEFAULTTOPRIMARY), &mut mi);
        SetWindowRgn(hwnd, Some(CreateRoundRectRgn(0, 0, w + 1, h + 1, h / 2, h / 2)), false);
        let (x, y) = ((mi.rcWork.left + mi.rcWork.right - w) / 2, mi.rcWork.bottom - 2 * h);
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        let _ = InvalidateRect(Some(hwnd), None, false);
        SetTimer(Some(hwnd), 1, SHOWN_MS, None);
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_PAINT => paint(hwnd),
            WM_TIMER => {
                let _ = KillTimer(Some(hwnd), 1);
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
            WM_ERASEBKGND => return LRESULT(1),
            _ => return DefWindowProcW(hwnd, msg, wp, lp),
        }
        LRESULT(0)
    }
}

unsafe fn paint(hwnd: HWND) {
    unsafe {
        let card = NOW.lock().unwrap().clone();
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(hwnd, &mut ps);
        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut rc);
        let back = CreateSolidBrush(colorref(BACK));
        FillRect(dc, &rc, back);
        let _ = DeleteObject(back.into());
        SetBkMode(dc, TRANSPARENT);
        let draw = |f: HFONT, s: &str, left: i32, color: u32| {
            let old = SelectObject(dc, f.into());
            SetTextColor(dc, colorref(color));
            let mut r = RECT { left, top: 0, right: rc.right - px(PAD) / 2, bottom: rc.bottom };
            DrawTextW(dc, &mut s.encode_utf16().collect::<Vec<_>>(), &mut r, DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS);
            SelectObject(dc, old);
            let _ = DeleteObject(f.into());
        };
        draw(font(w!("Segoe MDL2 Assets"), 18, 400), &card.icon.to_string(), px(PAD), card.color);
        draw(text_font(), &card.text, px(TEXT_X), TEXT);
        let _ = EndPaint(hwnd, &ps);
    }
}
