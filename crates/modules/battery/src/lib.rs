//! Pil: dizüstünün üç vitesi (Prizde, Dışarıda, Hayatta kalma). Şarj takılıp çıkınca kendiliğinden vites
//! değiştirir, her vitesin dolu pille kaç saat gittiğini kullanıcının kendi kullanımından öğrenir.
//! Hiçbir uygulamayı kapatmaz ve hayatta kalmaya kendisi geçmez: söyler, karar kullanıcınındır.

mod apps;
mod power;
mod wmi;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use power::Overlay;
use winloom_core::module::Stopper;
use winloom_core::{Action, Ctx, Def, Module, Store, Summary, Text, Tone, arg, log, t, win};

pub static MODULE: Def = Def { id: "battery", create, uninstall, ..Def::BASE };

const PLUGGED: usize = 0;
const OUT: usize = 1;
const SURVIVAL: usize = 2;

/// Bir vitesin ayarları; `None` Windows'taki hâli.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Gear {
    overlay: Option<Overlay>,
    hz: Option<u32>,
    brightness: Option<u8>,
    cpu: Option<u32>,
    lid: Option<u32>,
}

/// Ekran kartı tercihi değiştirilen uygulama; `old` geri koymak için.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Gpu {
    exe: String,
    old: Option<String>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Config {
    gear: usize,
    gears: [Gear; 3],
    /// Şarj çıkınca Dışarıda, takılınca Prizde.
    auto: bool,
    /// Pildeyken bu yüzdede haber ver (0 kapalı).
    low: u8,
    /// Prizdeyken bu yüzdede haber ver (0 kapalı): pili hep dolu tutmak ömrünü kısaltır.
    high: u8,
    /// Pile geçince kapatılması iyi olan uygulamalar.
    heavy: Vec<String>,
    gpu: Vec<Gpu>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            gear: PLUGGED,
            gears: [
                Gear::default(),
                Gear { overlay: Some(Overlay::Balanced), lid: Some(2), ..Default::default() },
                Gear { overlay: Some(Overlay::Efficiency), hz: Some(60), brightness: Some(30), cpu: Some(40), lid: Some(2) },
            ],
            auto: true,
            low: 30,
            high: 0,
            heavy: Vec::new(),
            gpu: Vec::new(),
        }
    }
}

/// Windows'un winloom'dan önceki ayarları. Dosyada durur: çökme ya da elektrik kesintisinden sonra da geri konur.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Before {
    saved: bool,
    overlay_ac: Option<Overlay>,
    overlay_dc: Option<Overlay>,
    hz: Option<u32>,
    cpu: Option<u32>,
    lid: Option<u32>,
    /// Yalnızca ekran kısıldıysa dolu.
    brightness: Option<u8>,
}

/// Vites başına ölçüm: boşalan mWh, geçen dakika.
type Learned = [(f64, f64); 3];

/// Beş dakikada bir: gün dakikası değil, unix dakikası; yüzde; prizde mi.
type Sample = (u64, u8, bool);

struct Live {
    status: power::Status,
    pack: Option<wmi::Battery>,
    health: (Option<i64>, Option<i64>),
    rates: Vec<u32>,
    /// Son ölçüm (zaman, kalan mWh) ve son dakikaların tüketimi (zaman, mW).
    last: Option<(Instant, i64)>,
    drains: VecDeque<(Instant, f64)>,
    /// Elle seçilen vites: bir sonraki şarj olayına kadar kendiliğinden değişmez.
    manual: bool,
    told_low: bool,
    told_high: bool,
    heavy_now: Vec<String>,
    top: Vec<(String, f64)>,
    /// Vitesin istediği ekran hızına ne zamana kadar göz kulak olunacağı: oturum açılırken ekran sürücüsü
    /// isteği reddedebilir ya da hızı kendi varsayılanına çevirebilir.
    watch_hz: Option<(u32, Instant)>,
}

