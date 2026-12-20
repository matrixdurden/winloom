//! Girdi göndermek ve kaydetmek.

use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use winloom_core::hotkey::Combo;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Button {
    #[default]
    Left,
    Right,
    Middle,
}

/// Kaydın bir adımı; `wait` bir önceki adımdan beri geçen milisaniye.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub wait: u32,
    #[serde(flatten)]
    pub what: What,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "lowercase")]
pub enum What {
    Key { vk: u16, down: bool },
    Click { button: Button, down: bool, x: i32, y: i32 },
    Wheel { by: i32 },
}

fn mouse(flags: MOUSE_EVENT_FLAGS, data: i32) -> INPUT {
    INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { mouseData: data as u32, dwFlags: flags, ..Default::default() } } }
}

/// Uygulamaların ayırt ettiği genişletilmiş tuşlar (oklar, Ins / Del, sağ Ctrl…).
fn extended(vk: u16) -> bool {
    matches!(vk, 0x21..=0x28 | 0x2c..=0x2e | 0x5b..=0x5d | 0x6f | 0x90 | 0xa3 | 0xa5)
}

fn key(vk: u16, down: bool) -> INPUT {
    let mut flags = if down { KEYBD_EVENT_FLAGS(0) } else { KEYEVENTF_KEYUP };
    if extended(vk) {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    let scan = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) } as u16;
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: scan, dwFlags: flags, ..Default::default() } } }
}

pub fn click(b: Button, down: bool) -> INPUT {
    let (d, u) = match b {
        Button::Left => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
        Button::Right => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
        Button::Middle => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP),
    };
    mouse(if down { d } else { u }, 0)
}

pub fn wheel(by: i32) -> INPUT {
    mouse(MOUSEEVENTF_WHEEL, by)
}

/// Birleşimin basılışı (önce değiştiriciler) ya da bırakılışı (ters sırayla).
pub fn combo(c: Combo, down: bool) -> Vec<INPUT> {
    let mods = [(c.ctrl, 0x11), (c.alt, 0x12), (c.shift, 0x10), (c.win, 0x5b)];
    let mut v: Vec<u16> = mods.iter().filter(|(on, _)| *on).map(|(_, vk)| *vk).collect();
    v.push(c.vk);
    if !down {
        v.reverse();
    }
    v.into_iter().map(|vk| key(vk, down)).collect()
}

pub fn send(batch: &[INPUT]) -> bool {
    unsafe { SendInput(batch, size_of::<INPUT>() as i32) as usize == batch.len() }
}

pub fn step(w: &What) -> bool {
    match w {
        What::Key { vk, down } => send(&[key(*vk, *down)]),
        What::Click { button, down, x, y } => {
            move_to(*x, *y);
            send(&[click(*button, *down)])
        }
        What::Wheel { by } => send(&[wheel(*by)]),
    }
}

/// Yarıda kesilen kaydın basılı bıraktıkları.
pub fn release(done: &[Step]) {
    let mut held: Vec<&What> = Vec::new();
    for s in done {
        match &s.what {
            What::Key { vk, down } => {
                held.retain(|h| !matches!(h, What::Key { vk: v, .. } if v == vk));
                if *down {
                    held.push(&s.what);
                }
            }
            What::Click { button, down, .. } => {
                held.retain(|h| !matches!(h, What::Click { button: b, .. } if b == button));
                if *down {
                    held.push(&s.what);
                }
            }
            What::Wheel { .. } => {}
        }
    }
    for h in held {
        match h {
            What::Key { vk, .. } => send(&[key(*vk, false)]),
            What::Click { button, .. } => send(&[click(*button, false)]),
            What::Wheel { .. } => true,
        };
    }
}

pub fn cursor() -> (i32, i32) {
    let mut p = POINT::default();
    let _ = unsafe { GetCursorPos(&mut p) };
    (p.x, p.y)
}

pub fn move_to(x: i32, y: i32) {
    let _ = unsafe { SetCursorPos(x, y) };
}

