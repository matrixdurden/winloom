//! Işığın görünüşü ve sahneler (adı olan görünüşler).

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::sync::Mutex;
use winloom_core::Text;

use crate::model::Cmd;

/// Dosyada ve sayfada `#rrggbb`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Rgb(pub [u8; 3]);

impl TryFrom<String> for Rgb {
    type Error = String;
    fn try_from(s: String) -> Result<Rgb, String> {
        let v = s.strip_prefix('#').filter(|h| h.len() == 6).and_then(|h| u32::from_str_radix(h, 16).ok()).ok_or_else(|| format!("renk: {s}"))?;
        Ok(Rgb([(v >> 16) as u8, (v >> 8) as u8, v as u8]))
    }
}

impl From<Rgb> for String {
    fn from(Rgb([r, g, b]): Rgb) -> String {
        format!("#{r:02x}{g:02x}{b:02x}")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub on: bool,
    pub color: Rgb,
    /// 0..1
    pub brightness: f32,
    /// 0: düz renk.
    pub effect: u16,
    pub speed: f32,
    pub reverse: bool,
}

impl Default for Look {
    fn default() -> Self {
        Look { on: true, color: Rgb([255; 3]), brightness: 1.0, effect: 0, speed: 0.5, reverse: false }
    }
}

impl Look {
    pub fn cmds(&self) -> Vec<Cmd> {
        if !self.on {
            return vec![Cmd::Power(false)];
        }
        let mut v = vec![Cmd::Power(true), Cmd::Brightness(self.brightness)];
        if self.effect == 0 {
            v.push(Cmd::Color(self.color.0));
        } else {
            v.extend([Cmd::Effect(self.effect), Cmd::Speed(self.speed), Cmd::Reverse(self.reverse)]);
        }
        v
    }

    /// `old`'dan buna geçmek için gerekenler.
    pub fn diff(&self, old: &Look) -> Vec<Cmd> {
        if !self.on || !old.on {
            return if self.on == old.on { Vec::new() } else { self.cmds() };
        }
        let mut v = Vec::new();
        if self.brightness != old.brightness {
            v.push(Cmd::Brightness(self.brightness));
        }
        if self.effect != old.effect || self.effect == 0 && self.color != old.color {
            v.push(if self.effect == 0 { Cmd::Color(self.color.0) } else { Cmd::Effect(self.effect) });
        }
        if self.effect != 0 {
            if self.speed != old.speed {
                v.push(Cmd::Speed(self.speed));
            }
            if self.reverse != old.reverse {
                v.push(Cmd::Reverse(self.reverse));
            }
        }
        v
    }
}

/// Kullanıcının sahnesi.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub id: String,
    pub name: String,
    pub look: Look,
}

const fn plain(color: [u8; 3], brightness: f32) -> Look {
    Look { on: true, color: Rgb(color), brightness, effect: 0, speed: 0.5, reverse: false }
}

const fn moving(effect: u16, speed: f32, brightness: f32, color: [u8; 3]) -> Look {
    Look { on: true, color: Rgb(color), brightness, effect, speed, reverse: false }
}

pub const READY: &[(&str, Text, Look)] = &[
    ("read", Text::new("Reading", "Okuma"), plain([0xff, 0xb0, 0x70], 0.9)),
    ("focus", Text::new("Focus", "Odak"), plain([0xe6, 0xf0, 0xff], 1.0)),
    ("film", Text::new("Film", "Film"), plain([0xff, 0x6a, 0x1a], 0.14)),
    ("dusk", Text::new("Sunset", "Gün batımı"), plain([0xff, 0x5a, 0x28], 0.55)),
    ("night", Text::new("Night light", "Gece lambası"), plain([0xff, 0x1e, 0x00], 0.05)),
    ("sea", Text::new("Sea", "Deniz"), moving(62, 0.2, 0.6, [0x10, 0x60, 0xff])),
    ("fire", Text::new("Fire", "Ateş"), moving(11, 0.55, 0.6, [0xff, 0x7a, 0x00])),
    ("calm", Text::new("Slow rainbow", "Ağır gökkuşağı"), moving(1, 0.12, 0.7, [0x8a, 0x2b, 0xff])),
    ("party", Text::new("Party", "Parti"), moving(2, 0.8, 1.0, [0xff, 0x1a, 0x8c])),
];

/// Eylem başlıkları `'static` ister; kullanıcının verdiği adlar (az ve ender değişir) bir kez saklanır.
pub fn keep(s: &str) -> &'static str {
    static NAMES: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
    let mut n = NAMES.lock().unwrap();
    if let Some(x) = n.get(s) {
        return x;
    }
    let x: &'static str = Box::leak(s.to_string().into_boxed_str());
    n.insert(x);
    x
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yalnizca_degisen_gider() {
        let a = Look::default();
        assert_eq!(a.diff(&a), []);
        assert_eq!(Look { brightness: 0.5, ..a }.diff(&a), [Cmd::Brightness(0.5)]);
        assert_eq!(Look { effect: 3, ..a }.diff(&a), [Cmd::Effect(3)]);
        assert_eq!(a.diff(&Look { effect: 3, ..a }), [Cmd::Color([255; 3])]);
        assert_eq!(Look { on: false, ..a }.diff(&a), [Cmd::Power(false)]);
        assert_eq!(a.diff(&Look { on: false, ..a }).len(), 3);
        let s = serde_json::to_string(&a).unwrap();
        assert!(s.contains("\"#ffffff\""));
        assert_eq!(serde_json::from_str::<Look>(&s).unwrap(), a);
    }
}
