//! soundboard modülü: sesler mikrofona karışır, istenirse sen de duyarsın.
//!
//!   board       modülün kendisi: sayfanın istekleri, kısayollar
//!   sounds      ses listesi ve ayarlar
//!   engine      player (dosyayı çözüp ortak belleğe yazar) + monitor (kulaklık) + bas-konuş
//!   decode      dosya çözme, süre, dalga çizimi
//!   clip        bilgisayarda çalan son saniyeler
//!   mic         mikrofonun durumu, efekti bağlama
//!   install     efekti Windows'a takma ve geri alma (yönetici), registry ile
//!   task        yeni mikrofona izin sormadan bağlanan görev
//!   probe       zincirin denenmesi
//!   myinstants  Myinstants'ta arama
//!
//! Sesi mikrofona karıştıran, Windows'un ses hizmetinde (audiodg) çalışan bir efekttir: crates/apo.
//! Onunla `bus` (ortak bellek) üzerinden konuşulur; build.rs DLL'i derler, `install` yerine koyar.

mod board;
#[path = "../../../apo/src/bus.rs"]
mod bus;
mod clip;
mod decode;
mod dialog;
mod engine;
mod install;
mod mic;
mod monitor;
mod myinstants;
mod player;
mod probe;
mod registry;
mod sounds;
mod task;

#[cfg(test)]
mod apo_test;

use winloom_core::{Ctx, Def, log};

pub static MODULE: Def = Def { id: "soundboard", create: board::Board::start, keys: &[("clip", "Ctrl+Alt+L")], uninstall, cli };

fn uninstall(_: &Ctx) -> Result<(), String> {
    mic::remove()
}

/// Yönetici izniyle çalışan adımlar (`winloom soundboard …`).
fn cli(args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("install") => {
            install::install().map_err(|e| e.to_string())?;
            // Görev olmazsa yalnızca yeni mikrofonda yeniden izin sorulur.
            task::register().unwrap_or_else(|e| log!("ses paneli: görev kaydedilemedi: {e}"));
        }
        // Görev çalıştırır.
        Some("attach") => install::attach_new().map_err(|e| e.to_string())?,
        Some("uninstall") => {
            task::delete();
            install::uninstall().map_err(|e| e.to_string())?;
        }
        _ => return Err("install | attach | uninstall".into()),
    }
    log!("ses paneli: {} tamam", args.join(" "));
    Ok(())
}
