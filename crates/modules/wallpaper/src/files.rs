//! Kullanıcının dosyaları: kendi shader'ları (`shaders/<ad>.glsl`), eklediği fotoğraf ve videolar.

use super::*;

impl Wallpaper {
    pub(crate) fn all(&self) -> Vec<String> {
        let s = self.settings.get();
        let own = self.shaders().into_iter().map(|x| x.0);
        let photos = (!s.photos.folder.as_os_str().is_empty()).then(|| PHOTOS.to_string());
        BUILTIN.iter().map(|x| x.to_string()).chain(photos).chain(own).chain(s.media.iter().map(|m| m.id.clone())).collect()
    }

    // --- Kullanıcının kendi shader'ları: `shaders/<ad>.glsl` ---

    /// (kimlik, ad, değişme zamanı)
    pub(crate) fn shaders(&self) -> Vec<(String, String, u64)> {
        let mut v: Vec<_> = std::fs::read_dir(self.ctx.dir.join("shaders"))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().strip_suffix(".glsl")?.to_string();
                let at = e.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
                Some((format!("own:{name}"), name, at.as_millis() as u64))
            })
            .collect();
        v.sort();
        v
    }

    pub(crate) fn shader_path(&self, id: &str) -> Result<PathBuf, String> {
        let name = id.strip_prefix("own:").filter(|n| clean(n) == **n && !n.is_empty()).ok_or("shader?")?;
        Ok(self.ctx.dir.join("shaders").join(format!("{name}.glsl")))
    }

    pub(crate) fn save_shader(&self, old: Option<String>, name: &str, code: &str) -> Result<String, String> {
        let name = clean(name);
        if name.is_empty() {
            return Err(t!("give it a name", "bir ad ver").into());
        }
        let id = format!("own:{name}");
        let path = self.shader_path(&id)?;
        if old.as_deref() != Some(&id) && path.exists() {
            return Err(t!("you already have one with that name", "bu adda bir tane zaten var").into());
        }
        std::fs::create_dir_all(self.ctx.dir.join("shaders")).and_then(|_| std::fs::write(&path, code)).map_err(|e| e.to_string())?;
        if let Some(old) = old.filter(|o| *o != id) {
            let _ = std::fs::remove_file(self.shader_path(&old)?);
            self.settings.update(|s| {
                s.picks.values_mut().filter(|v| **v == old).for_each(|v| *v = id.clone());
                if let Some(v) = s.values.remove(&old) {
                    s.values.insert(id.clone(), v);
                }
            });
        }
        Ok(id)
    }

    /// Silinen duvar kâğıdı seçiliyse yerine ilk hazır olan gelir.
    pub(crate) fn forget(&self, id: &str) {
        self.settings.update(|s| {
            s.picks.values_mut().filter(|v| *v == id).for_each(|v| *v = BUILTIN[0].into());
            s.values.remove(id);
            s.media.retain(|m| m.id != id);
        });
    }

    pub(crate) fn add_media(&self, paths: Vec<PathBuf>) -> Option<String> {
        let mut last = None;
        self.settings.update(|s| {
            for path in paths {
                let video = ["mp4", "webm", "m4v", "mov", "mkv"].iter().any(|e| path.extension().is_some_and(|x| x.eq_ignore_ascii_case(e)));
                if !video && !photos::is_photo(&path) {
                    continue;
                }
                let id = match s.media.iter().find(|m| m.path == path) {
                    Some(m) => m.id.clone(),
                    None => {
                        let id = format!("file:{}", &winloom_core::http::sha256(path.to_string_lossy().as_bytes())[..12]);
                        s.media.push(Media { id: id.clone(), path, video });
                        id
                    }
                };
                last = Some(id);
            }
        });
        last
    }

    // --- Shader'ların dosyaları: `shaders/files/` ---

    fn files_dir(&self) -> PathBuf {
        self.ctx.dir.join("shaders").join("files")
    }

    pub(crate) fn files(&self) -> Vec<Value> {
        let mut v: Vec<PathBuf> = std::fs::read_dir(self.files_dir()).into_iter().flatten().flatten().map(|e| e.path()).collect();
        v.sort();
        v.iter().filter_map(|p| Some(json!({ "name": p.file_name()?.to_string_lossy(), "kind": kind(p)?, "url": self.ctx.host.asset(p) }))).collect()
    }

    pub(crate) fn pick_files(&self, want: &str) -> Result<Option<String>, String> {
        let (_, endings) = KINDS.iter().find(|k| k.0 == want).ok_or("tür?")?;
        let title = match want {
            "image" => t!("Pictures", "Resimler"),
            "video" => t!("Videos", "Videolar"),
            _ => t!("Music", "Müzik"),
        };
        let filter: Vec<String> = endings.iter().map(|e| format!("*.{e}")).collect();
        self.take_files(pick::files(title, &filter.join(";")))
    }

    /// Dosyaları modülün klasörüne alır: özgünü taşınsa da shader çalışır. Sonuncunun adını döner.
    pub(crate) fn take_files(&self, paths: Vec<PathBuf>) -> Result<Option<String>, String> {
        let mut last = None;
        for path in paths {
            if kind(&path).is_some() {
                last = Some(take(&path, &self.files_dir()).map_err(|e| e.to_string())?);
            }
        }
        Ok(last)
    }

    pub(crate) fn remove_file(&self, name: &str) -> Result<(), String> {
        let path = self.files_dir().join(Path::new(name).file_name().ok_or("dosya?")?);
        std::fs::remove_file(path).map_err(|e| e.to_string())
    }

    /// Tarayıcının açamadığı fotoğraf biçimi çevrilmiş kopyasıyla gösterilir.
    pub(crate) fn url(&self, path: &Path) -> String {
        let foreign = path.extension().is_some_and(|e| ["heic", "heif", "tif", "tiff", "jxr"].iter().any(|x| e.eq_ignore_ascii_case(x)));
        let shown = if foreign { photos::convert(path, &self.ctx.dir.join("cache")).ok() } else { None };
        self.ctx.host.asset(shown.as_deref().unwrap_or(path))
    }
}

