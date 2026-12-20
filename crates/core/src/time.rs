//! Yerel saat ve takvim: zamanlayıcının ihtiyaç duyduğu kadarı. Günler 1970-01-01'den beri sayılır.

use windows::Win32::System::SystemInformation::GetLocalTime;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Local {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

impl Local {
    pub fn now() -> Local {
        let t = unsafe { GetLocalTime() };
        Local {
            year: t.wYear as i32,
            month: t.wMonth as u32,
            day: t.wDay as u32,
            hour: t.wHour as u32,
            minute: t.wMinute as u32,
            second: t.wSecond as u32,
        }
    }

    pub fn stamp(&self) -> String {
        format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", self.year, self.month, self.day, self.hour, self.minute, self.second)
    }

    /// 1970-01-01'den beri geçen gün.
    pub fn days(&self) -> i64 {
        days_from_civil(self.year, self.month, self.day)
    }

    /// Gece yarısından beri geçen dakika.
    pub fn minute_of_day(&self) -> u32 {
        self.hour * 60 + self.minute
    }
}

/// Haftanın günü: 0 pazartesi … 6 pazar.
pub fn weekday(days: i64) -> u32 {
    (days + 3).rem_euclid(7) as u32
}

/// Takvim gününden 1970'ten beri gün sayısına (Howard Hinnant'ın yöntemi).
pub fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = y as i64 - (m <= 2) as i64;
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * ((m as i64 + 9) % 12) + 2) / 5 + d as i64 - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

pub fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    ((yoe + era * 400 + (m <= 2) as i64) as i32, m, d)
}

/// `YYYY-AA-GG`.
pub fn date_text(days: i64) -> String {
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}")
}

pub fn parse_date(s: &str) -> Option<i64> {
    let mut p = s.split('-');
    let (y, m, d) = (p.next()?.parse().ok()?, p.next()?.parse().ok()?, p.next()?.parse().ok()?);
    ((1..=12).contains(&m) && (1..=31).contains(&d) && p.next().is_none()).then(|| days_from_civil(y, m, d))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takvim_gidip_gelir() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(weekday(0), 3); // 1 Ocak 1970 perşembe
        for d in [-1000, 0, 59, 60, 20_000, 20_807, 60_000] {
            let (y, m, g) = civil_from_days(d);
            assert_eq!(days_from_civil(y, m, g), d);
        }
        assert_eq!(weekday(parse_date("2026-12-20").unwrap()), 6); // pazar
        assert_eq!(parse_date("2026-13-01"), None);
    }
}
