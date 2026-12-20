//! Açık modüller ve modüllerin uygulamayla konuştuğu kapı (`Host`).

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, RwLock};

use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_notification::NotificationExt;
use winloom_core::{Ctx, Host, Module, Store, WindowSpec, hotkey, log, t};

use crate::prefs::Prefs;
use crate::{main_window, registry};

pub struct Hub {
    pub app: AppHandle,
    pub dir: PathBuf,
    pub prefs: Store<Prefs>,
    running: RwLock<BTreeMap<&'static str, Arc<dyn Module>>>,
    errors: Mutex<BTreeMap<&'static str, String>>,
    /// Kısayolların kayıt hataları, `prefs.shortcuts` sırasıyla.
    pub shortcut_errors: Mutex<Vec<Option<String>>>,
    me: OnceLock<std::sync::Weak<Hub>>,
}

impl Hub {
    pub fn new(app: AppHandle, dir: PathBuf, prefs: Store<Prefs>) -> Arc<Hub> {
        let hub = Arc::new(Hub {
            app,
            dir,
            prefs,
            running: RwLock::default(),
            errors: Mutex::default(),
            shortcut_errors: Mutex::default(),
            me: OnceLock::new(),
        });
        let _ = hub.me.set(Arc::downgrade(&hub));
        hub
    }

    fn arc(&self) -> Arc<Hub> {
        self.me.get().and_then(|w| w.upgrade()).expect("hub")
    }

    pub fn ctx(&self, id: &'static str) -> Ctx {
        Ctx { id, dir: self.dir.join(id), host: self.arc() }
    }

    pub fn module(&self, id: &str) -> Option<Arc<dyn Module>> {
        self.running.read().unwrap().get(id).cloned()
    }

    pub fn running(&self) -> Vec<(&'static str, Arc<dyn Module>)> {
        self.running.read().unwrap().iter().map(|(k, v)| (*k, v.clone())).collect()
    }

    /// Ayarlarda açık olan modülleri başlatır.
    pub fn start_all(&self) {
        for id in self.prefs.with(|p| p.on.clone()) {
            if let Some(def) = registry::find(&id) {
                self.start(def);
            }
        }
        self.bind_shortcuts();
    }

    fn start(&self, def: &'static winloom_core::Def) {
        let ctx = self.ctx(def.id);
        let _ = std::fs::create_dir_all(&ctx.dir);
        // Bir modülün çökmesi uygulamayı düşürmez.
        let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (def.create)(ctx)))
            .unwrap_or_else(|_| Err(t!("the module crashed while starting", "modül açılırken çöktü").into()));
        match made {
            Ok(m) => {
                self.errors.lock().unwrap().remove(def.id);
                let old = self.running.write().unwrap().insert(def.id, m);
                if let Some(old) = old {
                    old.stop();
                }
            }
            Err(e) => {
                log!("{} açılamadı: {e}", def.id);
                self.errors.lock().unwrap().insert(def.id, e);
            }
        }
    }

    pub fn set(&self, id: &str, on: bool) -> Result<(), String> {
        let def = registry::find(id).ok_or("modül yok")?;
        if on {
            if self.module(id).is_none() {
                self.start(def);
            }
            let error = self.errors.lock().unwrap().get(def.id).cloned();
            if let Some(e) = error {
                return Err(e);
            }
        } else {
            let gone = self.running.write().unwrap().remove(def.id);
            if let Some(m) = gone {
                m.stop();
            }
        }
        self.prefs.update(|p| {
            p.on.retain(|x| x != id);
            if on {
                p.on.push(id.into());
                if !p.shortcuts.iter().any(|s| s.module == id) {
                    p.shortcuts.extend(def.keys.iter().map(|(method, keys)| crate::prefs::Shortcut { module: id.into(), method: (*method).into(), args: json!({}), keys: (*keys).into() }));
                }
            }
        });
        self.bind_shortcuts();
        crate::tray::refresh(self);
        self.changed();
        Ok(())
    }

    pub fn stop_all(&self) {
        let all = std::mem::take(&mut *self.running.write().unwrap());
        for (_, m) in all {
            m.stop();
        }
    }

    pub fn bind_shortcuts(&self) {
        let keys = self.prefs.with(|p| p.shortcuts.clone());
        let list = keys
            .into_iter()
            .map(|s| {
                let hub = self.arc();
                let on = self.module(&s.module).is_some();
                let keys = if on { s.keys.clone() } else { String::new() };
                let f: hotkey::Callback = Arc::new(move || {
                    if let Err(e) = hub.call(&s.module, &s.method, s.args.clone()) {
                        hub.notify("winloom", &e);
                    }
                });
                (keys, f)
            })
            .collect();
        *self.shortcut_errors.lock().unwrap() = hotkey::set("app", list);
    }

    /// Arayüzün açılışta ve değişimlerde aldığı bütün.
    pub fn snapshot(&self) -> Value {
        let running: BTreeMap<_, _> = self.running().into_iter().collect();
        let errors = self.errors.lock().unwrap().clone();
        let modules: Vec<Value> = registry::MODULES
            .iter()
            .map(|d| {
                let m = running.get(d.id);
                json!({
                    "id": d.id,
                    "on": m.is_some(),
                    "error": errors.get(d.id),
                    "state": m.map(|m| m.state()),
                    "summary": m.and_then(|m| m.summary()),
                    "actions": m.map(|m| m.actions()).unwrap_or_default(),
                })
            })
            .collect();
        json!({
            "version": env!("CARGO_PKG_VERSION"),
            "turkish": winloom_core::lang::turkish(),
            "installed": crate::setup::installed_copy(),
            "dir": self.dir,
            "prefs": self.prefs.get(),
            "shortcut_errors": *self.shortcut_errors.lock().unwrap(),
            "modules": modules,
            "update": crate::update::json(),
        })
    }

    pub fn changed(&self) {
        let _ = self.app.emit("app", self.snapshot());
    }
}

