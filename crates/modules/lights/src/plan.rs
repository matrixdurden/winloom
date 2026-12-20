//! Zamanlama: hangi kural ne zaman çalışır (saf hesap). Anlar 1970'ten beri dakikadır.

use serde::{Deserialize, Serialize};
use winloom_core::time;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum When {
    Time,
    Sunrise,
    Sunset,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Act {
    On,
    Off,
    Music,
    Screen,
    Scene { id: String },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    pub id: u32,
    pub on: bool,
    /// Pazartesiden başlar.
    pub days: [bool; 7],
    pub when: When,
    /// `Time`: günün dakikası; güneşte: ondan kaç dakika sonra (eksi: önce).
    pub minute: i32,
    pub act: Act,
    /// Dakika: açarken yavaşça yanar, kapatırken yavaşça söner.
    #[serde(default)]
    pub fade: u32,
}

/// O günün doğuşu ve batışı, dakika.
pub type Sun<'a> = &'a dyn Fn(i64) -> Option<(u32, u32)>;

impl Rule {
    fn at(&self, day: i64, sun: Sun) -> Option<i64> {
        if !self.on || !self.days[time::weekday(day) as usize] {
            return None;
        }
        let m = match self.when {
            When::Time => self.minute,
            When::Sunrise => sun(day)?.0 as i32 + self.minute,
            When::Sunset => sun(day)?.1 as i32 + self.minute,
        };
        Some(day * 1440 + m as i64)
    }
}

fn all<'a>(rules: &'a [Rule], days: std::ops::RangeInclusive<i64>, sun: Sun) -> Vec<(i64, &'a Rule)> {
    days.flat_map(|d| rules.iter().filter_map(move |r| Some((r.at(d, sun)?, r)))).collect()
}

/// `after` ile `now` arasına (dahil) düşen son kural. Birden çoksa sonuncusunun dediği olur.
pub fn due<'a>(rules: &'a [Rule], after: i64, now: i64, sun: Sun) -> Option<&'a Rule> {
    let days = after.div_euclid(1440) - 1..=now.div_euclid(1440) + 1;
    all(rules, days, sun).into_iter().filter(|(t, _)| *t > after && *t <= now).max_by_key(|(t, _)| *t).map(|(_, r)| r)
}

/// Sıradaki kural ve anı.
pub fn next<'a>(rules: &'a [Rule], now: i64, sun: Sun) -> Option<(i64, &'a Rule)> {
    let today = now.div_euclid(1440);
    all(rules, today - 1..=today + 8, sun).into_iter().filter(|(t, _)| *t > now).min_by_key(|(t, _)| *t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(id: u32, days: &[usize], when: When, minute: i32) -> Rule {
        Rule { id, on: true, days: std::array::from_fn(|i| days.contains(&i)), when, minute, act: Act::On, fade: 0 }
    }

    #[test]
    fn sirasi_gelen() {
        // 2026-12-20 pazar.
        let day = time::parse_date("2026-12-20").unwrap();
        let sun = |_| Some((500, 1060));
        let rules = [rule(1, &[0, 1, 2, 3, 4], When::Time, 1380), rule(2, &[6], When::Sunset, -30), rule(3, &[5], When::Time, 10)];
        let at = |m: i64| day * 1440 + m;
        assert_eq!(next(&rules, at(0), &sun), Some((at(1030), &rules[1])));
        assert_eq!(next(&rules, at(1030), &sun).unwrap().0, at(1440 + 1380));
        assert_eq!(due(&rules, at(1025), at(1035), &sun).map(|r| r.id), Some(2));
        assert_eq!(due(&rules, at(1030), at(1035), &sun), None);
        // Güneşin batmadığı yerde güneş kuralı çalışmaz.
        assert_eq!(due(&rules, at(0), at(1439), &|_| None), None);
    }
}
