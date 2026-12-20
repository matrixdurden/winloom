//! lights modülü: Bluetooth LED ışıklar. Renk, sahneler, ışığın kendi efektleri, müzikle ve ekranla yanma,
//! haftalık zamanlama.
//!
//!   link       bir ışıkla bağlantı          model, starlight   protokol
//!   look       görünüş ve sahneler          plan               hangi kural ne zaman (saf hesap)
//!   music      müzikle yanma (beat: vuruş bulma)               screen   ekranın rengini izleme

mod beat;
mod link;
mod look;
mod model;
mod music;
mod plan;
mod screen;
mod starlight;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant};

use link::{Link, State};
use look::{Look, READY, Rgb, Scene, keep};
use model::Cmd;
use plan::{Act, Rule, When};
use winloom_core::module::Stopper;
use winloom_core::{Action, Ctx, Def, Module, Store, Summary, Text, Tone, arg, log, place, t, time, win};

pub static MODULE: Def = Def { id: "lights", create: |ctx| Ok(Lights::start(ctx)), ..Def::BASE };

/// Komutun gittiği yer: açık ışıkların hepsi. Parlaklık, ışığın kendi parlaklığının oranıdır.
pub type Sink = Arc<dyn Fn(Cmd) + Send + Sync>;

/// Bu kadar dakika önce kaçırılmış kural (bilgisayar uykudaydı) uyanınca yine de çalışır.
const CATCH_UP: i64 = 15;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Mode {
    #[default]
    Plain,
    Music,
    Screen,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Light {
    address: u64,
    name: String,
    model: String,
    #[serde(default)]
    look: Look,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    lights: Vec<Light>,
    /// winloom açılınca bağlan.
    auto: bool,
    /// Işık bağlanınca ya da elektriği gidip gelince buradaki hâline getir.
    restore: bool,
    lock_off: bool,
    exit_off: bool,
    mode: Mode,
    music: music::Config,
    screen: screen::Config,
    scenes: Vec<Scene>,
    colors: Vec<Rgb>,
    /// Yıldızlı efektler.
    stars: Vec<u16>,
    plan: bool,
    rules: Vec<Rule>,
    /// "41.0, 28.9"; boşsa IP'den bulunur. Yalnızca güneşe bağlı kural varken gerekir.
    place: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            lights: Vec::new(),
            auto: true,
            restore: false,
            lock_off: false,
            exit_off: false,
            mode: Mode::Plain,
            music: music::Config::default(),
            screen: screen::Config::default(),
            scenes: Vec::new(),
            colors: Vec::new(),
            stars: Vec::new(),
            plan: true,
            rules: Vec::new(),
            place: String::new(),
        }
    }
}

struct Fade {
    start: Instant,
    len: Duration,
    /// Yanıyor mu, sönüyor mu.
    up: bool,
}

#[derive(Default)]
struct Live {
    music: Option<music::Music>,
    screen: Option<screen::Follow>,
    fade: Option<Fade>,
    scanning: bool,
    place: Option<(f64, f64)>,
    /// Müziğin ya da ekranın istediği son parlaklık oranı.
    level: f32,
    /// Bilgisayar kilitli olduğu için söndürüldü.
    away: bool,
}

struct Lights {
    ctx: Ctx,
    settings: Store<Settings>,
    links: Mutex<Vec<(u64, Arc<Link>)>>,
    live: Mutex<Live>,
    stop: Arc<Stopper>,
    quit: AtomicBool,
    me: Weak<Lights>,
}

impl Lights {
    fn start(ctx: Ctx) -> Arc<dyn Module> {
        let l = Arc::new_cyclic(|me| Lights {
            settings: ctx.store("settings"),
            links: Mutex::default(),
            live: Mutex::default(),
            stop: Stopper::new(),
            quit: AtomicBool::new(false),
            me: me.clone(),
            ctx,
        });
        let s = l.settings.get();
        for x in &s.lights {
            l.open(x, s.auto);
        }
        l.run_mode();
        let me = l.clone();
        std::thread::spawn(move || me.run());
        l
    }

