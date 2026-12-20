//! Ses listesi ve ayarlar. Eklenen dosyalar modülün klasörüne kopyalanır: aslı silinse de çalar.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::decode;
use crate::player::{Again, Play};
use winloom_core::{log, t};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sound {
    pub id: u64,
    pub name: String,
    /// `sounds` klasöründeki dosya adı.
    pub file: String,
    pub key: String,
    /// Boşsa kategorisiz.
    pub category: String,
    /// 1: olduğu gibi.
    pub volume: f32,
    /// Kırpma (saniye); `end` 0 ise sonuna dek.
    pub start: f64,
    pub end: f64,
    pub looped: bool,
    pub duration: f32,
    /// Ortak yüksekliğe getiren çarpan.
    pub even: f32,
}

impl Default for Sound {
    fn default() -> Self {
        Sound {
            id: 0,
            name: String::new(),
            file: String::new(),
            key: String::new(),
            category: String::new(),
            volume: 1.0,
            start: 0.0,
            end: 0.0,
            looped: false,
            duration: 0.0,
            even: 1.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub sounds: Vec<Sound>,
    pub categories: Vec<String>,
    /// Mikrofona giden ve kendi duyduğun düzey, 0–100.
    pub mic: u32,
    pub ear: u32,
    /// Sesleri kendin de duy.
    pub hear: bool,
    /// Kendi duyduğun çıkış; boşsa varsayılan.
    pub device: String,
    pub stop_key: String,
    /// Son saniyeleri hatırla.
    pub clip: bool,
    pub clip_key: String,
    pub seconds: u32,
    pub again: Again,
    /// Farklı sesler aynı anda çalabilir.
    pub together: bool,
    /// Sesleri aynı yüksekliğe getir.
    pub level: bool,
    /// Ses çalarken basılı tutulacak bas-konuş tuşu.
    pub talk_key: String,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            sounds: Vec::new(),
            categories: Vec::new(),
            mic: 70,
            ear: 50,
            hear: true,
            device: String::new(),
            stop_key: String::new(),
            clip: true,
            clip_key: "Ctrl+Alt+L".into(),
            seconds: 10,
            again: Again::Stop,
            together: true,
            level: false,
            talk_key: String::new(),
        }
    }
}

/// 0–100 kaydırıcı → doğrusal kazanç. Kulak logaritmik duyduğu için kare eğri.
pub fn gain(level: u32) -> f32 {
    let x = level.min(100) as f32 / 100.0;
    x * x
}

impl Config {
    pub fn find(&self, id: u64) -> Option<&Sound> {
        self.sounds.iter().find(|s| s.id == id)
    }

    pub fn play(&self, s: &Sound, dir: &Path) -> Play {
        let gain = s.volume * if self.level { s.even } else { 1.0 };
        Play { id: s.id, path: dir.join(&s.file), gain, start: s.start, end: s.end, looped: s.looped }
    }

    /// Kısayolu bir sahibe verir, aynı tuşu kullanan öbürlerinden alır. `id` 0: durdur, 1: klip;
    /// seslerin kimliği 2'den başlar.
    pub fn bind(&mut self, id: u64, key: &str) {
        let (stop, clip) = (&mut self.stop_key, &mut self.clip_key);
        for (owner, k) in [(STOP, stop), (CLIP, clip)].into_iter().chain(self.sounds.iter_mut().map(|s| (s.id, &mut s.key))) {
            if owner == id {
                *k = key.into();
            } else if !key.is_empty() && k == key {
                k.clear();
            }
        }
    }

    /// Sesi `before`'un önüne (yoksa sona) taşır.
    pub fn reorder(&mut self, id: u64, before: Option<u64>) {
        let Some(at) = self.sounds.iter().position(|s| s.id == id).filter(|_| before != Some(id)) else { return };
        let s = self.sounds.remove(at);
        let to = before.and_then(|b| self.sounds.iter().position(|s| s.id == b)).unwrap_or(self.sounds.len());
        self.sounds.insert(to, s);
    }

    pub fn push(&mut self, mut s: Sound) -> u64 {
        s.id = self.sounds.iter().map(|s| s.id).max().unwrap_or(0).max(CLIP) + 1;
        let id = s.id;
        self.sounds.push(s);
        id
    }
}

pub const STOP: u64 = 0;
pub const CLIP: u64 = 1;

