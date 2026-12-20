//! Fotoğraf klasörü: hangi fotoğraf ekranda, hangisi sırada. Açma ve geçiş sayfanın işi; tarayıcının
//! tanımadığı biçimler (HEIC, TIFF, JPEG XR) burada bir kez JPEG'e çevrilir.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::core::PCWSTR;
use winloom_core::{log, win};

const NATIVE: &[&str] = &["jpg", "jpeg", "jfif", "png", "bmp", "gif", "webp", "avif"];
const FOREIGN: &[&str] = &["heic", "heif", "tif", "tiff", "jxr"];
/// Çevrilen fotoğrafın uzun kenarı; 4K ekrana yeter.
const MAX_SIDE: u32 = 3840;
/// Klasöre eklenen ve silinenler için.
const RESCAN: Duration = Duration::from_secs(120);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub folder: PathBuf,
    /// Bir fotoğrafın ekranda kaldığı süre, saniye.
    pub hold: u64,
    /// Geçişin süresi, saniye.
    pub fade: f32,
    pub shuffle: bool,
    /// Alt klasörlerdekiler de.
    pub deep: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config { folder: PathBuf::new(), hold: 300, fade: 1.6, shuffle: true, deep: true }
    }
}

#[derive(Default)]
pub struct Photos {
    cfg: Config,
    files: Vec<PathBuf>,
    /// Gösterilecekler, sondan başlayarak: karışıkta hepsi bir kez gösterilmeden tekrar gelmez.
    bag: Vec<PathBuf>,
    scanned: Option<Instant>,
    since: Option<Instant>,
    skip: bool,
    /// Ekrandaki ve sıradaki.
    pub now: Option<PathBuf>,
    pub next: Option<PathBuf>,
}

impl Photos {
    pub fn count(&self) -> usize {
        self.files.len()
    }

    pub fn skip(&mut self) {
        self.skip = true;
    }

    /// Bir şey değiştiyse `true`.
    pub fn tick(&mut self, cfg: &Config, cache: &Path) -> bool {
        if (&self.cfg.folder, self.cfg.deep, self.cfg.shuffle) != (&cfg.folder, cfg.deep, cfg.shuffle) {
            *self = Photos::default();
        }
        self.cfg = cfg.clone();
        if cfg.folder.as_os_str().is_empty() {
            return false;
        }
        let mut changed = false;
        if self.scanned.is_none_or(|t| t.elapsed() > RESCAN) {
            self.scanned = Some(Instant::now());
            let mut files = Vec::new();
            scan(&cfg.folder, cfg.deep, 0, &mut files);
            files.sort();
            if files != self.files {
                self.bag.clear();
                self.files = files;
                changed = true;
            }
        }
        if self.now.is_none() {
            self.now = self.take(cache);
            self.next = self.take(cache);
            self.since = Some(Instant::now());
            return changed || self.now.is_some();
        }
        if self.next.is_some() && (self.skip || self.since.is_none_or(|t| t.elapsed().as_secs() >= cfg.hold)) {
            self.skip = false;
            self.now = self.next.take();
            self.next = self.take(cache);
            self.since = Some(Instant::now());
            changed = true;
        }
        changed
    }

    fn take(&mut self, cache: &Path) -> Option<PathBuf> {
        if self.files.len() < 2 && self.now.is_some() {
            return None;
        }
        while !self.files.is_empty() {
            if self.bag.is_empty() {
                self.bag = self.files.iter().rev().cloned().collect();
                if self.cfg.shuffle {
                    shuffle(&mut self.bag);
                }
                // Turun ilki, bir öncekinin sonuncusu olmasın.
                if self.bag.len() > 1 && self.bag.last() == self.now.as_ref() {
                    let last = self.bag.len() - 1;
                    self.bag.swap(0, last);
                }
            }
            let Some(p) = self.bag.pop() else { break };
            if !FOREIGN.contains(&ext(&p).as_str()) {
                return Some(p);
            }
            match convert(&p, cache) {
                Ok(jpg) => return Some(jpg),
                Err(e) => {
                    log!("fotoğraf açılamadı: {}: {}", p.display(), e.message());
                    self.files.retain(|f| *f != p);
                }
            }
        }
        None
    }
}

