//! Tıklayıcı: tetik tuşuna basılı tutunca (ya da bir kez basınca) bir eylemi seçilen hızda yineler.
//! Eylem bir tıklama, tekerlek, tuş ya da kaydedilmiş bir dizi olabilir. Tetikler birbirinden bağımsızdır.

mod input;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use windows::Win32::Media::{timeBeginPeriod, timeEndPeriod};
use winloom_core::hotkey::{self, Combo};
use winloom_core::module::Stopper;
use winloom_core::{Action, Ctx, Def, Module, Store, Summary, Text, Tone, arg, t};

pub static MODULE: Def = Def { id: "clicker", create, uninstall: |_| Ok(()), ..Def::BASE };

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Mode {
    #[default]
    Hold,
    Toggle,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    #[default]
    Click,
    Wheel,
    Key,
    Record,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
struct Trigger {
    id: u32,
    name: String,
    on: bool,
    /// Tetik; fare düğmesi de olur (`Mouse4`).
    key: String,
    mode: Mode,
    kind: Kind,
    button: input::Button,
    double: bool,
    /// Tekerlek yukarı.
    up: bool,
    /// Basılacak tuş (`Ctrl+A`).
    send: String,
    steps: Vec<input::Step>,
    /// Saniyede yineleme; kayıtta oynatma hızı (1 = kaydedildiği gibi).
    rate: f32,
    /// Aralıkların rastgele oynaması, 0..1.
    jitter: f32,
    /// Düğmenin basılı kaldığı süre (ms).
    press: u32,
    /// Bu kadar yinelemeden sonra durur; 0 sınırsız.
    limit: u32,
    /// İmlecin yerine sabit bir nokta.
    place: Option<(i32, i32)>,
    /// Yalnızca bu program öndeyken (`oyun.exe`).
    app: String,
}

impl Default for Trigger {
    fn default() -> Self {
        Trigger {
            id: 1,
            name: String::new(),
            on: true,
            key: "F6".into(),
            mode: Mode::Hold,
            kind: Kind::Click,
            button: input::Button::Left,
            double: false,
            up: false,
            send: String::new(),
            steps: Vec::new(),
            rate: 10.0,
            jitter: 0.0,
            press: 0,
            limit: 0,
            place: None,
            app: String::new(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Config {
    on: bool,
    triggers: Vec<Trigger>,
}

impl Default for Config {
    fn default() -> Self {
        Config { on: true, triggers: vec![Trigger::default()] }
    }
}

struct Run {
    stop: Arc<AtomicBool>,
    count: Arc<AtomicU32>,
}

struct Clicker {
    ctx: Ctx,
    me: Weak<Clicker>,
    config: Store<Config>,
    /// Tetiğin kimliği → kısayol hatası.
    errors: Mutex<BTreeMap<u32, String>>,
    runs: Mutex<BTreeMap<u32, Run>>,
    recording: AtomicBool,
    /// Fare düğmesi tetiklerini izleyen döngü.
    mouse: Mutex<Option<Arc<Stopper>>>,
}

fn create(ctx: Ctx) -> Result<Arc<dyn Module>, String> {
    let m = Arc::new_cyclic(|me| Clicker {
        config: ctx.store("config"),
        ctx,
        me: me.clone(),
        errors: Mutex::default(),
        runs: Mutex::default(),
        recording: AtomicBool::new(false),
        mouse: Mutex::new(None),
    });
    m.bind();
    Ok(m)
}

impl Clicker {
    fn push(&self) {
        self.ctx.push(self.state());
    }

    fn bind(&self) {
        let c = self.config.get();
        let live: Vec<Trigger> = c.triggers.into_iter().filter(|x| c.on && x.on && !x.key.is_empty()).collect();
        let mut errors = BTreeMap::new();
        let (mice, keys): (Vec<_>, Vec<_>) = live.into_iter().partition(|x| x.key.contains("Mouse"));
        let list = keys
            .iter()
            .map(|x| {
                let (me, id) = (self.me.clone(), x.id);
                let f: hotkey::Callback = Arc::new(move || {
                    if let Some(m) = me.upgrade() {
                        m.fire(id);
                    }
                });
                (x.key.clone(), f)
            })
            .collect();
        for (x, e) in keys.iter().zip(hotkey::set("clicker", list)) {
            if let Some(e) = e {
                errors.insert(x.id, e);
            }
        }
        *self.errors.lock().unwrap() = errors;
        self.watch_mouse(mice);
    }

    /// Windows fare düğmesini kısayol yapmaz: düğmeler saniyede 100 kez yoklanır, yalnızca böyle tetik varken.
    fn watch_mouse(&self, mice: Vec<Trigger>) {
        let mut slot = self.mouse.lock().unwrap();
        if let Some(old) = slot.take() {
            old.stop();
        }
        if mice.is_empty() {
            return;
        }
        let stopper = Stopper::new();
        *slot = Some(stopper.clone());
        let me = self.me.clone();
        std::thread::spawn(move || {
            let mut combos: Vec<(u32, Combo, bool)> = mice.iter().filter_map(|x| Some((x.id, Combo::parse(&x.key)?, true))).collect();
            while stopper.wait(Duration::from_millis(10)) {
                for (id, c, was) in &mut combos {
                    let now = input::held(*c);
                    if now && !*was {
                        let Some(m) = me.upgrade() else { return };
                        m.fire(*id);
                    }
                    *was = now;
                }
            }
        });
    }

    /// Tetiğe basıldı: sürüyorsa durdurur, değilse başlatır.
    fn fire(&self, id: u32) {
        if self.recording.load(Relaxed) {
            return;
        }
        let Some(x) = self.config.with(|c| c.triggers.iter().find(|x| x.id == id).cloned()) else { return };
        if let Some(r) = self.runs.lock().unwrap().get(&id) {
            r.stop.store(true, Relaxed);
            return;
        }
        if !x.app.is_empty() && !input::front_app().eq_ignore_ascii_case(&x.app) {
            return;
        }
        let run = Run { stop: Arc::default(), count: Arc::default() };
        let (stop, count) = (run.stop.clone(), run.count.clone());
        self.runs.lock().unwrap().insert(id, run);
        self.push();
        let me = self.me.clone();
        std::thread::spawn(move || {
            let sent = repeat(&x, &stop, &count);
            let Some(m) = me.upgrade() else { return };
            m.runs.lock().unwrap().remove(&id);
            if !sent {
                // Yönetici olarak çalışan pencereye sıradan bir program girdi gönderemez.
                let e = t!("Windows did not let the input through: the window in front may be running as administrator", "Windows girdiyi geçirmedi: öndeki pencere yönetici olarak çalışıyor olabilir");
                m.errors.lock().unwrap().insert(id, e.into());
            }
            m.push();
        });
    }

    fn stop_all(&self) {
        for r in self.runs.lock().unwrap().values() {
            r.stop.store(true, Relaxed);
        }
    }
}

/// Eylemi tetik bırakılana, sayı dolana ya da durdurulana kadar yineler. Girdi gönderilemezse `false`.
fn repeat(x: &Trigger, stop: &AtomicBool, count: &AtomicU32) -> bool {
    let trigger = Combo::parse(&x.key).filter(|_| x.mode == Mode::Hold);
    // Uygulama adına her turda bakmak pahalı; yarım saniyede bir yeter.
    let looked = std::cell::Cell::new(Instant::now());
    let over = || {
        if stop.load(Relaxed) || trigger.is_some_and(|k| !input::held(k)) {
            return true;
        }
        if !x.app.is_empty() && looked.get().elapsed() > Duration::from_millis(500) {
            looked.set(Instant::now());
            return !input::front_app().eq_ignore_ascii_case(&x.app);
        }
        false
    };
    // Windows'un uykusu 15 ms'ye kadar kabadır: sürerken 1 ms'ye iner. Bekleme hedefe göredir, gecikmeler birikmez.
    let until = |when: Instant| {
        while !over() {
            let left = when.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return true;
            }
            if left > Duration::from_millis(2) {
                std::thread::sleep((left - Duration::from_millis(1)).min(Duration::from_millis(10)));
            } else {
                std::thread::yield_now();
            }
        }
        false
    };
    unsafe { timeBeginPeriod(1) };
    let home = input::cursor();
    let mut random = Random(Instant::now().elapsed().as_nanos() as u64 ^ x as *const _ as u64 | 1);
    let period = Duration::from_secs_f32(1.0 / x.rate.clamp(0.02, 200.0));
    let mut next = Instant::now();
    let mut sent = true;
    while !over() {
        sent = match x.kind {
            Kind::Record => play(&x.steps, x.rate.clamp(0.1, 20.0), &until),
            _ => once(x, &until),
        };
        let n = count.fetch_add(1, Relaxed) + 1;
        if !sent || (x.limit > 0 && n >= x.limit) {
            break;
        }
        if x.kind == Kind::Record {
            next = Instant::now() + Duration::from_millis(20);
        } else {
            let shift = 1.0 + x.jitter.clamp(0.0, 0.9) * (random.next() * 2.0 - 1.0);
            next = (next + period.mul_f32(shift)).max(Instant::now());
        }
        if !until(next) {
            break;
        }
    }
    if x.place.is_some() || x.kind == Kind::Record {
        input::move_to(home.0, home.1);
    }
    unsafe { timeEndPeriod(1) };
    sent
}

fn once(x: &Trigger, until: &dyn Fn(Instant) -> bool) -> bool {
    if let Some((px, py)) = x.place {
        input::move_to(px, py);
    }
    let (down, up) = match x.kind {
        Kind::Wheel => return input::send(&[input::wheel(if x.up { 120 } else { -120 })]),
        Kind::Click => (vec![input::click(x.button, true)], vec![input::click(x.button, false)]),
        _ => match Combo::parse(&x.send) {
            Some(c) => (input::combo(c, true), input::combo(c, false)),
            None => return false,
        },
    };
    let press = || {
        let ok = input::send(&down);
        if x.press > 0 {
            until(Instant::now() + Duration::from_millis(x.press.min(5000) as u64));
        }
        // Basış gitmese de bırakış gönderilir: düğme asılı kalmasın.
        input::send(&up) && ok
    };
    press() && (!x.double || press())
}

fn play(steps: &[input::Step], speed: f32, until: &dyn Fn(Instant) -> bool) -> bool {
    let mut at = Instant::now();
    for (i, s) in steps.iter().enumerate() {
        at += Duration::from_secs_f32(s.wait as f32 / 1000.0 / speed);
        if !until(at) || !input::step(&s.what) {
            input::release(&steps[..i]);
            return true;
        }
    }
    !steps.is_empty()
}

/// xorshift: aralık oynatmaya yeter.
struct Random(u64);

impl Random {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// Kendini tetikleyen ya da hiçbir şey yapmayacak ayar saklanmaz.
fn check(x: &Trigger) -> Result<(), String> {
    if !x.key.is_empty() && Combo::parse(&x.key).is_none() {
        return Err(t!("The trigger is not a key winloom knows", "Tetik, winloom'un bildiği bir tuş değil").into());
    }
    let own = match x.kind {
        Kind::Key => !x.send.is_empty() && x.send == x.key,
        Kind::Click => x.key == ["MouseLeft", "MouseRight", "MouseMiddle"][x.button as usize],
        _ => false,
    };
    if own {
        return Err(t!("The trigger and what it presses cannot be the same", "Tetik ile bastığı şey aynı olamaz").into());
    }
    Ok(())
}

impl Module for Clicker {
    fn state(&self) -> Value {
        let running: BTreeMap<u32, u32> = self.runs.lock().unwrap().iter().map(|(id, r)| (*id, r.count.load(Relaxed))).collect();
        json!({
            "config": self.config.get(),
            "errors": *self.errors.lock().unwrap(),
            "running": running,
            "recording": self.recording.load(Relaxed),
        })
    }

    fn call(&self, method: &str, args: Value) -> Result<Value, String> {
        match method {
            "on" => {
                let on = args["on"].as_bool().unwrap_or(!self.config.with(|c| c.on));
                self.config.update(|c| c.on = on);
                self.stop_all();
                self.bind();
            }
            "save" => {
                let mut x: Trigger = arg(args)?;
                check(&x)?;
                self.config.update(|c| match c.triggers.iter_mut().find(|y| y.id == x.id) {
                    Some(y) => *y = x,
                    None => {
                        x.id = c.triggers.iter().map(|y| y.id).max().unwrap_or(0) + 1;
                        c.triggers.push(x);
                    }
                });
                self.stop_all();
                self.bind();
            }
            "remove" => {
                self.config.update(|c| c.triggers.retain(|x| json!(x.id) != args["id"]));
                self.stop_all();
                self.bind();
            }
            "stop" => self.stop_all(),
            // İkisi de kullanıcının yapmasını bekler ve sonucu sayfaya verir; saklamak sayfanın işi.
            "record" | "pick" => {
                if self.recording.swap(true, Relaxed) {
                    return Ok(Value::Null);
                }
                self.push();
                let r = if method == "record" { json!(input::record()) } else { json!(input::pick()) };
                self.recording.store(false, Relaxed);
                self.push();
                return Ok(r);
            }
            "apps" => {
                let mut names: Vec<String> = winloom_core::win::processes().into_iter().map(|p| p.1).collect();
                names.sort_by_key(|n| n.to_lowercase());
                names.dedup();
                return Ok(json!(names));
            }
            _ => return Err(format!("{method}?")),
        }
        self.push();
        Ok(Value::Null)
    }

    fn stop(&self) {
        self.stop_all();
        hotkey::clear("clicker");
        self.watch_mouse(Vec::new());
    }

    fn summary(&self) -> Option<Summary> {
        let c = self.config.get();
        let keys: Vec<String> = c.triggers.iter().filter(|x| x.on).map(|x| x.key.clone()).collect();
        if !self.runs.lock().unwrap().is_empty() {
            Summary::new(t!("Clicking", "Tıklıyor"), keys.join(", "), Tone::Good)
        } else if c.on && !keys.is_empty() {
            Summary::new(t!("Ready", "Hazır"), keys.join(", "), Tone::Plain)
        } else {
            Summary::new(t!("Off", "Kapalı"), "", Tone::Plain)
        }
    }

    fn actions(&self) -> Vec<Action> {
        vec![
            Action { method: "on", args: json!({}), title: Text { en: "Clicker: turn on or off", tr: "Tıklayıcı: aç ya da kapat" }, tray: false },
            Action { method: "stop", args: json!({}), title: Text { en: "Clicker: stop everything", tr: "Tıklayıcı: hepsini durdur" }, tray: false },
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kendini_tetikleyen_saklanmaz() {
        let x = Trigger { kind: Kind::Key, key: "F6".into(), send: "F6".into(), ..Default::default() };
        assert!(check(&x).is_err());
        assert!(check(&Trigger { send: "F7".into(), ..x.clone() }).is_ok());
        assert!(check(&Trigger { key: "MouseMiddle".into(), button: input::Button::Middle, ..Default::default() }).is_err());
        assert!(check(&Trigger { key: "Yok+A".into(), ..Default::default() }).is_err());
    }

    #[test]
    fn rastgele_aralikta() {
        let mut r = Random(42);
        assert!((0..1000).all(|_| (0.0..1.0).contains(&r.next())));
    }
}