pub fn is_audio(p: &Path) -> bool {
    p.extension().is_some_and(|e| decode::EXTENSIONS.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

/// Dosya adında olamayacak karakterler atılmış, kısaltılmış ad.
pub fn file_name(name: &str) -> String {
    let clean: String = name.chars().filter(|c| !c.is_control() && !r#"<>:"/\|?*"#.contains(*c)).take(60).collect();
    let clean = clean.trim().trim_end_matches('.').trim();
    if clean.is_empty() { "ses".into() } else { clean.into() }
}

/// Klasörde olmayan bir yol: "ad.mp3", "ad (2).mp3"…
pub fn free_path(dir: &Path, name: &str, ext: &str) -> PathBuf {
    let name = file_name(name);
    (1..)
        .map(|n| dir.join(if n == 1 { format!("{name}.{ext}") } else { format!("{name} ({n}).{ext}") }))
        .find(|p| !p.exists())
        .unwrap()
}

/// Dosyayı klasöre alır ve tanır. Açılamayan dosya geride kopya bırakmaz.
pub fn import(dir: &Path, from: &Path, name: &str) -> Result<Sound, String> {
    if !is_audio(from) {
        let n = from.file_name().unwrap_or_default().to_string_lossy().into_owned();
        return Err(format!("{}: {n}", t!("not a sound file", "ses dosyası değil")));
    }
    let shape = decode::shape(from)?;
    let ext = from.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let to = if from.parent() == Some(dir) { from.to_path_buf() } else { free_path(dir, name, &ext) };
    if to != from {
        std::fs::copy(from, &to).map_err(|e| e.to_string())?;
    }
    Ok(Sound {
        name: name.trim().into(),
        file: to.file_name().unwrap_or_default().to_string_lossy().into_owned(),
        duration: shape.duration,
        even: shape.even,
        ..Default::default()
    })
}

pub fn stem(p: &Path) -> String {
    p.file_stem().unwrap_or_default().to_string_lossy().into_owned()
}

/// Eski sürümün listesi (`%APPDATA%\lyrebird\ayarlar.txt`): yalnızca okunur, sesler kopyalanır.
pub fn import_old(dir: &Path) -> Option<Config> {
    let path = PathBuf::from(std::env::var_os("APPDATA")?).join("lyrebird").join("ayarlar.txt");
    let (mut c, files) = parse_old(&std::fs::read_to_string(path).ok()?);
    for (from, key, name) in files {
        match import(dir, &from, &name.unwrap_or_else(|| stem(&from))) {
            Ok(s) => {
                c.push(Sound { key, ..s });
            }
            Err(e) => log!("ses paneli: eski ses alınamadı: {e}"),
        }
    }
    log!("ses paneli: eski sürümden {} ses alındı", c.sounds.len());
    Some(c)
}

type OldSound = (PathBuf, String, Option<String>);

fn parse_old(text: &str) -> (Config, Vec<OldSound>) {
    let (mut c, mut files) = (Config::default(), Vec::new());
    for (k, v) in text.lines().filter_map(|l| l.split_once('=')) {
        let v = v.trim();
        match k.trim() {
            "mikrofon" => c.mic = v.parse().unwrap_or(c.mic).min(100),
            "kulaklik" => c.ear = v.parse().unwrap_or(c.ear).min(100),
            "durdur" => c.stop_key = v.into(),
            "klip_kisayol" => c.clip_key = v.into(),
            // ses = <kısayol> | <yol> [| <ad>]
            "ses" => {
                let mut parts = v.splitn(3, '|').map(str::trim);
                if let (Some(key), Some(path)) = (parts.next(), parts.next()) {
                    files.push((path.into(), key.into(), parts.next().filter(|n| !n.is_empty()).map(String::from)));
                }
            }
            _ => {}
        }
    }
    (c, files)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(n: u64) -> Config {
        let mut c = Config::default();
        (0..n).for_each(|i| {
            c.push(Sound { name: i.to_string(), ..Default::default() });
        });
        c
    }

    #[test]
    fn eski_liste() {
        let (c, files) = parse_old("# not\nmikrofon = 41\nklip_kisayol = Ctrl+Alt+L\nses = Ctrl+Alt+1 | C:\\a b\\x.mp3 | Ad\nses =  | D:\\y.wav\n");
        assert_eq!((c.mic, c.ear, c.clip_key.as_str()), (41, 50, "Ctrl+Alt+L"));
        assert_eq!(files[0], (r"C:\a b\x.mp3".into(), "Ctrl+Alt+1".into(), Some("Ad".into())));
        assert_eq!(files[1], (r"D:\y.wav".into(), String::new(), None));
    }

    #[test]
    fn siralama() {
        let mut c = list(4);
        let names = |c: &Config| c.sounds.iter().map(|s| s.name.clone()).collect::<String>();
        let id = |c: &Config, n: &str| c.sounds.iter().find(|s| s.name == n).unwrap().id;
        assert!(c.sounds[0].id > CLIP);
        c.reorder(id(&c, "3"), Some(id(&c, "1")));
        assert_eq!(names(&c), "0312");
        c.reorder(id(&c, "0"), None);
        assert_eq!(names(&c), "3120");
        c.reorder(id(&c, "1"), Some(id(&c, "1")));
        assert_eq!(names(&c), "3120");
    }

    #[test]
    fn ayni_tus_tek_sahipte() {
        let mut c = list(2);
        let (a, b) = (c.sounds[0].id, c.sounds[1].id);
        c.bind(a, "F8");
        c.bind(b, "F8");
        assert_eq!((c.sounds[0].key.as_str(), c.sounds[1].key.as_str()), ("", "F8"));
        c.bind(STOP, "F8");
        assert_eq!((c.sounds[1].key.as_str(), c.stop_key.as_str()), ("", "F8"));
        // Boş tuş kimseden bir şey almaz.
        c.bind(a, "");
        assert_eq!(c.stop_key, "F8");
    }

    #[test]
    fn dosya_adlari() {
        assert_eq!(file_name("a/b: c?."), "ab c");
        assert_eq!(file_name("  ??? "), "ses");
        assert!(is_audio(Path::new("x.MP3")) && !is_audio(Path::new("x.txt")));
    }
}
