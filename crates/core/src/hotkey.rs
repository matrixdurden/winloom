//! Genel kısayollar. Tek bir iş parçacığı hepsini Windows'a kaydeder; sahipler (modül kimlikleri)
//! kendi listelerini `set` ile verir, her verişte eskisi bırakılır.
//!
//! Birleşimler `Ctrl+Alt+O` gibi yazılır. Tuş adları arayüzdeki kayıt kutusuyla aynıdır (`ui/src/lib/keys.ts`).

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};

use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub type Callback = Arc<dyn Fn() + Send + Sync>;

const WAKE: u32 = WM_APP + 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Combo {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    pub vk: u16,
}

/// Adı olan tuşlar; harf, rakam ve F tuşları kuralla bulunur.
const NAMES: &[(&str, u16)] = &[
    ("Space", 0x20), ("Enter", 0x0d), ("Tab", 0x09), ("Esc", 0x1b), ("Backspace", 0x08), ("Insert", 0x2d), ("Delete", 0x2e),
    ("Home", 0x24), ("End", 0x23), ("PageUp", 0x21), ("PageDown", 0x22), ("Up", 0x26), ("Down", 0x28), ("Left", 0x25), ("Right", 0x27),
    ("PrintScreen", 0x2c), ("Pause", 0x13), ("CapsLock", 0x14), ("ScrollLock", 0x91), ("NumLock", 0x90),
    ("Num*", 0x6a), ("Num+", 0x6b), ("Num-", 0x6d), ("Num.", 0x6e), ("Num/", 0x6f),
    ("Ctrl", 0x11), ("Alt", 0x12), ("Shift", 0x10), ("LeftWin", 0x5b), ("RightWin", 0x5c), ("Menu", 0x5d),
    ("MouseLeft", 0x01), ("MouseRight", 0x02), ("MouseMiddle", 0x04), ("Mouse4", 0x05), ("Mouse5", 0x06),
    ("PlayPause", 0xb3), ("NextTrack", 0xb0), ("PrevTrack", 0xb1),
    ("Oem1", 0xba), ("OemPlus", 0xbb), ("OemComma", 0xbc), ("OemMinus", 0xbd), ("OemPeriod", 0xbe), ("Oem2", 0xbf), ("Oem3", 0xc0),
    ("Oem4", 0xdb), ("Oem5", 0xdc), ("Oem6", 0xdd), ("Oem7", 0xde), ("Oem102", 0xe2),
];

pub fn key(name: &str) -> Option<u16> {
    if let [c] = name.as_bytes()
        && c.is_ascii_alphanumeric()
    {
        return Some(c.to_ascii_uppercase() as u16);
    }
    if let Some(n) = name.strip_prefix('F').and_then(|n| n.parse::<u16>().ok()).filter(|n| (1..=24).contains(n)) {
        return Some(0x6f + n);
    }
    if let Some(n) = name.strip_prefix("Num").and_then(|n| n.parse::<u16>().ok()).filter(|n| *n < 10) {
        return Some(0x60 + n);
    }
    NAMES.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| *v)
}

impl Combo {
    pub fn parse(s: &str) -> Option<Combo> {
        let mut c = Combo { ctrl: false, alt: false, shift: false, win: false, vk: 0 };
        // `Num+` da `+` ile biter: son parça artı işaretinden sonrası değil, sondaki ad.
        let (mods, last) = match s.strip_suffix("Num+") {
            Some(rest) => (rest.trim_end_matches('+'), "Num+"),
            None => s.rsplit_once('+').unwrap_or(("", s)),
        };
        for m in mods.split('+').filter(|m| !m.is_empty()) {
            match m.trim() {
                "Ctrl" => c.ctrl = true,
                "Alt" => c.alt = true,
                "Shift" => c.shift = true,
                "Win" => c.win = true,
                _ => return None,
            }
        }
        c.vk = key(last.trim())?;
        Some(c)
    }

