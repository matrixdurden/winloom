//! Çalma düzeneği: ortak bellek, çalar, kulaklık ve bas-konuş tuşu bir arada.

use std::sync::atomic::{AtomicU16, Ordering::Relaxed};
use std::sync::{Arc, OnceLock};

use windows::Win32::UI::Input::KeyboardAndMouse::*;

use crate::bus::{self, Bus};
use crate::install;
use crate::monitor::Monitor;
use crate::player::Player;
use crate::sounds::{Config, gain};
use winloom_core::{hotkey, log};

pub struct Engine {
    pub bus: &'static Bus,
    /// `bus` efektle ortak mı (yoksa süreç içi).
    pub shared: bool,
    pub player: Player,
    monitor: Monitor,
}

/// Süreç içi bellek: efekt kurulu değilken sesler yalnızca kulaklığa gider, sistemde iz kalmaz.
pub fn private_bus() -> &'static Bus {
    unsafe { &*(std::alloc::alloc_zeroed(std::alloc::Layout::new::<Bus>()) as *const Bus) }
}

fn open_bus() -> (&'static Bus, bool) {
    static PRIVATE: OnceLock<&'static Bus> = OnceLock::new();
    if install::present() {
        match bus::create() {
            Ok(b) => return (b, true),
            Err(e) => log!("ses paneli: ortak bellek açılamadı, yalnızca kulaklık çalışacak: {}", e.message()),
        }
    }
    (PRIVATE.get_or_init(private_bus), false)
}

impl Engine {
    pub fn start(c: &Config, changed: impl Fn(Option<String>) + Send + 'static) -> Engine {
        let (bus, shared) = open_bus();
        bus.reset(gain(c.mic));
        let monitor = Monitor::start(bus);
        let e = Engine { bus, shared, player: Player::start(bus, changed, monitor.waker()), monitor };
        e.set(c);
        e
    }

    pub fn set(&self, c: &Config) {
        self.bus.set_gain(gain(c.mic));
        self.monitor.set(if c.hear { gain(c.ear) } else { 0.0 }, &c.device);
    }
}

/// Bas-konuş: ses çalarken oyunun konuşma tuşu basılı tutulur, yoksa ses mikrofona ulaşsa da gitmez.
#[derive(Clone, Default)]
pub struct Talk(Arc<AtomicU16>);

impl Talk {
    /// Boş ad bırakır.
    pub fn hold(&self, key: &str) {
        let vk = hotkey::key(key).unwrap_or(0);
        let was = self.0.swap(vk, Relaxed);
        if was != vk {
            [(was, true), (vk, false)].into_iter().filter(|k| k.0 != 0).for_each(|(vk, up)| press(vk, up));
        }
    }
}

fn press(vk: u16, up: bool) {
    // Oyunlar sanal koda değil tarama koduna bakar: ikisi de verilir.
    let scan = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) } as u16;
    let flags = if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) };
    let ki = KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: 0 };
    unsafe { SendInput(&[INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } }], size_of::<INPUT>() as i32) };
}