struct Battery {
    ctx: Ctx,
    config: Store<Config>,
    before: Store<Before>,
    learned: Store<Learned>,
    samples: Store<Vec<Sample>>,
    live: Mutex<Live>,
    stopper: Arc<Stopper>,
}

fn create(ctx: Ctx) -> Result<Arc<dyn Module>, String> {
    win::com();
    let status = power::status();
    if !status.battery {
        return Err(t!("This computer has no battery", "Bu bilgisayarda pil yok").into());
    }
    let m = Arc::new(Battery {
        config: ctx.store("config"),
        before: ctx.store("before"),
        learned: ctx.store("learned"),
        samples: ctx.store("samples"),
        live: Mutex::new(Live {
            status,
            pack: wmi::battery(),
            health: wmi::health(),
            rates: power::refresh_rates(),
            last: None,
            drains: VecDeque::new(),
            manual: false,
            told_low: false,
            told_high: false,
            heavy_now: Vec::new(),
            top: Vec::new(),
            watch_hz: None,
        }),
        stopper: Stopper::new(),
        ctx,
    });
    m.remember();
    let c = m.config.get();
    m.shift(if c.auto { auto_gear(status.ac) } else { c.gear }, false);
    let me = m.clone();
    std::thread::spawn(move || me.run());
    Ok(m)
}

fn uninstall(ctx: &Ctx) -> Result<(), String> {
    win::com();
    restore(&ctx.store("before"));
    for g in ctx.store::<Config>("config").get().gpu {
        apps::restore_gpu(&g.exe, g.old.as_deref());
    }
    Ok(())
}

fn auto_gear(ac: bool) -> usize {
    if ac { PLUGGED } else { OUT }
}

fn restore(store: &Store<Before>) {
    let b = store.get();
    if !b.saved {
        return;
    }
    if let Some(o) = if power::status().ac { b.overlay_ac } else { b.overlay_dc } {
        power::set_overlay(o);
    }
    b.hz.map(power::set_refresh);
    b.cpu.map(power::set_cpu);
    b.lid.map(power::set_lid);
    b.brightness.map(wmi::set_brightness);
    store.set(Before::default());
}

impl Battery {
    fn live(&self) -> MutexGuard<'_, Live> {
        self.live.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn push(&self) {
        self.ctx.push(self.state());
    }

    /// Windows'un ayarlarını bir kez saklar. Dosya zaten varsa (winloom çökmüş) eskisi geçerlidir.
    fn remember(&self) {
        if self.before.with(|b| b.saved) {
            return;
        }
        let o = power::overlay();
        let ac = power::status().ac;
        self.before.set(Before {
            saved: true,
            overlay_ac: o.filter(|_| ac),
            overlay_dc: o.filter(|_| !ac),
            hz: power::refresh(),
            cpu: power::cpu(),
            lid: power::lid(),
            brightness: None,
        });
    }