impl Host for Hub {
    fn emit(&self, module: &str, event: &str, payload: Value) {
        let _ = self.app.emit("module", json!({ "id": module, "event": event, "payload": payload }));
    }

    fn open_window(&self, spec: WindowSpec) -> Result<isize, String> {
        use tauri::{PhysicalPosition, PhysicalSize};
        let window = match self.app.get_webview_window(&spec.label) {
            Some(w) => w,
            None => WebviewWindowBuilder::new(&self.app, &spec.label, WebviewUrl::App("index.html".into()))
                .initialization_script(format!("window.__VIEW__ = {}; window.__LABEL__ = {};", json!(spec.view), json!(spec.label)))
                .title("winloom")
                .decorations(false)
                .transparent(true)
                .shadow(false)
                .resizable(false)
                .skip_taskbar(true)
                .always_on_top(spec.topmost)
                .focusable(spec.focusable)
                .focused(spec.focusable && spec.visible)
                .visible(false)
                .build()
                .map_err(|e| e.to_string())?,
        };
        let e = |e: tauri::Error| e.to_string();
        window.set_position(PhysicalPosition::new(spec.x, spec.y)).map_err(e)?;
        window.set_size(PhysicalSize::new(spec.w, spec.h)).map_err(e)?;
        if spec.visible {
            window.show().map_err(e)?;
        }
        window.hwnd().map(|h| h.0 as isize).map_err(e)
    }

    fn close_window(&self, label: &str) {
        if let Some(w) = self.app.get_webview_window(label) {
            let _ = w.destroy();
        }
    }

    fn notify(&self, title: &str, body: &str) {
        if let Err(e) = self.app.notification().builder().title(title).body(body).show() {
            log!("bildirim: {e}");
        }
    }

    fn actions_changed(&self) {
        // Çağıran modülün kendi `state()`i de okunur: kilidi bıraksın diye ayrı iş parçacığında.
        let hub = self.arc();
        std::thread::spawn(move || {
            crate::tray::refresh(&hub);
            hub.changed();
        });
    }

    fn show(&self, page: Option<&str>) {
        if let Some(p) = page {
            main_window::go(&self.app, p);
        }
        main_window::show(&self.app);
    }

    fn visible(&self) -> bool {
        self.app.get_webview_window(main_window::LABEL).is_some_and(|w| w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false))
    }

    fn call(&self, module: &str, method: &str, args: Value) -> Result<Value, String> {
        let m = self.module(module).ok_or_else(|| format!("{module}: {}", t!("the module is off", "modül kapalı")))?;
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| m.call(method, args))).unwrap_or_else(|_| {
            log!("{module}.{method} çöktü");
            Err(t!("something broke; see the log", "bir şey bozuldu; ayrıntı günlükte").into())
        })
    }

    fn asset(&self, path: &std::path::Path) -> String {
        let _ = self.app.asset_protocol_scope().allow_file(path);
        format!("http://asset.localhost/{}", winloom_core::http::encode(&path.to_string_lossy()))
    }
}
