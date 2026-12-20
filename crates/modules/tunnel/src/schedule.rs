//! Zamanlayıcının kararı: şu anda hangi mod olmalı ve neden. Saf hesap; Windows'a dokunmaz.
//!
//! Öncelik yukarıdan aşağı: açık uygulama → özel tarih → bağlı ağ → saat kuralı → günün modu.
//! Hiçbiri yoksa o anki moda dokunulmaz. Aynı türden birden çok kural tutarsa listede üstte olan
//! geçerlidir.
//! Elle seçilen modun süresi (`Hold`) bunların hepsinden önce gelir, ona `lib.rs` bakar.

use serde::{Deserialize, Serialize};
use winloom_core::time;

pub const DAY: u32 = 24 * 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Off,
    Dpi,
    /// Kendi sunucun üzerinden.
    Vpn,
}

/// Saat kuralı: seçili günlerde `start`–`end` arası (gece yarısından dakika). `end <= start`
/// ise aralık ertesi güne sarkar; ikisi eşitse bütün gün.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    pub id: u32,
    #[serde(default)]
    pub name: String,
    #[serde(default = "yes")]
    pub on: bool,
    /// Pazartesiden pazara.
    pub days: [bool; 7],
    pub start: u32,
    pub end: u32,
    pub mode: Mode,
}

/// Belirli tarihlerde (uçlar dahil) haftalık düzenin yerine geçer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Exception {
    pub id: u32,
    #[serde(default)]
    pub name: String,
    #[serde(default = "yes")]
    pub on: bool,
    /// `YYYY-AA-GG`.
    pub from: String,
    pub to: String,
    pub mode: Mode,
}

/// Bir ağa bağlıyken ya da bir uygulama açıkken geçerli kural.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Match {
    pub id: u32,
    /// Ağın adı ya da uygulamanın exe adı.
    pub target: String,
    #[serde(default = "yes")]
    pub on: bool,
    pub mode: Mode,
}

