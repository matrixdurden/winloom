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

    /// Tarayıcının açamadığı fotoğraf biçimi çevrilmiş kopyasıyla gösterilir.
    pub(crate) fn url(&self, path: &Path) -> String {
        let foreign = path.extension().is_some_and(|e| ["heic", "heif", "tif", "tiff", "jxr"].iter().any(|x| e.eq_ignore_ascii_case(x)));
        let shown = if foreign { photos::convert(path, &self.ctx.dir.join("cache")).ok() } else { None };
        self.ctx.host.asset(shown.as_deref().unwrap_or(path))
    }
}

/// Dosya adı olabilecek ad.
pub(crate) fn clean(name: &str) -> String {
    name.trim().chars().filter(|c| !c.is_control() && !r#"<>:"/\|?*."#.contains(*c)).take(60).collect::<String>().trim().into()
}