const KINDS: &[(&str, &[&str])] = &[
    ("image", &["jpg", "jpeg", "png", "webp", "avif", "bmp", "gif"]),
    ("video", &["mp4", "webm", "m4v", "mov", "mkv"]),
    ("music", &["mp3", "ogg", "opus", "flac", "wav", "m4a", "aac"]),
];

fn kind(p: &Path) -> Option<&'static str> {
    let e = p.extension()?.to_string_lossy().to_lowercase();
    KINDS.iter().find(|k| k.1.contains(&e.as_str())).map(|k| k.0)
}

/// Kopyalar; büyük dosya aynı diskteyse kopya yerine ikinci bir ad alır. Ad boşluksuzdur, çünkü kanal
/// satırında geçer; aynı adda başka bir dosya varsa sonuna sayı gelir.
fn take(from: &Path, dir: &Path) -> std::io::Result<String> {
    let part = |s: Option<&std::ffi::OsStr>| clean(&s.unwrap_or_default().to_string_lossy()).split_whitespace().collect::<Vec<_>>().join("-");
    let (stem, end) = (part(from.file_stem()), part(from.extension()).to_lowercase());
    let stem = if stem.is_empty() { "dosya".into() } else { stem };
    std::fs::create_dir_all(dir)?;
    let size = from.metadata()?.len();
    for n in 1.. {
        let name = if n == 1 { format!("{stem}.{end}") } else { format!("{stem}-{n}.{end}") };
        let to = dir.join(&name);
        if let Ok(m) = to.metadata() {
            // Aynı dosya yeniden seçildi.
            if m.len() == size && (size > BIG || std::fs::read(&to)? == std::fs::read(from)?) {
                return Ok(name);
            }
            continue;
        }
        if size < BIG || std::fs::hard_link(from, &to).is_err() {
            std::fs::copy(from, &to)?;
        }
        return Ok(name);
    }
    unreachable!()
}
const BIG: u64 = 64 << 20;

/// Dosya adı olabilecek ad.
pub(crate) fn clean(name: &str) -> String {
    name.trim().chars().filter(|c| !c.is_control() && !r#"<>:"/\|?*."#.contains(*c)).take(60).collect::<String>().trim().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shader_dosyasi() {
        let dir = std::env::temp_dir().join(format!("winloom-dosya-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("a")).unwrap();
        let from = dir.join("Yaz  tatili (1).JPG");
        let into = dir.join("files");
        std::fs::write(&from, b"bir").unwrap();
        assert_eq!(take(&from, &into).unwrap(), "Yaz-tatili-(1).jpg");
        assert_eq!(take(&from, &into).unwrap(), "Yaz-tatili-(1).jpg");
        let other = dir.join("a").join("Yaz tatili (1).jpg");
        std::fs::write(&other, b"iki").unwrap();
        assert_eq!(take(&other, &into).unwrap(), "Yaz-tatili-(1)-2.jpg");
        assert_eq!((kind(&from), kind(Path::new("a.txt"))), (Some("image"), None));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