    fn live(&self) -> MutexGuard<'_, Live> {
        self.live.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn push(&self) {
        self.ctx.push(self.state());
    }

    fn open(&self, x: &Light, connect: bool) {
        let (me, address) = (self.me.clone(), x.address);
        let notify = Arc::new(move |e: link::Event| {
            let Some(l) = me.upgrade() else { return };
            if matches!(e, link::Event::Back) && l.settings.with(|s| s.restore) {
                l.send(Some(address), |x| x.look.cmds());
            }
            l.push();
        });
        let link = Arc::new(Link::start(address, model::by_id(&x.model), notify));
        if connect {
            link.connect();
        }
        self.links.lock().unwrap().push((address, link));
    }

    fn links(&self, only: Option<u64>) -> Vec<(u64, Arc<Link>)> {
        self.links.lock().unwrap().iter().filter(|(a, _)| only.is_none_or(|o| o == *a)).cloned().collect()
    }

    fn send(&self, only: Option<u64>, cmds: impl Fn(&Light) -> Vec<Cmd>) {
        let lights = self.settings.with(|s| s.lights.clone());
        for (a, link) in self.links(only) {
            for c in lights.iter().find(|x| x.address == a).map(&cmds).unwrap_or_default() {
                link.send(c);
            }
        }
    }

    // --- Görünüş ---

    /// Görünüşü değiştirir ve yalnızca değişeni gönderir. Renk ya da efekt seçmek müziği ve ekranı izlemeyi bırakır.
    fn change(&self, only: Option<u64>, f: impl Fn(&mut Look)) {
        let before = self.settings.with(|s| s.lights.clone());
        if before.is_empty() {
            return;
        }
        self.live().fade = None;
        self.settings.update(|s| {
            for x in s.lights.iter_mut().filter(|x| only.is_none_or(|o| o == x.address)) {
                f(&mut x.look);
                x.look.brightness = x.look.brightness.clamp(0.01, 1.0);
            }
        });
        let after = self.settings.get();
        let painted = after.lights.iter().zip(&before).any(|(a, b)| (a.look.color, a.look.effect) != (b.look.color, b.look.effect));
        if after.mode != Mode::Plain && painted {
            self.set_mode(Mode::Plain);
        } else if after.mode == Mode::Plain {
            self.send(only, |x| before.iter().find(|b| b.address == x.address).map_or_else(Vec::new, |b| x.look.diff(&b.look)));
        } else {
            // Renk müziğin ya da ekranın; yalnızca aç/kapa ve parlaklık işler.
            let level = self.live().level;
            self.send(only, |x| if x.look.on { vec![Cmd::Power(true), Cmd::Brightness(x.look.brightness * level)] } else { vec![Cmd::Power(false)] });
        }
    }

    fn any_on(&self) -> bool {
        self.settings.with(|s| s.lights.iter().any(|x| x.look.on))
    }

    fn scene(&self, id: &str) -> Result<Look, String> {
        READY
            .iter()
            .find(|s| s.0 == id)
            .map(|s| s.2)
            .or_else(|| self.settings.with(|s| s.scenes.iter().find(|x| x.id == id).map(|x| x.look)))
            .ok_or_else(|| t!("that scene is gone", "o sahne artık yok").into())
    }

    fn set_mode(&self, mode: Mode) {
        self.settings.update(|s| {
            s.mode = mode;
            if mode != Mode::Plain {
                s.lights.iter_mut().for_each(|x| x.look.on = true);
            }
        });
        self.live().fade = None;
        self.run_mode();
        self.send(None, |x| if mode == Mode::Plain { x.look.cmds() } else { vec![Cmd::Power(true)] });
    }

