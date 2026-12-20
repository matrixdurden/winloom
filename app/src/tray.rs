//! Tepsi: sol tık pencereyi açar, sağ tık modüllerin tek dokunuşluk işlerini gösterir.

use std::sync::Arc;
use tauri::menu::{Menu, MenuBuilder, MenuItemBuilder, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};
use winloom_core::{Host, t};

use crate::hub::Hub;
use crate::main_window;

const ID: &str = "winloom";

fn menu(hub: &Hub) -> tauri::Result<Menu<Wry>> {
    let app = &hub.app;
    let mut b = MenuBuilder::new(app).item(&MenuItemBuilder::with_id("open", t!("Open winloom", "winloom'ı aç")).build(app)?);
    for (id, m) in hub.running() {
        let list: Vec<_> = m.actions().into_iter().enumerate().filter(|(_, a)| a.tray).collect();
        if !list.is_empty() {
            b = b.item(&PredefinedMenuItem::separator(app)?);
        }
        for (i, a) in list {
            b = b.item(&MenuItemBuilder::with_id(format!("act/{id}/{i}"), a.title.get()).build(app)?);
        }
    }
    b.item(&PredefinedMenuItem::separator(app)?).item(&MenuItemBuilder::with_id("quit", t!("Quit", "Çık")).build(app)?).build()
}

pub fn build(hub: &Arc<Hub>) -> tauri::Result<()> {
    let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/32.png"))?;
    TrayIconBuilder::with_id(ID)
        .icon(icon)
        .tooltip("winloom")
        .menu(&menu(hub)?)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                main_window::show(tray.app_handle());
            }
        })
        .on_menu_event(|app, e| pick(app, e.id().as_ref()))
        .build(&hub.app)?;
    Ok(())
}

pub fn refresh(hub: &Hub) {
    if let Some(tray) = hub.app.tray_by_id(ID)
        && let Ok(m) = menu(hub)
    {
        let _ = tray.set_menu(Some(m));
    }
}

fn pick(app: &AppHandle, id: &str) {
    match id {
        "open" => main_window::show(app),
        "quit" => app.exit(0),
        _ => {
            let mut parts = id.splitn(3, '/').skip(1);
            let (Some(module), Some(i)) = (parts.next(), parts.next().and_then(|i| i.parse::<usize>().ok())) else { return };
            let hub = app.state::<Arc<Hub>>().inner().clone();
            let module = module.to_string();
            std::thread::spawn(move || {
                let Some(a) = hub.module(&module).and_then(|m| m.actions().into_iter().nth(i)) else { return };
                if let Err(e) = hub.call(&module, a.method, a.args) {
                    hub.notify("winloom", &e);
                }
            });
        }
    }
}
