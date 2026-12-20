//! winloom.exe
//!
//!   winloom                     pencereyi açar (çalışıyorsa öne getirir)
//!   winloom --hidden            yalnızca tepside başlar (oturumla açılış)
//!   winloom --page <modül>      o sayfada açar
//!   winloom --quit              çalışan kopyayı kapatır
//!   winloom --uninstall         kaldırır
//!   winloom --wait-pid <n>      önceki kopya kapanınca açılır (güncelleme sonrası yeniden başlatma)
//!   winloom <modül> <komut>     modülün penceresiz işi (yönetici izniyle yapılanlar)
#![windows_subsystem = "windows"]

mod commands;
mod hub;
mod main_window;
mod prefs;
mod registry;
mod setup;
mod tray;
mod update;

use std::sync::Arc;
use tauri::Manager;
use winloom_core::{Host, Store, lang, log, t};

fn data_dir() -> std::path::PathBuf {
    // Denemeler gerçek ayarlara dokunmasın diye başka bir klasör verilebilir.
    std::env::var_os("WINLOOM_DATA")
        .map(Into::into)
        .unwrap_or_else(|| std::path::PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("winloom"))
}

fn page_of(args: &[String]) -> Option<String> {
    args.iter().position(|a| a == "--page").and_then(|i| args.get(i + 1)).cloned()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = data_dir();
    let _ = std::fs::create_dir_all(&dir);
    log::init(&dir);
    std::panic::set_hook(Box::new(|p| log!("ÇÖKME: {p}")));

    let prefs: Store<prefs::Prefs> = Store::open(dir.join("app.json"));
    lang::set_turkish(prefs.with(|p| p.turkish()));

    if let Some(def) = args.first().and_then(|a| registry::find(a)) {
        let r = (def.cli)(&args[1..]);
        if let Err(e) = &r {
            log!("{}: {e}", args.join(" "));
        }
        std::process::exit(r.is_err() as i32);
    }

    let has = |flag: &str| args.iter().any(|a| a == flag);
    // Yeniden başlatılan kopya öncekinin kapanmasını bekler; hazır güncelleme modüller açılmadan kurulur.
    update::wait_for(&args);
    if !has("--quit") && !has("--uninstall") && update::apply(&dir, &args) {
        return;
    }
    let (hidden, uninstall, quit) = (has("--hidden"), has("--uninstall"), has("--quit"));
    let page = page_of(&args);
    let updated = has("--updated");
    let mut builder = tauri::Builder::default();
    // Deneme kopyası (WINLOOM_DATA) kurulu winloom'un yanında çalışabilsin.
    if std::env::var_os("WINLOOM_DATA").is_none() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, _| {
            let has = |flag: &str| args.iter().any(|a| a == flag);
            if has("--quit") {
                app.exit(0);
            } else if has("--uninstall") {
                let hub = app.state::<Arc<hub::Hub>>().inner().clone();
                std::thread::spawn(move || uninstall_or_show(&hub));
            } else if !has("--hidden") {
                if let Some(p) = page_of(&args) {
                    main_window::go(app, &p);
                }
                main_window::show(app);
            }
        }));
    }
    let app = builder
        .plugin(tauri_plugin_notification::init())
        .invoke_handler(tauri::generate_handler![
            commands::boot,
            commands::first_page,
            commands::call,
            commands::module_set,
            commands::summaries,
            commands::prefs,
            commands::backdrop,
            commands::open,
            commands::logs,
            commands::backup,
            commands::restore,
            commands::uninstall,
            commands::update_check,
            commands::update_restart,
        ])
        .setup(move |app| {
            let hub = hub::Hub::new(app.handle().clone(), dir, prefs);
            app.manage(hub.clone());
            if quit {
                app.handle().exit(0);
                return Ok(());
            }
            log!("winloom {} açıldı", env!("CARGO_PKG_VERSION"));
            if uninstall {
                std::thread::spawn(move || uninstall_or_show(&hub));
                return Ok(());
            }
            tray::build(&hub)?;
            if let Some(p) = page {
                main_window::go(app.handle(), &p);
            }
            if !hidden {
                main_window::show(app.handle());
            }
            std::thread::spawn(move || {
                setup::register();
                // Kayıt, ayarla uyuşsun (taşınmış ya da elle silinmiş olabilir).
                if let Err(e) = setup::autostart(hub.prefs.with(|p| p.autostart)) {
                    log!("oturumla açılış: {e}");
                }
                hub.start_all();
                tray::refresh(&hub);
                hub.changed();
                if updated {
                    hub.notify(&format!("winloom {}", env!("CARGO_PKG_VERSION")), t!("Updated. What is new is on GitHub.", "Güncellendi. Yenilikler GitHub'da."));
                }
                update::start(&hub);
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("winloom başlatılamadı");
    app.run(|app, event| match event {
        // Pencere kapanınca uygulama tepside kalır; yalnızca açıkça çıkınca biter.
        tauri::RunEvent::ExitRequested { api, code: None, .. } => api.prevent_exit(),
        tauri::RunEvent::Exit => {
            if let Some(hub) = app.try_state::<Arc<hub::Hub>>() {
                hub.stop_all();
            }
        }
        _ => {}
    });
}

fn uninstall_or_show(hub: &Arc<hub::Hub>) {
    if let Err(e) = commands::uninstall_now(hub) {
        log!("kaldırılamadı: {e}");
        main_window::show(&hub.app);
    }
}