    /// Seçili kipin iş parçacığını başlatır, ötekini durdurur.
    fn run_mode(&self) {
        let s = self.settings.get();
        let mut l = self.live();
        l.level = 1.0;
        let old = (l.music.take(), l.screen.take());
        drop(l);
        // Durmaları beklenirken kilit tutulmaz: onlar da `sink`te aynı kilidi alıyor.
        drop(old);
        let me = self.me.clone();
        let sink: Sink = Arc::new(move |c| {
            let Some(l) = me.upgrade() else { return };
            if let Cmd::Brightness(v) = c {
                l.live().level = v;
            }
            if !l.live().away {
                l.send(None, |x| match c {
                    _ if !x.look.on => Vec::new(),
                    Cmd::Brightness(v) => vec![Cmd::Brightness(v * x.look.brightness)],
                    c => vec![c],
                });
            }
        });
        let ctx = self.ctx.clone();
        let show = move |event: &str, v: Value| {
            if ctx.host.visible() {
                ctx.emit(event, v);
            }
        };
        match s.mode {
            Mode::Plain => {}
            Mode::Music => {
                let tell = Arc::new(move |e| match e {
                    music::Event::Hit(kind) => show("hit", json!(kind)),
                    music::Event::Meter(m) => show("meter", json!(m)),
                });
                let m = music::Music::start(sink, s.music, tell);
                self.live().music = Some(m);
            }
            Mode::Screen => {
                let f = screen::Follow::start(sink, s.screen, move |c| show("screen", json!(c)));
                self.live().screen = Some(f);
            }
        }
    }

    /// Açarken yavaşça yakar, kapatırken yavaşça söndürür.
    fn fade(&self, up: bool, minutes: u32) {
        if up {
            self.send(None, |x| {
                let mut v = Look { on: true, brightness: 0.01, ..x.look }.cmds();
                v.retain(|c| *c != Cmd::Power(false));
                v
            });
            self.settings.update(|s| s.lights.iter_mut().for_each(|x| x.look.on = true));
        }
        self.live().fade = Some(Fade { start: Instant::now(), len: Duration::from_secs(minutes.max(1) as u64 * 60), up });
        self.stop.wake();
    }

    fn step_fade(&self) {
        let (p, up) = match &self.live().fade {
            Some(f) => ((f.start.elapsed().as_secs_f32() / f.len.as_secs_f32()).min(1.0), f.up),
            None => return,
        };
        if p >= 1.0 {
            self.live().fade = None;
            if !up {
                if self.settings.with(|s| s.mode) != Mode::Plain {
                    self.set_mode(Mode::Plain);
                }
                self.change(None, |l| l.on = false);
            }
            self.push();
        } else if self.settings.with(|s| s.mode) == Mode::Plain {
            // Göz karanlıkta küçük farkı görür: kare eğri sönmeyi düz gösterir.
            let k = if up { p * p } else { (1.0 - p) * (1.0 - p) };
            self.send(None, |x| if x.look.on { vec![Cmd::Brightness((x.look.brightness * k).max(0.01))] } else { Vec::new() });
        }
    }

    // --- Zamanlama ---

    fn run(&self) {
        let now = || {
            let l = time::Local::now();
            l.days() * 1440 + l.minute_of_day() as i64
        };
        let mut last = now();
        self.locate();
        while self.stop.wait(Duration::from_secs(if self.live().fade.is_some() { 1 } else { 2 })) {
            self.step_fade();
            let locked = win::locked();
            if locked != self.live().away && (!locked || self.settings.with(|s| s.lock_off)) {
                self.live().away = locked;
                self.send(None, |x| match (x.look.on, locked) {
                    (false, _) => Vec::new(),
                    (true, true) => vec![Cmd::Power(false)],
                    (true, false) => x.look.cmds(),
                });
            }
            let minute = now();
            // Saat geri alındıysa kurallar yeniden çalışmaz.
            if minute > last {
                self.locate();
                let s = self.settings.get();
                let sun = self.sun();
                if s.plan
                    && let Some(r) = plan::due(&s.rules, last.max(minute - CATCH_UP), minute, &sun)
                {
                    log!("ışıklar: zamanlanan iş {:?}", r.act);
                    if let Err(e) = self.act(r) {
                        self.ctx.host.notify(t!("Lights", "Işıklar"), &e);
                    }
                    self.push();
                }
            }
            last = minute;
        }
    }

