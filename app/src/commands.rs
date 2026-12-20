//! Arayüzün çağırdığı komutlar. Hepsi arka plan iş parçacığında çalışır: beklemek arayüzü dondurmaz.

use serde_json::{Value, json};
use std::sync::Arc;
use tauri::{AppHandle, State};
use winloom_core::{Host, lang, log, t, win};

use crate::hub::Hub;
use crate::{main_window, registry, setup, tray};

type H<'a> = State<'a, Arc<Hub>>;

async fn off<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn boot(hub: H<'_>) -> Result<Value, String> {
    let hub = hub.inner().clone();
    off(move || Ok(hub.snapshot())).await
}

/// Ana pencere açılırken istenen sayfa.
#[tauri::command]
pub async fn first_page() -> Option<String> {
    main_window::take_page()
}

#[tauri::command]
pub async fn call(hub: H<'_>, id: String, method: String, args: Value) -> Result<Value, String> {
    let hub = hub.inner().clone();
    off(move || hub.call(&id, &method, args)).await
}

#[tauri::command]
pub async fn module_set(hub: H<'_>, id: String, on: bool) -> Result<(), String> {
    let hub = hub.inner().clone();
    off(move || hub.set(&id, on)).await
}

#[tauri::command]
pub async fn summaries(hub: H<'_>) -> Result<Value, String> {
    let hub = hub.inner().clone();
    off(move || Ok(Value::Object(hub.running().into_iter().map(|(id, m)| (id.to_string(), json!(m.summary()))).collect()))).await
}

/// Uygulama ayarlarının verilen alanlarını değiştirir.
#[tauri::command]
pub async fn prefs(hub: H<'_>, patch: Value) -> Result<(), String> {
    let hub = hub.inner().clone();
    off(move || {
        let has = |k: &str| patch.get(k).is_some();
        let (shortcuts, language, autostart) = (has("shortcuts"), has("language"), has("autostart"));
        // Yalnızca tema değiştiyse (kaydırıcı sürüklenirken) bütün durumu yeniden yollama.
        let quiet = patch.as_object().is_some_and(|o| o.keys().all(|k| k == "theme"));
        let now = hub.prefs.patch(patch)?;
        if language {
            lang::set_turkish(now.turkish());
            tray::refresh(&hub);
        }
        if autostart {
            setup::autostart(now.autostart)?;
        }
        if shortcuts {
            hub.bind_shortcuts();
        }
        if !quiet {
            hub.changed();
        }
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn backdrop(app: AppHandle, kind: String, dark: bool) {
    main_window::backdrop(&app, &kind, dark);
}

#[tauri::command]
pub async fn open(target: String) -> Result<(), String> {
    off(move || {
        // Arayüz yalnızca web adresi ya da var olan bir klasör/dosya açtırabilir.
        if target.starts_with("https://") || std::path::Path::new(&target).exists() { win::open(&target) } else { Err(target) }
    })
    .await
}

#[tauri::command]
pub async fn logs() -> Result<Vec<String>, String> {
    off(|| Ok(log::tail(400))).await
}

/// Bütün ayarlar tek dosyada: uygulamanın ve modüllerin JSON'ları.
#[tauri::command]
pub async fn backup(hub: H<'_>) -> Result<String, String> {
    let hub = hub.inner().clone();
    off(move || {
        let mut files = serde_json::Map::new();
        let mut add = |name: &str, path: std::path::PathBuf| {
            if let Some(v) = std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()) {
                files.insert(name.into(), v);
            }
        };
        add("app", hub.dir.join("app.json"));
        for d in registry::MODULES {
            add(d.id, hub.dir.join(d.id).join("settings.json"));
        }
        serde_json::to_string_pretty(&json!({ "winloom": env!("CARGO_PKG_VERSION"), "files": files })).map_err(|e| e.to_string())
    })
    .await
}

/// Yedeği geri yükler ve winloom'ı yeniden başlatır.
#[tauri::command]
pub async fn restore(hub: H<'_>, text: String) -> Result<(), String> {
    let hub = hub.inner().clone();
    off(move || {
        let bad = || t!("this is not a winloom backup", "bu bir winloom yedeği değil").to_string();
        let v: Value = serde_json::from_str(&text).map_err(|_| bad())?;
        let files = v["files"].as_object().filter(|_| v["winloom"].is_string()).ok_or_else(bad)?;
        hub.stop_all();
        for (name, body) in files {
            let path = match name.as_str() {
                "app" => hub.dir.join("app.json"),
                id if registry::find(id).is_some() => hub.dir.join(id).join("settings.json"),
                _ => continue,
            };
            let _ = std::fs::create_dir_all(path.parent().unwrap_or(&hub.dir));
            std::fs::write(path, serde_json::to_vec_pretty(body).unwrap_or_default()).map_err(|e| e.to_string())?;
        }
        hub.app.request_restart();
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn uninstall(hub: H<'_>) -> Result<(), String> {
    let hub = hub.inner().clone();
    off(move || uninstall_now(&hub)).await
}

pub fn uninstall_now(hub: &Arc<Hub>) -> Result<(), String> {
    hub.stop_all();
    let failed: Vec<String> = registry::MODULES.iter().filter_map(|d| (d.uninstall)(&hub.ctx(d.id)).err().map(|e| format!("{}: {e}", d.id))).collect();
    if !failed.is_empty() {
        hub.start_all();
        hub.changed();
        return Err(failed.join(" · "));
    }
    setup::remove(&hub.dir);
    hub.app.exit(0);
    Ok(())
}

/// Güncellemeye şimdi bakar; `download`: yeni sürüm varsa indirir.
#[tauri::command]
pub async fn update_check(hub: H<'_>, download: bool) -> Result<(), String> {
    let hub = hub.inner().clone();
    off(move || crate::update::check_now(&hub, download)).await
}

/// İndirilmiş güncellemeyi kurmak için yeniden başlar.
#[tauri::command]
pub async fn update_restart(hub: H<'_>) -> Result<(), String> {
    let hub = hub.inner().clone();
    off(move || crate::update::restart(&hub)).await
}