pub fn pressed(vk: u16) -> bool {
    unsafe { GetAsyncKeyState(vk as i32) as u16 & 0x8000 != 0 }
}

pub fn held(c: Combo) -> bool {
    pressed(c.vk) && (!c.ctrl || pressed(0x11)) && (!c.alt || pressed(0x12)) && (!c.shift || pressed(0x10)) && (!c.win || pressed(0x5b) || pressed(0x5c))
}

/// Öndeki pencerenin programı (`oyun.exe`).
pub fn front_app() -> String {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::*;
    let mut pid = 0;
    let mut buf = [0u16; 1024];
    let mut n = buf.len() as u32;
    unsafe {
        GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid));
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(h);
        if !ok {
            return String::new();
        }
    }
    let path = String::from_utf16_lossy(&buf[..n as usize]);
    path.rsplit('\\').next().unwrap_or_default().to_string()
}

// --- Kayıt ---

enum Raw {
    Key(u16, bool),
    Click(Button, bool, i32, i32),
    Wheel(i32),
}

struct Tap {
    tx: Sender<Raw>,
    /// Yer seçimi: tıklama uygulamaya gitmez.
    swallow: bool,
}

static TAP: Mutex<Option<Tap>> = Mutex::new(None);

unsafe extern "system" fn on_key(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code >= 0 {
        let k = unsafe { &*(l.0 as *const KBDLLHOOKSTRUCT) };
        if !k.flags.contains(LLKHF_INJECTED)
            && let Some(t) = TAP.lock().unwrap().as_ref()
        {
            let _ = t.tx.send(Raw::Key(k.vkCode as u16, matches!(w.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN)));
        }
    }
    unsafe { CallNextHookEx(None, code, w, l) }
}

unsafe extern "system" fn on_mouse(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code >= 0 {
        let m = unsafe { &*(l.0 as *const MSLLHOOKSTRUCT) };
        let (x, y) = (m.pt.x, m.pt.y);
        let raw = match w.0 as u32 {
            WM_LBUTTONDOWN => Some(Raw::Click(Button::Left, true, x, y)),
            WM_LBUTTONUP => Some(Raw::Click(Button::Left, false, x, y)),
            WM_RBUTTONDOWN => Some(Raw::Click(Button::Right, true, x, y)),
            WM_RBUTTONUP => Some(Raw::Click(Button::Right, false, x, y)),
            WM_MBUTTONDOWN => Some(Raw::Click(Button::Middle, true, x, y)),
            WM_MBUTTONUP => Some(Raw::Click(Button::Middle, false, x, y)),
            WM_MOUSEWHEEL => Some(Raw::Wheel((m.mouseData >> 16) as i16 as i32)),
            _ => None,
        };
        if let Some(raw) = raw
            && let Some(t) = TAP.lock().unwrap().as_ref()
        {
            let _ = t.tx.send(raw);
            if t.swallow {
                return LRESULT(1);
            }
        }
    }
    unsafe { CallNextHookEx(None, code, w, l) }
}

