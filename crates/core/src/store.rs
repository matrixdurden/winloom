//! Ayar deposu: tek bir JSON dosyası. Yazma önce yan dosyaya yapılır, sonra yerine geçer; elektrik
//! kesilse de dosya ya eski ya yeni haliyle kalır. Bozuk dosya silinmez, `.bozuk` adıyla saklanır.

use serde::{Serialize, de::DeserializeOwned};
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

pub struct Store<T> {
    path: PathBuf,
    value: Mutex<T>,
}

impl<T: Serialize + DeserializeOwned + Default + Clone> Store<T> {
    pub fn open(path: PathBuf) -> Store<T> {
        let value = match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|e| {
                crate::log!("{} okunamadı ({e}), varsayılanlarla devam", path.display());
                let _ = fs::copy(&path, path.with_extension("bozuk"));
                T::default()
            }),
            Err(_) => T::default(),
        };
        Store { path, value: Mutex::new(value) }
    }

    pub fn get(&self) -> T {
        self.lock().clone()
    }

    /// Kopyalamadan okumak için.
    pub fn with<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        f(&self.lock())
    }

    pub fn update<R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        let mut v = self.lock();
        let r = f(&mut v);
        self.save(&v);
        r
    }

    pub fn set(&self, value: T) {
        self.update(|v| *v = value);
    }

    /// Gelen nesnenin alanlarını ayarların üstüne yazar (`{"auto": true}` gibi kısmi güncelleme).
    pub fn patch(&self, patch: serde_json::Value) -> Result<T, String> {
        let mut v = self.lock();
        let mut now = serde_json::to_value(&*v).map_err(|e| e.to_string())?;
        merge(&mut now, patch);
        *v = crate::arg(now)?;
        self.save(&v);
        Ok(v.clone())
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, T> {
        self.value.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn save(&self, v: &T) {
        let write = || -> std::io::Result<()> {
            if let Some(dir) = self.path.parent() {
                fs::create_dir_all(dir)?;
            }
            let tmp = self.path.with_extension("yeni");
            fs::write(&tmp, serde_json::to_vec_pretty(v)?)?;
            fs::rename(&tmp, &self.path)
        };
        if let Err(e) = write() {
            crate::log!("{} yazılamadı: {e}", self.path.display());
        }
    }
}

/// Üst düzeydeki alanları değiştirir; iç içe nesneler bütün olarak yerine geçer.
fn merge(into: &mut serde_json::Value, patch: serde_json::Value) {
    if let (Some(a), serde_json::Value::Object(b)) = (into.as_object_mut(), patch) {
        a.extend(b);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Serialize, serde::Deserialize, Default, Clone, PartialEq, Debug)]
    #[serde(default)]
    struct S {
        a: u32,
        b: Vec<String>,
    }

    #[test]
    fn yazar_okur_yamalar() {
        let path = std::env::temp_dir().join("winloom-store-test").join("s.json");
        let _ = fs::remove_file(&path);
        let s: Store<S> = Store::open(path.clone());
        s.update(|v| v.a = 4);
        s.patch(serde_json::json!({ "b": ["x"] })).unwrap();
        assert!(s.patch(serde_json::json!({ "a": "metin" })).is_err());
        assert_eq!(Store::<S>::open(path.clone()).get(), S { a: 4, b: vec!["x".into()] });
        fs::write(&path, "{bozuk").unwrap();
        assert_eq!(Store::<S>::open(path.clone()).get(), S::default());
        assert!(path.with_extension("bozuk").exists());
    }
}
