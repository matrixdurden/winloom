//! Ana pencere. Kapatınca yok edilir (WebView belleği geri verilir), modüller çalışmayı sürdürür;
//! tepsiden ya da ikinci açılıştan yeniden kurulur.

use std::sync::{Arc, Mutex};
use tauri::window::{Effect, EffectsBuilder};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

use crate::hub::Hub;

pub const LABEL: &str = "main";

/// Pencere henüz yüklenirken istenen sayfa; arayüz hazır olunca alır.
static PAGE: Mutex<Option<String>> = Mutex::new(None);

pub fn show(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    let hub = app.state::<Arc<Hub>>().inner().clone();
    let (width, height) = hub.prefs.with(|p| p.size);
    let app = app.clone();
    // Pencere kurmak olay döngüsünü bekler; çağıran onun içindeyse kilitlenmesin.
    std::thread::spawn(move || {
        let built = WebviewWindowBuilder::new(&app, LABEL, WebviewUrl::App("index.html".into()))
            .title("winloom")
            .inner_size(width, height)
            .min_inner_size(760.0, 520.0)
            .center()
            .decorations(false)
            .transparent(true)
            .visible(false)
            .build();
        match built {
            Ok(w) => {
                let h = w.clone();
                w.on_window_event(move |e| {
                    if let WindowEvent::CloseRequested { .. } = e
                        && let (Ok(s), Ok(f), Ok(false)) = (h.inner_size(), h.scale_factor(), h.is_maximized())
                    {
                        let s = s.to_logical::<f64>(f);
                        hub.prefs.update(|p| p.size = (s.width, s.height));
                    }
                });
            }
            Err(e) => winloom_core::log!("ana pencere: {e}"),
        }
    });
}

pub fn go(app: &AppHandle, page: &str) {
    if app.get_webview_window(LABEL).is_some() {
        let _ = app.emit_to(LABEL, "page", page);
    } else {
        *PAGE.lock().unwrap() = Some(page.into());
    }
}

pub fn take_page() -> Option<String> {
    PAGE.lock().unwrap().take()
}

/// Pencerenin zemini: düz, mica ya da acrylic.
pub fn backdrop(app: &AppHandle, kind: &str, dark: bool) {
    let Some(w) = app.get_webview_window(LABEL) else { return };
    let _ = w.set_theme(Some(if dark { tauri::Theme::Dark } else { tauri::Theme::Light }));
    let effect = match kind {
        "mica" => Some(if dark { Effect::MicaDark } else { Effect::MicaLight }),
        "acrylic" => Some(Effect::Acrylic),
        _ => None,
    };
    let _ = w.set_effects(effect.map(|e| EffectsBuilder::new().effect(e).build()));
}