/// Klavye ve fareyi dinler; `each` `false` dönünce ya da süre dolunca bırakır.
fn listen(swallow: bool, limit: Duration, mut each: impl FnMut(Raw) -> bool) {
    let (tx, rx): (_, Receiver<Raw>) = channel();
    *TAP.lock().unwrap() = Some(Tap { tx, swallow });
    let (id_tx, id_rx) = channel();
    let hooks = std::thread::spawn(move || unsafe {
        let me = GetModuleHandleW(None).unwrap_or_default();
        let k = SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), Some(me.into()), 0);
        let m = SetWindowsHookExW(WH_MOUSE_LL, Some(on_mouse), Some(me.into()), 0);
        let mut msg = MSG::default();
        let _ = PeekMessageW(&mut msg, None, WM_USER, WM_USER, PM_NOREMOVE);
        let _ = id_tx.send(GetCurrentThreadId());
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {}
        for h in [k, m].into_iter().flatten() {
            let _ = UnhookWindowsHookEx(h);
        }
    });
    let thread = id_rx.recv().unwrap_or(0);
    let end = Instant::now() + limit;
    while let Some(left) = end.checked_duration_since(Instant::now()) {
        match rx.recv_timeout(left) {
            Ok(r) => {
                if !each(r) {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    *TAP.lock().unwrap() = None;
    let _ = unsafe { PostThreadMessageW(thread, WM_QUIT, WPARAM(0), LPARAM(0)) };
    let _ = hooks.join();
}

const ESC: u16 = 0x1b;

/// Esc'e kadar yapılanları kaydeder.
pub fn record() -> Vec<Step> {
    let mut out: Vec<Step> = Vec::new();
    let mut last = Instant::now();
    listen(false, Duration::from_secs(120), |r| {
        let what = match r {
            Raw::Key(ESC, _) => return false,
            Raw::Key(vk, down) => What::Key { vk, down },
            Raw::Click(button, down, x, y) => What::Click { button, down, x, y },
            Raw::Wheel(by) => What::Wheel { by },
        };
        // Basılı tutulan tuşun yinelemeleri kaydı şişirmesin.
        let repeat = matches!(&what, What::Key { vk, down: true } if out.iter().rev().find_map(|s| match &s.what { What::Key { vk: v, down } if v == vk => Some(*down), _ => None }) == Some(true));
        if !repeat {
            let wait = if out.is_empty() { 0 } else { last.elapsed().as_millis() as u32 };
            last = Instant::now();
            out.push(Step { wait, what });
        }
        out.len() < 2000
    });
    tidy(out)
}

/// Kaydı başlatan tıklamanın ya da tuşun yarım kalan bırakılışı baştan atılır.
fn tidy(mut steps: Vec<Step>) -> Vec<Step> {
    while matches!(steps.first().map(|s| &s.what), Some(What::Key { down: false, .. } | What::Click { down: false, .. })) {
        steps.remove(0);
    }
    if let Some(s) = steps.first_mut() {
        s.wait = 0;
    }
    steps
}

/// Bir sonraki tıklamanın yeri; tıklama hiçbir uygulamaya gitmez. Esc vazgeçirir.
pub fn pick() -> Option<(i32, i32)> {
    let mut at = None;
    listen(true, Duration::from_secs(30), |r| match r {
        Raw::Click(_, true, x, y) => {
            at = Some((x, y));
            true
        }
        // Bırakılışı da yutulsun: alttaki pencereye yarım tıklama gitmesin.
        Raw::Click(_, false, ..) => at.is_none(),
        Raw::Key(ESC, _) => false,
        _ => true,
    });
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kaydin_basi_temizlenir_ve_saklanir() {
        let s = |wait, what| Step { wait, what };
        let steps = tidy(vec![
            s(0, What::Click { button: Button::Left, down: false, x: 1, y: 1 }),
            s(500, What::Key { vk: 65, down: true }),
            s(40, What::Key { vk: 65, down: false }),
        ]);
        assert_eq!(steps.len(), 2);
        assert_eq!(steps[0].wait, 0);
        let json = serde_json::to_string(&steps).unwrap();
        assert_eq!(json, r#"[{"wait":0,"do":"key","vk":65,"down":true},{"wait":40,"do":"key","vk":65,"down":false}]"#);
        assert_eq!(serde_json::from_str::<Vec<Step>>(&json).unwrap(), steps);
    }

    #[test]
    fn birlesim_sirasi() {
        let c = Combo::parse("Ctrl+Shift+A").unwrap();
        let vk = |v: Vec<INPUT>| v.iter().map(|i| unsafe { i.Anonymous.ki.wVk.0 }).collect::<Vec<_>>();
        assert_eq!(vk(combo(c, true)), [0x11, 0x10, 0x41]);
        assert_eq!(vk(combo(c, false)), [0x41, 0x10, 0x11]);
    }
}
