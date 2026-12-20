//! Bulunulan yer ve güneşin saatleri. Yer, verilmediyse IP adresinden şehir düzeyinde bulunur (geojs.io).

use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows::Win32::System::SystemInformation::{GetLocalTime, GetSystemTime};

use crate::time::days_from_civil;

type Place = (f64, f64);

/// IP'den bulunan yer ve son deneme.
static FOUND: Mutex<(Option<Place>, Option<Instant>)> = Mutex::new((None, None));
const RETRY: Duration = Duration::from_secs(300);

/// `manual` "41.0, 28.9" biçimindeyse o; değilse IP'den. Ağa çıkabilir: arka plandan çağır.
pub fn find(manual: &str) -> Option<Place> {
    if let Some(p) = parse(manual) {
        return Some(p);
    }
    let mut f = FOUND.lock().unwrap();
    if f.0.is_none() && f.1.is_none_or(|t| t.elapsed() > RETRY) {
        f.1 = Some(Instant::now());
        match crate::http::json("https://get.geojs.io/v1/ip/geo.json") {
            Ok(v) => {
                let n = |k: &str| v[k].as_f64().or_else(|| v[k].as_str()?.parse().ok());
                f.0 = n("latitude").zip(n("longitude"));
            }
            Err(e) => crate::log!("yer bulunamadı: {e}"),
        }
    }
    f.0
}

pub fn parse(s: &str) -> Option<Place> {
    let (a, b) = s.split_once(',')?;
    let (lat, lon) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
    ((-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon)).then_some((lat, lon))
}

/// Yerel saatin UTC'den farkı, dakika.
pub fn utc_offset() -> i32 {
    let (l, u) = unsafe { (GetLocalTime(), GetSystemTime()) };
    let m = |t: windows::Win32::Foundation::SYSTEMTIME| {
        days_from_civil(t.wYear as i32, t.wMonth as u32, t.wDay as u32) * 1440 + t.wHour as i64 * 60 + t.wMinute as i64
    };
    (m(l) - m(u)) as i32
}

/// O günün doğuşu ve batışı, gece yarısından beri dakika. Kutuplarda güneşin doğmadığı ya da batmadığı gün `None`.
pub fn sun(days: i64, (lat, lon): Place, offset: i32) -> Option<(u32, u32)> {
    // NOAA'nın kısa hesabı: bir iki dakika şaşar.
    let g = std::f64::consts::TAU / 365.2422 * ((days as f64 + 0.5 - lon / 360.0) - days_from_civil(2000, 1, 1) as f64);
    let eq = 229.18 * (0.000075 + 0.001868 * g.cos() - 0.032077 * g.sin() - 0.014615 * (2.0 * g).cos() - 0.040849 * (2.0 * g).sin());
    let dec = 0.006918 - 0.399912 * g.cos() + 0.070257 * g.sin() - 0.006758 * (2.0 * g).cos() + 0.000907 * (2.0 * g).sin() - 0.002697 * (3.0 * g).cos()
        + 0.00148 * (3.0 * g).sin();
    let lat = lat.to_radians();
    let cos = (90.833f64.to_radians().cos() - lat.sin() * dec.sin()) / (lat.cos() * dec.cos());
    if !(-1.0..=1.0).contains(&cos) {
        return None;
    }
    let half = cos.acos().to_degrees() * 4.0;
    let noon = 720.0 - 4.0 * lon - eq + offset as f64;
    let m = |v: f64| v.round().rem_euclid(1440.0) as u32;
    Some((m(noon - half), m(noon + half)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gunes() {
        // İstanbul: 21 Haziran 2026 05:32–20:39, 21 Aralık 2026 08:25–17:37 (UTC+3).
        let near = |a: (u32, u32), b: (u32, u32)| a.0.abs_diff(b.0) <= 4 && a.1.abs_diff(b.1) <= 4;
        let at = |m, d| sun(days_from_civil(2026, m, d), (41.01, 28.97), 180).unwrap();
        assert!(near(at(6, 21), (332, 1239)), "{:?}", at(6, 21));
        assert!(near(at(12, 21), (505, 1057)), "{:?}", at(12, 21));
        assert_eq!(sun(days_from_civil(2026, 12, 21), (78.0, 15.0), 60), None);
        assert_eq!(parse("41.0, 28.9"), Some((41.0, 28.9)));
        assert_eq!(parse("141, 28"), None);
    }
}