    /// Vitesi uygular; `tell` bildirim gösterir.
    fn shift(&self, gear: usize, tell: bool) {
        let g = self.config.update(|c| {
            c.gear = gear;
            c.gears[gear].clone()
        });
        let ac = self.live().status.ac;
        // Öbür güç kaynağının katmanı ancak ona geçince okunabilir.
        self.before.update(|b| {
            let slot = if ac { &mut b.overlay_ac } else { &mut b.overlay_dc };
            if slot.is_none() {
                *slot = power::overlay();
            }
        });
        let b = self.before.get();
        let mut bad = Vec::new();
        let mut apply = |what: &str, ok: bool| {
            if !ok {
                bad.push(what.to_string());
            }
        };
        if let Some(o) = g.overlay.or(if ac { b.overlay_ac } else { b.overlay_dc }) {
            apply("güç modu", power::set_overlay(o));
        }
        if let Some(v) = g.cpu.or(b.cpu) {
            apply("işlemci", power::set_cpu(v));
        }
        if let Some(v) = g.lid.or(b.lid) {
            apply("kapak", power::set_lid(v));
        }
        if let Some(hz) = g.hz.or(b.hz) {
            power::set_refresh(hz);
            self.live().watch_hz = Some((hz, Instant::now() + Duration::from_secs(90)));
        }
        match (g.brightness, b.brightness) {
            (Some(v), before) => {
                if before.is_none() {
                    self.before.update(|b| b.brightness = wmi::brightness());
                }
                apply("parlaklık", wmi::set_brightness(v));
            }
            (None, Some(v)) => {
                apply("parlaklık", wmi::set_brightness(v));
                self.before.update(|b| b.brightness = None);
            }
            _ => {}
        }
        let heavy = self.heavy_running(gear);
        {
            let mut l = self.live();
            l.last = None;
            l.drains.clear();
            l.heavy_now = heavy.clone();
        }
        log!("pil: vites {gear}{}", if bad.is_empty() { String::new() } else { format!(", ayarlanamadı: {}", bad.join(", ")) });
        if tell {
            let hint = if heavy.is_empty() { String::new() } else { format!("{}: {}", t!("Worth closing", "Kapatman iyi olur"), heavy.join(", ")) };
            self.ctx.host.notify(&format!("{}: {}", t!("Battery", "Pil"), name(gear)), &hint);
        }
        self.push();
    }

    fn heavy_running(&self, gear: usize) -> Vec<String> {
        let heavy = self.config.with(|c| c.heavy.clone());
        if gear == PLUGGED || heavy.is_empty() {
            return Vec::new();
        }
        let mut v: Vec<String> = win::processes().into_iter().map(|p| p.1).filter(|n| heavy.iter().any(|h| h.eq_ignore_ascii_case(n))).collect();
        v.sort_by_key(|n| n.to_lowercase());
        v.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        v.iter().map(|n| n.trim_end_matches(".exe").to_string()).collect()
    }

    fn run(&self) {
        win::com();
        let mut meter = apps::Meter::default();
        let mut minute = Instant::now();
        self.sample();
        while self.stopper.wait(Duration::from_secs(3)) {
            self.look();
            let visible = self.ctx.host.visible();
            if minute.elapsed() >= Duration::from_secs(60) {
                minute = Instant::now();
                self.measure();
                self.sample();
            } else if visible {
                let pack = wmi::battery();
                self.live().pack = pack;
            }
            if visible {
                let top = meter.top(6);
                self.live().top = top;
                self.push();
            } else {
                meter = apps::Meter::default();
            }
        }
    }

    /// Güç kaynağı ve yüzde değişimleri.
    fn look(&self) {
        let now = power::status();
        let old = std::mem::replace(&mut self.live().status, now);
        let c = self.config.get();
        if now.ac != old.ac {
            {
                let mut l = self.live();
                (l.manual, l.told_low, l.told_high, l.last) = (false, false, false, None);
            }
            if c.auto && c.gear != auto_gear(now.ac) {
                self.shift(auto_gear(now.ac), true);
            }
        }
        let low = !now.ac && c.low > 0 && now.percent <= c.low && c.gear != SURVIVAL;
        let high = now.ac && c.high > 0 && now.percent >= c.high;
        let (tell_low, tell_high) = {
            let mut l = self.live();
            (low && !std::mem::replace(&mut l.told_low, low), high && !std::mem::replace(&mut l.told_high, high))
        };
        let title = format!("{} {}", t!("Battery", "Pil"), percent(now.percent));
        if tell_low {
            self.ctx.host.notify(&title, t!("Switch to Survival to make it last longer.", "Daha uzun dayansın istersen Hayatta kalma'ya geç."));
        }
        if tell_high {
            self.ctx.host.notify(&title, t!("Unplugging now is kinder to the battery.", "Şimdi fişten çekmek pilin ömrü için iyi olur."));
        }
        let watch = self.live().watch_hz;
        if let Some((hz, until)) = watch {
            if Instant::now() > until {
                self.live().watch_hz = None;
            } else {
                power::set_refresh(hz);
            }
        }
    }

