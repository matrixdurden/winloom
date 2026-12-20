//! Mikrofonun durumu ve efekte bağlanması. Yeni bir mikrofon varsayılan olunca efekt ona da takılır:
//! kurulumun kaydettiği görevle, izin sormadan. Bağlamak ses hizmetini yeniden başlattığı için her
//! mikrofon bir kez ve en sık 30 saniyede bir denenir.

use serde::Serialize;
use std::time::{Duration, Instant};

use crate::bus::Bus;
use crate::{install, probe, task};
use winloom_core::{log, t, win};

const GAP: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Link {
    #[default]
    Missing,
    Detached,
    Attached,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Mic {
    pub link: Link,
    pub name: String,
    #[serde(skip)]
    pub guid: String,
    /// Efekt bu bilgisayarda kurulu ve bu sürümle aynı.
    pub installed: bool,
    pub current: bool,
    /// Bir uygulama mikrofonu şu an dinliyor.
    pub active: bool,
    /// Kuruluyor ya da kaldırılıyor.
    pub busy: bool,
}

impl Mic {
    pub fn read(bus: &Bus) -> Mic {
        let installed = install::present();
        let base = Mic { installed, current: installed && install::current(), active: installed && bus.since_beat() < 1.0, ..Default::default() };
        match install::default_mic() {
            None => base,
            Some(m) => Mic { link: if installed && install::attached(&m.guid) { Link::Attached } else { Link::Detached }, name: m.name, guid: m.guid, ..base },
        }
    }
}

/// Kendiliğinden bağlanma denemeleri.
#[derive(Default)]
pub struct Auto {
    tried: Vec<String>,
    last: Option<Instant>,
    /// Görev yok ya da eski: izin istemeden bağlanılamaz.
    blocked: bool,
}

impl Auto {
    /// Bu mikrofon şimdi denensin mi. `true` dönerse denenmiş sayılır.
    pub fn due(&mut self, m: &Mic) -> bool {
        let due = m.installed && !m.busy && m.link == Link::Detached && !self.blocked && !self.tried.contains(&m.guid) && self.last.is_none_or(|t| t.elapsed() >= GAP);
        if due {
            self.tried.push(m.guid.clone());
            self.last = Some(Instant::now());
        }
        due
    }

    pub fn block(&mut self) {
        self.blocked = true;
    }

    pub fn reset(&mut self) {
        *self = Auto::default();
    }
}

/// İzin sormayan görevle bağlanır; görev yoksa hata.
pub fn attach_quietly() -> Result<bool, String> {
    task::run()
}

/// Kullanıcı istedi: önce görev, olmazsa yönetici izniyle kurulum (o, görevi de kaydeder).
pub fn connect() -> Result<(), String> {
    match task::run() {
        Ok(true) => return Ok(()),
        Ok(false) => {}
        Err(e) => log!("ses paneli: görevle bağlanılamadı: {e}"),
    }
    win::elevate_self("soundboard install")
}

pub fn remove() -> Result<(), String> {
    if install::leftovers().is_empty() && !task::exists() {
        return Ok(());
    }
    win::elevate_self("soundboard uninstall")
}

/// Mikrofona kısa bir ton gönderip geri geldiğine bakar; gelmeyen yolların adlarını döndürür.
pub fn test(bus: &Bus) -> Result<Vec<&'static str>, String> {
    let m = install::default_mic().ok_or(t!("no microphone", "mikrofon yok"))?;
    Ok(probe::run(bus, &m.device).into_iter().filter(|r| !r.1).map(|r| r.0).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn her_mikrofon_bir_kez_denenir() {
        let mic = |guid: &str| Mic { link: Link::Detached, installed: true, guid: guid.into(), ..Default::default() };
        let mut a = Auto::default();
        assert!(!a.due(&Mic { installed: false, ..mic("x") }));
        assert!(!a.due(&Mic { link: Link::Attached, ..mic("x") }));
        assert!(a.due(&mic("x")));
        // Yarım dakika dolmadan başka mikrofon da denenmez.
        assert!(!a.due(&mic("y")));
        a.last = Instant::now().checked_sub(GAP);
        assert!(!a.due(&mic("x")));
        assert!(a.due(&mic("y")));
    }

    /// Bu bilgisayarda bakmak iz bırakmaz.
    #[test]
    fn durum_okunur() {
        println!("{:?} kalan: {:?}", Mic::read(crate::engine::private_bus()), install::leftovers());
    }
}