fn yes() -> bool {
    true
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Schedule {
    pub on: bool,
    /// Günün modu, pazartesiden pazara; `None`: o gün moda dokunma.
    pub days: [Option<Mode>; 7],
    pub rules: Vec<Rule>,
    pub exceptions: Vec<Exception>,
    pub networks: Vec<Match>,
    pub apps: Vec<Match>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Why {
    App,
    Exception,
    Network,
    Rule,
    Day,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Decision {
    pub mode: Mode,
    pub why: Why,
    /// Kararı veren kuralın adı (uygulama, ağ, tarih ya da kural).
    pub name: String,
    pub id: u32,
}

/// An: 1970'ten beri gün ve gece yarısından beri dakika.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct At {
    pub day: i64,
    pub minute: u32,
}

impl At {
    pub fn now() -> At {
        let n = time::Local::now();
        At { day: n.days(), minute: n.minute_of_day() }
    }

    pub fn plus(self, minutes: u32) -> At {
        let m = self.minute + minutes;
        At { day: self.day + (m / DAY) as i64, minute: m % DAY }
    }

    pub fn minutes_until(self, other: At) -> i64 {
        (other.day - self.day) * DAY as i64 + other.minute as i64 - self.minute as i64
    }
}

impl Rule {
    pub fn covers(&self, at: At) -> bool {
        if !self.on {
            return false;
        }
        let today = self.days[time::weekday(at.day) as usize];
        let yesterday = self.days[time::weekday(at.day - 1) as usize];
        if self.start == self.end {
            // Bütün gün: başlangıç 00.00 değilse ertesi gün aynı saate kadar.
            return today && at.minute >= self.start || yesterday && at.minute < self.end;
        }
        if self.start < self.end {
            today && (self.start..self.end).contains(&at.minute)
        } else {
            today && at.minute >= self.start || yesterday && at.minute < self.end
        }
    }
}

impl Exception {
    fn covers(&self, day: i64) -> bool {
        let (Some(a), Some(b)) = (time::parse_date(&self.from), time::parse_date(&self.to)) else { return false };
        self.on && (a.min(b)..=a.max(b)).contains(&day)
    }
}

impl Schedule {
    /// Yalnızca takvime bakan karar: günün modu, saat kuralları ve özel tarihler.
    pub fn planned(&self, at: At) -> Option<Decision> {
        if let Some(e) = self.exceptions.iter().find(|e| e.covers(at.day)) {
            return Some(Decision { mode: e.mode, why: Why::Exception, name: e.name.clone(), id: e.id });
        }
        self.weekly(at)
    }

    fn weekly(&self, at: At) -> Option<Decision> {
        match self.rules.iter().find(|r| r.covers(at)) {
            Some(r) => Some(Decision { mode: r.mode, why: Why::Rule, name: r.name.clone(), id: r.id }),
            None => self.days[time::weekday(at.day) as usize].map(|mode| Decision { mode, why: Why::Day, name: String::new(), id: 0 }),
        }
    }

    /// Her şeye bakan karar.
    pub fn decide(&self, at: At, networks: &[String], apps: &[String]) -> Option<Decision> {
        if !self.on {
            return None;
        }
        let hit = |list: &[Match], now: &[String], why: Why| {
            list.iter()
                .find(|m| m.on && now.iter().any(|n| same(n, &m.target)))
                .map(|m| Decision { mode: m.mode, why, name: m.target.clone(), id: m.id })
        };
        if let Some(d) = hit(&self.apps, apps, Why::App) {
            return Some(d);
        }
        if let Some(d) = self.planned(at).filter(|d| d.why == Why::Exception) {
            return Some(d);
        }
        hit(&self.networks, networks, Why::Network).or_else(|| self.weekly(at))
    }

    /// Planın değişebileceği dakikalar (gün içinde), sıralı.
    fn edges(&self) -> Vec<u32> {
        let mut e: Vec<u32> = self.rules.iter().filter(|r| r.on).flat_map(|r| [r.start % DAY, r.end % DAY]).chain([0]).collect();
        e.sort_unstable();
        e.dedup();
        e
    }

    /// `day`in plana göre dilimleri: (başlangıç, bitiş, karar); yan yana aynı kararlar birleşir.
    pub fn slices(&self, day: i64) -> Vec<(u32, u32, Option<Decision>)> {
        let edges = self.edges();
        let mut out: Vec<(u32, u32, Option<Decision>)> = Vec::new();
        for (i, start) in edges.iter().enumerate() {
            let end = edges.get(i + 1).copied().unwrap_or(DAY);
            let d = self.planned(At { day, minute: *start });
            match out.last_mut() {
                Some(last) if last.2 == d => last.1 = end,
                _ => out.push((*start, end, d)),
            }
        }
        out
    }

    /// Planın modu ilk kez ne zaman değişecek (en çok iki hafta ileriye bakar).
    pub fn next_change(&self, now: At) -> Option<(At, Option<Decision>)> {
        if !self.on {
            return None;
        }
        let mode = |d: &Option<Decision>| d.as_ref().map(|d| d.mode);
        let current = mode(&self.planned(now));
        (now.day..now.day + 15)
            .flat_map(|day| self.slices(day).into_iter().map(move |(s, _, d)| (At { day, minute: s }, d)))
            .find(|(at, d)| *at > now && mode(d) != current)
    }
}

/// Uygulama ve ağ adları: büyük küçük harf ve sondaki `.exe` fark etmez.
fn same(a: &str, b: &str) -> bool {
    let norm = |s: &str| {
        let s = s.trim().to_lowercase();
        s.strip_suffix(".exe").map(str::to_string).unwrap_or(s)
    };
    !b.trim().is_empty() && norm(a) == norm(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(date: &str, h: u32, m: u32) -> At {
        At { day: time::parse_date(date).unwrap(), minute: h * 60 + m }
    }

    fn rule(id: u32, days: &[usize], start: u32, end: u32, mode: Mode) -> Rule {
        let mut d = [false; 7];
        days.iter().for_each(|i| d[*i] = true);
        Rule { id, name: format!("k{id}"), on: true, days: d, start: start * 60, end: end * 60, mode }
    }

    /// Hafta içi 09–17 VPN, cuma 22 – cumartesi 02 DPI, gerisi kapalı.
    fn sample() -> Schedule {
        Schedule {
            on: true,
            rules: vec![rule(1, &[0, 1, 2, 3, 4], 9, 17, Mode::Vpn), rule(2, &[4], 22, 2, Mode::Dpi)],
            days: [Some(Mode::Off); 7],
            ..Default::default()
        }
    }

    fn mode(s: &Schedule, a: At) -> Option<Mode> {
        s.decide(a, &[], &[]).map(|d| d.mode)
    }

    #[test]
    fn gun_ve_saat() {
        let s = sample();
        // 2026-12-21 pazartesi
        assert_eq!(mode(&s, at("2026-12-21", 8, 59)), Some(Mode::Off));
        assert_eq!(mode(&s, at("2026-12-21", 9, 0)), Some(Mode::Vpn));
        assert_eq!(mode(&s, at("2026-12-21", 17, 0)), Some(Mode::Off));
        assert_eq!(mode(&s, at("2026-12-26", 12, 0)), Some(Mode::Off)); // cumartesi
    }

    #[test]
    fn gece_yarisini_asan_kural() {
        let s = sample();
        assert_eq!(mode(&s, at("2026-12-25", 23, 0)), Some(Mode::Dpi)); // cuma gecesi
        assert_eq!(mode(&s, at("2026-12-26", 1, 59)), Some(Mode::Dpi)); // cumartesiye sarkar
        assert_eq!(mode(&s, at("2026-12-26", 2, 0)), Some(Mode::Off));
        assert_eq!(mode(&s, at("2026-12-25", 1, 0)), Some(Mode::Off)); // perşembe gecesi değil
    }

    #[test]
    fn butun_gun() {
        let s = Schedule { on: true, rules: vec![rule(1, &[5, 6], 0, 0, Mode::Dpi)], ..Default::default() };
        assert_eq!(mode(&s, at("2026-12-26", 0, 0)), Some(Mode::Dpi));
        assert_eq!(mode(&s, at("2026-12-27", 23, 59)), Some(Mode::Dpi));
        assert_eq!(mode(&s, at("2026-12-28", 0, 0)), None); // kural da günün modu da yok: dokunma
    }

    #[test]
    fn gunun_modu() {
        // Hafta içi VPN, cumartesi DPI, pazar dokunma; salı 12–13 kapalı.
        let mut s = Schedule { on: true, rules: vec![rule(1, &[1], 12, 13, Mode::Off)], ..Default::default() };
        s.days = [Some(Mode::Vpn), Some(Mode::Vpn), Some(Mode::Vpn), Some(Mode::Vpn), Some(Mode::Vpn), Some(Mode::Dpi), None];
        assert_eq!(mode(&s, at("2026-12-21", 0, 0)), Some(Mode::Vpn));
        assert_eq!(mode(&s, at("2026-12-22", 12, 30)), Some(Mode::Off));
        assert_eq!(mode(&s, at("2026-12-22", 13, 0)), Some(Mode::Vpn));
        assert_eq!(mode(&s, at("2026-12-26", 23, 59)), Some(Mode::Dpi));
        assert_eq!(mode(&s, at("2026-12-27", 10, 0)), None);
        assert_eq!(s.decide(at("2026-12-26", 1, 0), &[], &[]).unwrap().why, Why::Day);
    }

    #[test]
    fn ustteki_kural_gecerli() {
        let mut s = sample();
        s.rules.insert(0, rule(3, &[0], 12, 13, Mode::Dpi));
        assert_eq!(mode(&s, at("2026-12-21", 12, 30)), Some(Mode::Dpi));
        s.rules[0].on = false;
        assert_eq!(mode(&s, at("2026-12-21", 12, 30)), Some(Mode::Vpn));
    }

    #[test]
    fn oncelik_sirasi() {
        let mut s = sample();
        s.networks.push(Match { id: 5, target: "Okul".into(), on: true, mode: Mode::Dpi });
        s.apps.push(Match { id: 6, target: "valorant".into(), on: true, mode: Mode::Off });
        let a = at("2026-12-21", 10, 0);
        let (okul, oyun) = (["okul".to_string()], ["VALORANT.exe".to_string()]);
        assert_eq!(s.decide(a, &okul, &[]).unwrap().why, Why::Network);
        assert_eq!(s.decide(a, &okul, &oyun).unwrap().mode, Mode::Off);
        s.exceptions.push(Exception { id: 7, name: "Tatil".into(), on: true, from: "2026-12-20".into(), to: "2026-12-22".into(), mode: Mode::Vpn });
        let d = s.decide(a, &okul, &[]).unwrap();
        assert_eq!((d.mode, d.why, d.name.as_str()), (Mode::Vpn, Why::Exception, "Tatil"));
        assert_eq!(s.decide(a, &okul, &oyun).unwrap().why, Why::App);
        s.on = false;
        assert_eq!(s.decide(a, &okul, &oyun), None);
    }

    #[test]
    fn siradaki_degisim() {
        let s = sample();
        let (when, d) = s.next_change(at("2026-12-21", 10, 0)).unwrap();
        assert_eq!((when, d.unwrap().mode), (at("2026-12-21", 17, 0), Mode::Off));
        let (when, d) = s.next_change(at("2026-12-25", 18, 0)).unwrap();
        assert_eq!((when, d.unwrap().mode), (at("2026-12-25", 22, 0), Mode::Dpi));
        // Cumartesi 02.00'den sonra ilk değişim pazartesi 09.00.
        let (when, _) = s.next_change(at("2026-12-26", 3, 0)).unwrap();
        assert_eq!(when, at("2026-12-28", 9, 0));
        // Hep aynı moddaysa değişim yok.
        let hep = Schedule { on: true, days: [Some(Mode::Dpi); 7], ..Default::default() };
        assert_eq!(hep.next_change(at("2026-12-21", 0, 0)), None);
    }

    #[test]
    fn gunun_dilimleri() {
        let s = sample();
        let d: Vec<_> = s.slices(time::parse_date("2026-12-25").unwrap()).into_iter().map(|(a, b, d)| (a / 60, b / 60, d.unwrap().mode)).collect();
        assert_eq!(d, [(0, 9, Mode::Off), (9, 17, Mode::Vpn), (17, 22, Mode::Off), (22, 24, Mode::Dpi)]);
    }

    #[test]
    fn an_hesabi() {
        let a = at("2026-12-31", 23, 30);
        assert_eq!(a.plus(60), at("2027-01-01", 0, 30));
        assert_eq!(a.minutes_until(a.plus(1500)), 1500);
    }
}