    /// Dakikada bir: bir dakikada ne kadar boşaldı.
    fn measure(&self) {
        let pack = wmi::battery();
        let gear = self.config.with(|c| c.gear);
        let heavy = self.heavy_running(gear);
        let mut l = self.live();
        l.pack = pack;
        l.heavy_now = heavy;
        let Some(b) = pack.filter(|b| !b.online) else {
            l.last = None;
            l.drains.clear();
            return;
        };
        let now = Instant::now();
        if let Some((then, mwh)) = l.last.replace((now, b.remaining_mwh)) {
            let min = now.duration_since(then).as_secs_f64() / 60.0;
            let used = (mwh - b.remaining_mwh) as f64;
            // Uykuda geçen aralıklar ölçüme girmez.
            if (0.75..=2.5).contains(&min) && used > 0.0 && used < 5000.0 {
                l.drains.push_back((now, used / min * 60.0));
                self.learned.update(|s| {
                    s[gear].0 += used;
                    s[gear].1 += min;
                });
            }
        }
        while l.drains.front().is_some_and(|d| now.duration_since(d.0) > Duration::from_secs(900)) {
            l.drains.pop_front();
        }
    }

    /// Geçmiş çizgisi: beş dakikada bir, iki gün.
    fn sample(&self) {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs() / 60;
        let s = power::status();
        if self.samples.with(|v| v.last().is_none_or(|x| now >= x.0 + 5)) {
            self.samples.update(|v| {
                v.push((now, s.percent, s.ac));
                v.retain(|x| x.0 + 2 * 1440 > now);
            });
        }
    }
}

fn percent(p: u8) -> String {
    t!(format!("{p}%"), format!("%{p}"))
}

fn name(gear: usize) -> &'static str {
    match gear {
        PLUGGED => t!("Plugged in", "Prizde"),
        OUT => t!("Out", "Dışarıda"),
        _ => t!("Survival", "Hayatta kalma"),
    }
}

/// Kalan süre (dakika). Windows son yüzde 7'de kendini kapatır, o dilim sayılmaz.
fn minutes_left(mwh: i64, full: i64, mw: f64) -> Option<u32> {
    let usable = mwh as f64 - full as f64 * 0.07;
    (mw > 0.0 && usable > 0.0).then(|| (usable / mw * 60.0) as u32)
}

/// Vitesin öğrenilmiş tüketimi (mW); on dakikadan az ölçümle yok.
fn learned_rate((mwh, min): (f64, f64)) -> Option<f64> {
    (min >= 10.0 && mwh > 0.0).then(|| mwh / min * 60.0)
}

impl Module for Battery {
    fn state(&self) -> Value {
        let c = self.config.get();
        let learned = self.learned.get();
        let l = self.live();
        let full = l.pack.map(|b| b.full_mwh).filter(|f| *f > 0);
        let drain = match l.drains.len() {
            0..3 => learned_rate(learned[c.gear]),
            n => Some(l.drains.iter().map(|d| d.1).sum::<f64>() / n as f64),
        };
        let left = l.pack.filter(|b| !b.online).and_then(|b| minutes_left(b.remaining_mwh, b.full_mwh, drain?));
        let to_full = l.pack.filter(|b| b.online && b.rate_mw > 500).map(|b| ((b.full_mwh - b.remaining_mwh).max(0) as f64 / b.rate_mw as f64 * 60.0) as u32);
        let hours: Vec<Option<u32>> = learned.iter().map(|s| minutes_left(full?, full?, learned_rate(*s)?)).collect();
        json!({
            "status": l.status,
            "watts": l.pack.map(|b| b.rate_mw as f64 / 1000.0),
            "left": left,
            "to_full": to_full,
            "full_minutes": hours,
            "health": { "full": full, "design": l.health.0, "cycles": l.health.1 },
            "rates": l.rates,
            "hz": power::refresh(),
            "heavy_now": l.heavy_now,
            "top": l.top,
            "config": c,
        })
    }