    fn sun(&self) -> impl Fn(i64) -> Option<(u32, u32)> + use<> {
        let (p, offset) = (self.live().place, place::utc_offset());
        move |day| place::sun(day, p?, offset)
    }

    /// Güneşe bağlı kural varsa yeri bulur (ağa çıkabilir).
    fn locate(&self) {
        let (need, manual) = self.settings.with(|s| (s.rules.iter().any(|r| r.when != When::Time), s.place.clone()));
        if need {
            let p = place::find(&manual);
            if std::mem::replace(&mut self.live().place, p) != p {
                self.push();
            }
        }
    }

    fn act(&self, r: &Rule) -> Result<(), String> {
        match &r.act {
            Act::On if r.fade == 0 => self.change(None, |l| l.on = true),
            Act::Off if r.fade == 0 => self.change(None, |l| l.on = false),
            Act::On => self.fade(true, r.fade),
            Act::Off => self.fade(false, r.fade),
            Act::Music => self.set_mode(Mode::Music),
            Act::Screen => self.set_mode(Mode::Screen),
            Act::Scene { id } => {
                let look = self.scene(id)?;
                self.paint(None, look);
                if r.fade > 0 {
                    self.fade(true, r.fade);
                }
            }
        }
        Ok(())
    }

    /// Bütün görünüşü verir; müzik ya da ekran izleniyorsa bırakılır.
    fn paint(&self, only: Option<u64>, look: Look) {
        self.change(only, |l| *l = look);
        if self.settings.with(|s| s.mode) != Mode::Plain {
            self.set_mode(Mode::Plain);
        }
    }

    // --- Işıkları bulmak ---

    fn find(&self) -> Result<Value, String> {
        if std::mem::replace(&mut self.live().scanning, true) {
            return Ok(Value::Null);
        }
        self.push();
        let found = link::discover(&self.quit);
        self.live().scanning = false;
        let mut new = 0;
        for (address, name, m) in found? {
            if self.settings.with(|s| s.lights.iter().any(|x| x.address == address)) {
                self.links(Some(address)).iter().for_each(|(_, l)| l.connect());
                continue;
            }
            // Aynı adlı ikinci ışık numarasını alır.
            let same = self.settings.with(|s| s.lights.iter().filter(|x| x.name.starts_with(&name)).count());
            let name = if same > 0 { format!("{name} {}", same + 1) } else { name };
            let x = Light { address, name, model: m.id.into(), look: Look::default() };
            self.open(&x, true);
            self.settings.update(|s| s.lights.push(x));
            new += 1;
        }
        Ok(json!(new))
    }
}

impl Module for Lights {
    fn state(&self) -> Value {
        let s = self.settings.get();
        let links = self.links(None);
        let lights: Vec<Value> = s
            .lights
            .iter()
            .map(|x| {
                let st = links.iter().find(|(a, _)| *a == x.address).map(|(_, l)| l.status()).unwrap_or_default();
                json!({ "address": x.address, "name": x.name, "look": x.look, "state": st.state, "reachable": st.reachable, "error": st.error })
            })
            .collect();
        let scenes: Vec<Value> = READY
            .iter()
            .map(|(id, name, look)| json!({ "id": id, "name": name, "look": look, "own": false }))
            .chain(s.scenes.iter().map(|x| json!({ "id": x.id, "name": { "en": x.name, "tr": x.name }, "look": x.look, "own": true })))
            .collect();
        let now = time::Local::now();
        let minute = now.days() * 1440 + now.minute_of_day() as i64;
        let sun = self.sun();
        let next = if s.plan { plan::next(&s.rules, minute, &sun) } else { None };
        let next = next.map(|(at, r)| json!({ "in": at - minute, "day": time::weekday(at.div_euclid(1440)), "minute": at.rem_euclid(1440), "rule": r.id }));
        let l = self.live();
        let left = |f: &Fade| f.len.saturating_sub(f.start.elapsed()).as_secs();
        json!({
            "lights": lights,
            "scenes": scenes,
            "scanning": l.scanning,
            "fade": l.fade.as_ref().map(|f| json!({ "up": f.up, "left": left(f) })),
            "next": next,
            "sun": sun(now.days()),
            "auto": s.auto, "restore": s.restore, "lock_off": s.lock_off, "exit_off": s.exit_off,
            "mode": s.mode, "music": s.music, "screen": s.screen,
            "colors": s.colors, "stars": s.stars, "plan": s.plan, "rules": s.rules, "place": s.place,
        })
    }