fn ext(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

pub fn is_photo(p: &Path) -> bool {
    NATIVE.contains(&ext(p).as_str()) || FOREIGN.contains(&ext(p).as_str())
}

fn scan(dir: &Path, deep: bool, depth: u32, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let (p, Ok(kind)) = (e.path(), e.file_type()) else { continue };
        if kind.is_dir() && deep && depth < 8 {
            scan(&p, deep, depth + 1, out);
        } else if kind.is_file() && is_photo(&p) {
            out.push(p);
        }
    }
}

fn shuffle<T>(v: &mut [T]) {
    let mut x = std::time::UNIX_EPOCH.elapsed().map_or(1, |d| d.as_nanos() as u64) | 1;
    for i in (1..v.len()).rev() {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        v.swap(i, (x % (i as u64 + 1)) as usize);
    }
}

/// Fotoğrafı JPEG olarak saklar; daha önce çevrildiyse onu verir.
pub fn convert(src: &Path, cache: &Path) -> windows::core::Result<PathBuf> {
    let stamp = std::fs::metadata(src).map(|m| (m.len(), m.modified().ok())).ok();
    let key = winloom_core::http::sha256(format!("{}{stamp:?}", src.display()).as_bytes());
    let out = cache.join(format!("{}.jpg", &key[..24]));
    if out.exists() {
        return Ok(out);
    }
    let _ = std::fs::create_dir_all(cache);
    win::com();
    let tmp = out.with_extension("yeni");
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let path = win::wide(src);
        let frame = f.CreateDecoderFromFilename(PCWSTR(path.as_ptr()), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
        let (mut w, mut h) = (0, 0);
        frame.GetSize(&mut w, &mut h)?;
        let k = (MAX_SIDE as f64 / w.max(h).max(1) as f64).min(1.0);
        let (w, h) = (((w as f64 * k) as u32).max(1), ((h as f64 * k) as u32).max(1));
        let small = f.CreateBitmapScaler()?;
        small.Initialize(&frame, w, h, WICBitmapInterpolationModeFant)?;
        let mut format = GUID_WICPixelFormat24bppBGR;
        let plain = f.CreateFormatConverter()?;
        plain.Initialize(&small, &format, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;

        let to = win::wide(&tmp);
        let stream = f.CreateStream()?;
        stream.InitializeFromFilename(PCWSTR(to.as_ptr()), GENERIC_WRITE.0)?;
        let enc = f.CreateEncoder(&GUID_ContainerFormatJpeg, std::ptr::null())?;
        enc.Initialize(&stream, WICBitmapEncoderNoCache)?;
        let mut page = None;
        enc.CreateNewFrame(&mut page, &mut None)?;
        let page = page.ok_or_else(windows::core::Error::empty)?;
        page.Initialize(None)?;
        page.SetSize(w, h)?;
        page.SetPixelFormat(&mut format)?;
        page.WriteSource(&plain, std::ptr::null())?;
        page.Commit()?;
        enc.Commit()?;
    }
    std::fs::rename(&tmp, &out).map_err(|e| windows::core::Error::new(windows::Win32::Foundation::E_FAIL, e.to_string()))?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hepsi_bir_kez_gosterilir() {
        let dir = std::env::temp_dir().join("winloom-foto-test");
        let _ = std::fs::create_dir_all(dir.join("alt"));
        for f in ["a.jpg", "b.PNG", "not.txt", "alt/c.webp"] {
            std::fs::write(dir.join(f), b"x").unwrap();
        }
        let cfg = Config { folder: dir.clone(), hold: 1000, ..Default::default() };
        let mut p = Photos::default();
        assert!(p.tick(&cfg, &dir) && p.count() == 3);
        let mut seen = vec![p.now.clone().unwrap()];
        for _ in 0..2 {
            p.skip();
            assert!(p.tick(&cfg, &dir));
            seen.push(p.now.clone().unwrap());
        }
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), 3);
        assert!(!p.tick(&cfg, &dir));
        assert!(p.tick(&Config { deep: false, ..cfg }, &dir) && p.count() == 2);
    }

    /// Açılamayan dosya hata verir, uygulamayı düşürmez.
    #[test]
    fn bozuk_dosya() {
        let p = std::env::temp_dir().join("winloom-bozuk.tif");
        std::fs::write(&p, b"degil").unwrap();
        assert!(convert(&p, &std::env::temp_dir()).is_err());
    }
}
