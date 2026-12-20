//! İki dil: İngilizce ve Türkçe. Rust tarafındaki metinler `t!("English", "Türkçe")` ile yazılır.

use std::collections::BTreeSet;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

static TURKISH: AtomicBool = AtomicBool::new(false);

/// Arayüze iki diliyle giden metin.
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Text {
    pub en: &'static str,
    pub tr: &'static str,
}

impl Text {
    pub const fn new(en: &'static str, tr: &'static str) -> Text {
        Text { en, tr }
    }

    /// Kullanıcının verdiği adı taşıyan metin (düzen, ses). Aynı yazı bellekte bir kez tutulur.
    pub fn named(en: String, tr: String) -> Text {
        static KEPT: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
        let keep = |s: String| {
            let mut kept = KEPT.lock().unwrap();
            kept.get(s.as_str()).copied().unwrap_or_else(|| {
                let s: &'static str = s.leak();
                kept.insert(s);
                s
            })
        };
        Text { en: keep(en), tr: keep(tr) }
    }

    pub fn get(&self) -> &'static str {
        if turkish() { self.tr } else { self.en }
    }
}

pub fn turkish() -> bool {
    TURKISH.load(Ordering::Relaxed)
}

pub fn set_turkish(on: bool) {
    TURKISH.store(on, Ordering::Relaxed);
}

/// Windows'un görüntü dili Türkçe mi.
pub fn system_turkish() -> bool {
    const LANG_TURKISH: u16 = 0x1f;
    unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() & 0x3ff == LANG_TURKISH }
}

#[macro_export]
macro_rules! t {
    ($en:expr, $tr:expr) => {
        if $crate::lang::turkish() { $tr } else { $en }
    };
}
