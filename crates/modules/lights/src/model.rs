//! Desteklenen ışık modelleri. Bir `Model` Bluetooth adından tanınır, komutların hangi GATT özelliğine ve
//! hangi baytlarla yazılacağını verir; gerisi modeli bilmez, yalnızca `Cmd` gönderir.
//! Yeni ürün: `src/<model>.rs`'de bir `pub static MODEL` ve `MODELS`'e bir satır.

use windows::core::GUID;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cmd {
    Power(bool),
    Color([u8; 3]),
    /// 0..1
    Brightness(f32),
    /// Modelin `effects` listesindeki kimlik.
    Effect(u16),
    /// 0..1
    Speed(f32),
    Reverse(bool),
}

/// Işığın kendi içinde çalan hazır efekti.
pub struct Effect {
    pub id: u16,
    /// İngilizce ad; Türkçesi `turkish` ile.
    pub name: &'static str,
}

pub struct Model {
    pub id: &'static str,
    /// Reklamdaki Bluetooth adı bu modelin mi.
    pub matches: fn(&str) -> bool,
    /// Komutların yazıldığı özellik.
    pub write: GUID,
    /// Cihazın cevap verdiği özellik (yalnızca günlüğe).
    pub notify: Option<GUID>,
    /// Bağlanınca ilk gönderilen; boş olabilir.
    pub hello: &'static [u8],
    pub effects: &'static [Effect],
    /// Modelin desteklemediği komutta `None`.
    pub encode: fn(Cmd) -> Option<Vec<u8>>,
}

pub static MODELS: &[&Model] = &[&crate::starlight::MODEL];

pub fn for_name(name: &str) -> Option<&'static Model> {
    MODELS.iter().copied().find(|m| (m.matches)(name))
}

pub fn by_id(id: &str) -> &'static Model {
    MODELS.iter().copied().find(|m| m.id == id).unwrap_or(MODELS[0])
}

/// Efekt adları renk ve hareket sözcüklerinden oluşur ("Red / Green Wave"): sözcük sözcük çevrilir,
/// kısaltmalar (RGB) olduğu gibi kalır.
pub fn turkish(name: &str) -> String {
    let mut s = name.replace("Open / Close", "aç-kapa");
    for (en, tr) in PHRASES {
        s = s.replace(en, tr);
    }
    let words: Vec<&str> = s.split(' ').map(|w| WORDS.iter().find(|(en, _)| *en == w).map_or(w, |(_, tr)| tr)).collect();
    let s = words.join(" ").replace("aç-kapa", "aç / kapa");
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}

const PHRASES: &[(&str, &str)] = &[
    ("Color Energy", "renk enerjisi"),
    ("Color Bounce", "renk sekmesi"),
    ("Color Flicker", "renk titremesi"),
    ("Soft Rainbow", "yumuşak gökkuşağı"),
];

const WORDS: &[(&str, &str)] = &[
    ("Rainbow", "gökkuşağı"),
    ("Symphony", "senfoni"),
    ("Red", "kırmızı"),
    ("Green", "yeşil"),
    ("Blue", "mavi"),
    ("Yellow", "sarı"),
    ("Cyan", "turkuaz"),
    ("Purple", "mor"),
    ("White", "beyaz"),
    ("Black", "siyah"),
    ("Bounce", "sekme"),
    ("Flash", "flaş"),
    ("Breathing", "nefes"),
    ("Fade", "geçiş"),
    ("Runner", "koşucu"),
    ("Chase", "kovalamaca"),
    ("Flicker", "titreme"),
    ("Scan", "tarama"),
    ("Center", "merkez"),
    ("Pulse", "nabız"),
    ("Transition", "geçiş"),
    ("Wave", "dalga"),
    ("Tail", "kuyruk"),
    ("Run", "koşu"),
    ("Dot", "nokta"),
    ("Dots", "noktalar"),
];

#[cfg(test)]
mod tests {
    use super::turkish;

    #[test]
    fn turkce_adlar() {
        assert_eq!(turkish("Red / Green Wave"), "Kırmızı / yeşil dalga");
        assert_eq!(turkish("Rainbow Open / Close"), "Gökkuşağı aç / kapa");
        assert_eq!(turkish("PCY Run"), "PCY koşu");
    }
}