    fn call(&self, method: &str, args: Value) -> Result<Value, String> {
        let only: Option<u64> = arg(args["address"].clone())?;
        match method {
            "find" => {
                let r = self.find();
                self.push();
                return r;
            }
            "connect" => self.links(only).iter().for_each(|(_, l)| l.connect()),
            "disconnect" => self.links(only).iter().for_each(|(_, l)| l.disconnect()),
            "forget" => {
                let gone: Vec<_> = {
                    let mut l = self.links.lock().unwrap();
                    let (gone, keep) = l.drain(..).partition(|(a, _)| Some(*a) == only);
                    *l = keep;
                    gone
                };
                drop(gone);
                self.settings.update(|s| s.lights.retain(|x| Some(x.address) != only));
            }
            "rename" => {
                let name: String = arg(args["name"].clone())?;
                self.settings.update(|s| s.lights.iter_mut().filter(|x| Some(x.address) == only).for_each(|x| x.name = name.trim().into()));
            }
            // Görünüşün verilen alanları: `{ "color": "#ff0000" }` gibi.
            "look" => {
                let patch = args["look"].as_object().cloned().unwrap_or_default();
                let apply = |l: &Look| {
                    let mut v = json!(l);
                    if let Some(o) = v.as_object_mut() {
                        o.extend(patch.clone());
                    }
                    arg::<Look>(v)
                };
                apply(&Look::default())?;
                self.change(only, |l| *l = apply(l).unwrap_or(*l));
            }
            "toggle" => {
                let on = !self.any_on();
                self.change(None, |l| l.on = on);
            }
            "on" => self.change(only, |l| l.on = true),
            "off" => self.change(only, |l| l.on = false),
            "dim" => {
                let by: f32 = arg(args["by"].clone())?;
                self.change(None, |l| (l.on, l.brightness) = (true, l.brightness + by));
            }
            "scene" => self.paint(only, self.scene(&arg::<String>(args["id"].clone())?)?),
            "scene_save" => {
                let name: String = arg(args["name"].clone())?;
                let id = format!("s{}", std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_millis()));
                self.settings.update(|s| {
                    if let Some(look) = s.lights.iter().find(|x| only.is_none_or(|o| o == x.address)).map(|x| x.look) {
                        s.scenes.push(Scene { id, name: name.trim().into(), look: Look { on: true, ..look } });
                    }
                });
                self.ctx.host.actions_changed();
            }
            "scene_remove" => {
                let id: String = arg(args["id"].clone())?;
                self.settings.update(|s| {
                    s.scenes.retain(|x| x.id != id);
                    s.rules.retain(|r| !matches!(&r.act, Act::Scene { id: i } if *i == id));
                });
                self.ctx.host.actions_changed();
            }
            "mode" => {
                let want: Mode = arg(args["mode"].clone())?;
                // Kısayolla ikinci basış düz renge döndürür.
                let same = args["toggle"] == json!(true) && self.settings.with(|s| s.mode) == want;
                self.set_mode(if same { Mode::Plain } else { want });
            }
            "sleep" => self.fade(false, arg(args["minutes"].clone())?),
            "sleep_stop" => {
                self.live().fade = None;
                self.send(None, |x| x.look.cmds());
            }
            "effects" => {
                let list = model::MODELS.iter().flat_map(|m| m.effects).map(|e| json!({ "id": e.id, "name": { "en": e.name, "tr": model::turkish(e.name) } }));
                return Ok(list.collect());
            }
            "config" => {
                let sunny = args.get("rules").is_some() || args.get("place").is_some();
                let s = self.settings.patch(args)?;
                let l = self.live();
                if let Some(m) = &l.music {
                    m.set(s.music);
                }
                if let Some(f) = &l.screen {
                    f.set(s.screen);
                }
                drop(l);
                if sunny {
                    self.locate();
                }
            }
            _ => return Err(format!("{method}?")),
        }
        self.push();
        Ok(Value::Null)
    }

    /// Müzik ve ekran izleme durur, ışık kendi görünüşüne döner (istenmişse söner).
    fn stop(&self) {
        self.stop.stop();
        self.quit.store(true, Ordering::Relaxed);
        let mut l = self.live();
        let old = (l.music.take(), l.screen.take());
        l.away = false;
        let fading = l.fade.take().is_some();
        drop(l);
        drop(old);
        let s = self.settings.get();
        if s.exit_off && self.any_on() {
            self.send(None, |_| vec![Cmd::Power(false)]);
        } else if s.mode != Mode::Plain || fading {
            self.send(None, |x| x.look.cmds());
        }
        let links = std::mem::take(&mut *self.links.lock().unwrap());
        drop(links);
    }

    fn summary(&self) -> Option<Summary> {
        let s = self.settings.get();
        let Some(x) = s.lights.iter().find(|x| x.look.on).or(s.lights.first()) else {
            return Summary::new(t!("No light yet", "Henüz ışık yok"), "", Tone::Plain);
        };
        if !self.links(None).iter().any(|(_, l)| l.status().state == State::Connected) {
            return Summary::new(t!("Not connected", "Bağlı değil"), x.name.clone(), Tone::Warn);
        }
        let detail = match s.mode {
            Mode::Music => t!("with the music", "müzikle").to_string(),
            Mode::Screen => t!("with the screen", "ekranla").to_string(),
            Mode::Plain => format!("{}%", (x.look.brightness * 100.0).round()),
        };
        if self.any_on() { Summary::new(t!("On", "Açık"), detail, Tone::Good) } else { Summary::new(t!("Off", "Kapalı"), x.name.clone(), Tone::Plain) }
    }

    fn actions(&self) -> Vec<Action> {
        let a = |method, args, en, tr, tray| Action { method, args, title: Text::new(en, tr), tray };
        let mut v = vec![
            a("toggle", Value::Null, "Lights: on / off", "Işıklar: aç / kapa", true),
            a("on", Value::Null, "Lights: turn on", "Işıklar: aç", false),
            a("off", Value::Null, "Lights: turn off", "Işıklar: kapat", false),
            a("dim", json!({ "by": 0.1 }), "Lights: brighter", "Işıklar: parlaklığı artır", false),
            a("dim", json!({ "by": -0.1 }), "Lights: dimmer", "Işıklar: parlaklığı azalt", false),
            a("mode", json!({ "mode": "music", "toggle": true }), "Lights: follow the music", "Işıklar: müzikle yan", true),
            a("mode", json!({ "mode": "screen", "toggle": true }), "Lights: follow the screen", "Işıklar: ekranı izle", true),
            a("sleep", json!({ "minutes": 30 }), "Lights: fade out in 30 minutes", "Işıklar: 30 dakikada sönsün", false),
        ];
        for (id, name, _) in READY {
            v.push(a("scene", json!({ "id": id }), keep(&format!("Lights: {}", name.en)), keep(&format!("Işıklar: {}", name.tr)), false));
        }
        for x in self.settings.with(|s| s.scenes.clone()) {
            v.push(a("scene", json!({ "id": x.id }), keep(&format!("Lights: {}", x.name)), keep(&format!("Işıklar: {}", x.name)), true));
        }
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ayarlar_gidip_gelir() {
        let mut s = Settings::default();
        s.rules.push(Rule { id: 1, on: true, days: [true; 7], when: When::Sunset, minute: -15, act: Act::Scene { id: "film".into() }, fade: 5 });
        let v = json!(s);
        assert_eq!(v["rules"][0]["act"], json!({ "kind": "scene", "id": "film" }));
        assert_eq!(v["music"]["bass"], "#ff2020");
        let back: Settings = serde_json::from_value(v).unwrap();
        assert_eq!(back.rules, s.rules);
        serde_json::from_value::<Settings>(json!({})).unwrap();
    }
}
