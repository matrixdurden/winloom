//! Bulunulan yerin şu anki havası (Open-Meteo; anahtar istemez). Yalnızca ekrandaki duvar kâğıdı ya da bir
//! parçacık isteyince, yarım saatte bir sorulur.

use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Weather {
    pub temp: f64,
    /// WMO hava kodu.
    pub code: u64,
    pub day: bool,
    /// `iWeather`: bulut, yağmur, kar, sis; 0..1.
    pub sky: [f64; 4],
}

pub fn fetch((lat, lon): (f64, f64)) -> Result<Weather, String> {
    let url = format!("https://api.open-meteo.com/v1/forecast?latitude={lat:.2}&longitude={lon:.2}&current=weather_code,cloud_cover,temperature_2m,is_day");
    let v = winloom_core::http::json(&url)?;
    let c = &v["current"];
    let code = c["weather_code"].as_u64().ok_or("weather_code?")?;
    Ok(Weather {
        temp: c["temperature_2m"].as_f64().ok_or("temperature_2m?")?,
        code,
        day: c["is_day"].as_u64() != Some(0),
        sky: sky(code, c["cloud_cover"].as_f64().unwrap_or(0.0) / 100.0),
    })
}

fn sky(code: u64, cloud: f64) -> [f64; 4] {
    let (rain, snow, fog) = match code {
        45 | 48 => (0.0, 0.0, 1.0),
        51..=57 => (0.25, 0.0, 0.2),
        61 | 80 => (0.4, 0.0, 0.0),
        63 | 81 | 66 => (0.65, 0.0, 0.0),
        65 | 82 | 67 => (0.9, 0.0, 0.0),
        71 | 85 | 77 => (0.0, 0.35, 0.0),
        73 => (0.0, 0.6, 0.0),
        75 | 86 => (0.0, 0.9, 0.0),
        95..=99 => (1.0, 0.0, 0.0),
        _ => (0.0, 0.0, 0.0),
    };
    [if rain + snow > 0.0 { cloud.max(0.8) } else { cloud }, rain, snow, fog]
}

#[cfg(test)]
mod tests {
    #[test]
    fn kodlar() {
        assert_eq!(super::sky(0, 0.1), [0.1, 0.0, 0.0, 0.0]);
        assert_eq!(super::sky(63, 0.5), [0.8, 0.65, 0.0, 0.0]);
    }
}