    fn call(&self, method: &str, args: Value) -> Result<Value, String> {
        match method {
            "gear" => {
                let g: usize = arg(args["gear"].clone())?;
                if g > SURVIVAL {
                    return Err("vites?".into());
                }
                self.live().manual = true;
                self.shift(g, false);
            }
            "config" => {
                let before = self.config.get();
                let now = self.config.patch(args)?;
                if now.gears[now.gear] != before.gears[now.gear] {
                    self.shift(now.gear, false);
                } else if now.heavy != before.heavy {
                    let heavy = self.heavy_running(now.gear);
                    self.live().heavy_now = heavy;
                }
            }
            "gpu" => {
                let exe: String = arg(args["exe"].clone())?;
                let have = self.config.with(|c| c.gpu.iter().find(|g| g.exe.eq_ignore_ascii_case(&exe)).cloned());
                match have {
                    Some(g) => {
                        apps::restore_gpu(&g.exe, g.old.as_deref());
                        self.config.update(|c| c.gpu.retain(|x| x.exe != g.exe));
                    }
                    None => {
                        let old = apps::use_integrated(&exe)?;
                        self.config.update(|c| c.gpu.push(Gpu { exe, old }));
                    }
                }
            }
            "forget" => self.learned.set(Learned::default()),
            "samples" => return Ok(json!(self.samples.get())),
            "apps" => {
                let mut v: Vec<(String, String)> = win::processes().into_iter().filter_map(|(pid, n)| Some((n, apps::path(pid)?))).filter(|(_, p)| !p.to_lowercase().starts_with(r"c:\windows")).collect();
                v.sort_by_key(|x| x.0.to_lowercase());
                v.dedup_by(|a, b| a.1.eq_ignore_ascii_case(&b.1));
                return Ok(json!(v));
            }
            _ => return Err(format!("{method}?")),
        }
        self.push();
        Ok(Value::Null)
    }

    fn stop(&self) {
        self.stopper.stop();
        win::com();
        restore(&self.before);
        for g in self.config.get().gpu {
            apps::restore_gpu(&g.exe, g.old.as_deref());
        }
    }

    fn summary(&self) -> Option<Summary> {
        let s = self.live().status;
        let gear = self.config.with(|c| c.gear);
        let tone = if s.ac { Tone::Good } else if s.percent <= 20 { Tone::Bad } else { Tone::Plain };
        Summary::new(percent(s.percent), name(gear), tone)
    }

    fn actions(&self) -> Vec<Action> {
        [
            (PLUGGED, Text { en: "Battery: Plugged in", tr: "Pil: Prizde" }),
            (OUT, Text { en: "Battery: Out", tr: "Pil: Dışarıda" }),
            (SURVIVAL, Text { en: "Battery: Survival", tr: "Pil: Hayatta kalma" }),
        ]
        .into_iter()
        .map(|(g, title)| Action { method: "gear", args: json!({ "gear": g }), title, tray: true })
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kalan_sure() {
        // 50 Wh pil, 10 W: son %7 sayılmaz.
        assert_eq!(minutes_left(50_000, 50_000, 10_000.0), Some(279));
        assert_eq!(minutes_left(3_000, 50_000, 10_000.0), None);
        assert_eq!(minutes_left(50_000, 50_000, 0.0), None);
        assert_eq!(learned_rate((1000.0, 5.0)), None);
        assert_eq!(learned_rate((1000.0, 10.0)), Some(6000.0));
    }

    #[test]
    fn okuma_calisir() {
        // Hiçbir şeyi değiştirmeden gerçek makineden okur.
        win::com();
        println!("{:?} {:?} {:?}", power::status(), wmi::battery(), wmi::health());
        println!("{:?} {:?} {:?} {:?} {:?}", power::overlay(), power::refresh(), power::refresh_rates(), power::lid(), power::cpu());
        println!("parlaklık {:?} {}", wmi::brightness(), winloom_core::time::Local::now().stamp());
    }
}