    fn modifiers(&self) -> HOT_KEY_MODIFIERS {
        let mut m = MOD_NOREPEAT;
        for (on, f) in [(self.ctrl, MOD_CONTROL), (self.alt, MOD_ALT), (self.shift, MOD_SHIFT), (self.win, MOD_WIN)] {
            if on {
                m |= f;
            }
        }
        m
    }
}

struct Change {
    owner: String,
    keys: Vec<(String, Callback)>,
    reply: Sender<Vec<Option<String>>>,
}

struct Worker {
    tx: Mutex<Sender<Change>>,
    thread: u32,
}

/// Sahibin kısayollarını değiştirir. Her biri için hata (yoksa `None`) döner; boş birleşim atlanır.
pub fn set(owner: &str, keys: Vec<(String, Callback)>) -> Vec<Option<String>> {
    static WORKER: OnceLock<Worker> = OnceLock::new();
    let w = WORKER.get_or_init(|| {
        let (tx, rx) = channel();
        let (id_tx, id_rx) = channel();
        std::thread::spawn(move || run(rx, id_tx));
        Worker { tx: Mutex::new(tx), thread: id_rx.recv().unwrap_or(0) }
    });
    let (reply, answer) = channel();
    let _ = w.tx.lock().unwrap().send(Change { owner: owner.into(), keys, reply });
    let _ = unsafe { PostThreadMessageW(w.thread, WAKE, WPARAM(0), LPARAM(0)) };
    answer.recv_timeout(std::time::Duration::from_secs(3)).unwrap_or_default()
}

pub fn clear(owner: &str) {
    set(owner, Vec::new());
}

fn run(rx: Receiver<Change>, id: Sender<u32>) {
    let mut held: HashMap<i32, (String, Callback)> = HashMap::new();
    let mut next = 1;
    unsafe {
        let mut msg = MSG::default();
        // Mesaj kuyruğu ilk bakışta oluşur; kimlik ondan sonra verilir.
        let _ = PeekMessageW(&mut msg, None, WM_USER, WM_USER, PM_NOREMOVE);
        let _ = id.send(GetCurrentThreadId());
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            match msg.message {
                WM_HOTKEY => {
                    if let Some((_, f)) = held.get(&(msg.wParam.0 as i32)) {
                        let f = f.clone();
                        // Geri çağırma beklerse öbür kısayollar takılmasın.
                        std::thread::spawn(move || f());
                    }
                }
                WAKE => {
                    while let Ok(c) = rx.try_recv() {
                        held.retain(|id, (owner, _)| {
                            let mine = *owner == c.owner;
                            if mine {
                                let _ = UnregisterHotKey(None, *id);
                            }
                            !mine
                        });
                        let mut errors = Vec::new();
                        for (text, f) in c.keys {
                            if text.is_empty() {
                                errors.push(None);
                                continue;
                            }
                            let Some(combo) = Combo::parse(&text) else {
                                errors.push(Some(crate::t!("not a valid shortcut", "geçerli bir kısayol değil").into()));
                                continue;
                            };
                            if RegisterHotKey(None, next, combo.modifiers(), combo.vk as u32).is_ok() {
                                held.insert(next, (c.owner.clone(), f));
                                next += 1;
                                errors.push(None);
                            } else {
                                errors.push(Some(crate::t!("another program uses this shortcut", "bu kısayolu başka bir program kullanıyor").into()));
                            }
                        }
                        let _ = c.reply.send(errors);
                    }
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn birlesim_okunur() {
        assert_eq!(Combo::parse("Ctrl+Alt+O"), Some(Combo { ctrl: true, alt: true, shift: false, win: false, vk: 0x4f }));
        assert_eq!(Combo::parse("F6").unwrap().vk, 0x75);
        assert_eq!(Combo::parse("Ctrl+Num+").unwrap(), Combo { ctrl: true, alt: false, shift: false, win: false, vk: 0x6b });
        assert_eq!(Combo::parse("Num3").unwrap().vk, 0x63);
        assert_eq!(Combo::parse("Ctrl+Yok"), None);
        assert_eq!(Combo::parse(""), None);
    }
}
