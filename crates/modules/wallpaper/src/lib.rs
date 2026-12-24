//! wallpaper modülü: masaüstünde canlı duvar kâğıdı. Çizim sayfanın işi (`ui/src/windows/wallpaper.svelte`:
//! WebGL, video, fotoğraf, parçacıklar); burada pencerelerin simgelerin arkasında durması, hangi ekranda
//! neyin göründüğü, ne zaman durulacağı ve sayfanın göremediği şeyler (ses, imleç, hava, dosyalar) var.
//!
//!   desktop   simgelerin arkasına yerleşme, ekranlar      photos    fotoğraf klasörü
//!   sound     çalan sesin tayfı                           weather   hava

mod desktop;
mod files;
mod photos;
mod sound;
mod weather;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use desktop::Screen;
use winloom_core::module::Stopper;
use winloom_core::{Action, Ctx, Def, Module, Store, Summary, Text, Tone, WindowSpec, arg, log, pick, place, t, time, win};

pub static MODULE: Def = Def { id: "wallpaper", create: |ctx| Ok(Wallpaper::start(ctx)), ..Def::BASE };

/// Hazır duvar kâğıtları; gövdeleri `ui/src/modules/wallpaper/shaders/<id>.glsl`.
const BUILTIN: &[&str] = &["aurora", "silk", "flow", "rain", "galaxy", "topo", "kilim", "horizon", "haze", "deco", "paper", "pulse", "drops", "city"];
const PHOTOS: &str = "photos";

const TICK: Duration = Duration::from_millis(500);
/// İmleci ya da tuşları izleyen duvar kâğıdı varken.
const MOUSE_TICK: Duration = Duration::from_millis(16);
/// Çizmesi gereken pencereden bu kadar süre ses çıkmazsa yeniden açılır.
const SILENT: Duration = Duration::from_secs(25);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Plan {
    /// Her ekranda aynısı.
    #[default]
    One,
    Screens,
    DayNight,
    Week,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Media {
    id: String,
    path: PathBuf,
    video: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    plan: Plan,
    /// Yer → duvar kâğıdı. Yerler: "all", ekran kimliği, "day", "night", "0".."6" (pazartesiden).
    /// Boş ad: orada Windows'un kendi duvar kâğıdı kalır.
    picks: BTreeMap<String, String>,
    /// Duvar kâğıdı → ayarları.
    values: BTreeMap<String, Value>,
    media: Vec<Media>,
    photos: photos::Config,
    widgets: Vec<Value>,
    fps: u32,
    /// Çözünürlük ölçeği, 0.25..1.
    scale: f32,
    /// Kullanıcı durdurdu: görüntü olduğu gibi kalır.
    paused: bool,
    battery: bool,
    covered: bool,
    /// "41.0, 28.9"; boşsa IP'den bulunur. Yalnızca hava ve gün batımı gerekince.
    place: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            plan: Plan::One,
            picks: BTreeMap::from([("all".into(), BUILTIN[0].into())]),
            values: BTreeMap::new(),
            media: Vec::new(),
            photos: photos::Config::default(),
            widgets: Vec::new(),
            fps: 30,
            scale: 0.75,
            paused: false,
            battery: true,
            covered: true,
            place: String::new(),
        }
    }
}

impl Settings {
    /// Şu an geçerli yer. `sun`: doğuş ve batış dakikası.
    fn slot<'a>(&self, screen: &'a str, weekday: u32, minute: u32, sun: (u32, u32)) -> &'a str {
        match self.plan {
            Plan::One => "all",
            Plan::Screens => screen,
            Plan::DayNight if (sun.0..sun.1).contains(&minute) => "day",
            Plan::DayNight => "night",
            Plan::Week => ["0", "1", "2", "3", "4", "5", "6"][weekday as usize % 7],
        }
    }

    /// Yeri doldurulmamışsa "hepsi" için seçilen geçerlidir.
    fn pick(&self, slot: &str) -> String {
        self.picks.get(slot).or_else(|| self.picks.get("all")).cloned().unwrap_or_default()
    }
}

/// Pencerenin sayfasının istedikleri.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(default)]
struct Needs {
    audio: bool,
    mouse: bool,
    keys: bool,
    weather: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Run {
    On,
    /// Görüntü donuk; saat gibi parçacıklar işler.
    Still,
    /// Görünmüyor: hiçbir şey çizilmez.
    Off,
}

struct Win {
    label: String,
    hwnd: isize,
    screen: Screen,
    wallpaper: String,
    run: Run,
    why: Option<&'static str>,
    shown: bool,
    needs: Needs,
    beat: Instant,
    fps: f32,
    error: Option<String>,
    /// Çizimi durdurmayan sorun: shader'ın dosyası yerinde değil.
    trouble: Option<String>,
}

#[derive(Default)]
struct Live {
    wins: Vec<Win>,
    photos: photos::Photos,
    weather: Option<weather::Weather>,
    sun: Option<(u32, u32)>,
    error: Option<String>,
    /// Üst üste yeniden açma sayısı.
    retries: u32,
}

struct Wallpaper {
    ctx: Ctx,
    settings: Store<Settings>,
    live: Mutex<Live>,
    stop: Arc<Stopper>,
    count: AtomicU32,
    weather_busy: AtomicBool,
    /// Pencereleri yalnızca döngü açıp kapatır; `stop` onun elindekini bekler.
    windows: Mutex<()>,
}

/// Ekran kapandığında Windows haber verir.
static DISPLAY_OFF: AtomicBool = AtomicBool::new(false);

fn watch_display() {
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::Power::*;
    use windows::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE;
    use windows::Win32::UI::WindowsAndMessaging::DEVICE_NOTIFY_CALLBACK;
    unsafe extern "system" fn changed(_: *const core::ffi::c_void, _: u32, setting: *const core::ffi::c_void) -> u32 {
        let off = unsafe { setting.cast::<POWERBROADCAST_SETTING>().as_ref() }.is_some_and(|s| s.Data[0] == 0);
        DISPLAY_OFF.store(off, Ordering::Relaxed);
        0
    }
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| unsafe {
        let params = DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS { Callback: Some(changed), Context: std::ptr::null_mut() };
        let mut handle = std::ptr::null_mut();
        let _ = PowerSettingRegisterNotification(&GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_CALLBACK, HANDLE((&raw const params).cast_mut().cast()), &mut handle);
    });
}

impl Wallpaper {
    fn start(ctx: Ctx) -> Arc<dyn Module> {
        watch_display();
        let w = Arc::new(Wallpaper {
            settings: ctx.store("settings"),
            live: Mutex::default(),
            stop: Stopper::new(),
            count: AtomicU32::new(1),
            weather_busy: AtomicBool::new(false),
            windows: Mutex::new(()),
            ctx,
        });
        let me = w.clone();
        std::thread::spawn(move || me.run());
        w
    }

    fn live(&self) -> MutexGuard<'_, Live> {
        self.live.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn run(self: &Arc<Self>) {
        let (mut sound, mut looked, mut pushed, mut mouse) = (None, None::<Instant>, Value::Null, None);
        let mut keys = Vec::new();
        let mut asked: Option<Instant> = None;
        loop {
            if looked.is_none_or(|t| t.elapsed() >= TICK) {
                looked = Some(Instant::now());
                self.look();
                let wants = self.needs();
                if wants.audio != sound.is_some() {
                    let ctx = self.ctx.clone();
                    sound = wants.audio.then(|| sound::Sound::start(move |v| ctx.emit("audio", v)));
                }
                // Hava yarım saatte bir, alınamazsa beş dakikada bir sorulur.
                let sunny = self.settings.with(|s| s.plan) == Plan::DayNight;
                let every = Duration::from_secs(if self.live().sun.is_some() { 1800 } else { 300 });
                if (wants.weather || sunny) && asked.is_none_or(|t| t.elapsed() > every) && !self.weather_busy.swap(true, Ordering::Relaxed) {
                    asked = Some(Instant::now());
                    let me = self.clone();
                    std::thread::spawn(move || me.ask_outside(wants.weather));
                }
                let state = self.state();
                if state != pushed {
                    self.ctx.push(state.clone());
                    pushed = state;
                }
            }
            let wants = self.needs();
            if wants.keys {
                let now = desktop::keys();
                if now != keys {
                    self.ctx.emit("keys", json!(now));
                    keys = now;
                }
            }
            if wants.mouse {
                let at = desktop::cursor();
                if at != mouse {
                    mouse = at;
                    self.ctx.emit("mouse", json!(at));
                }
            }
            if !self.stop.wait(if wants.mouse || wants.keys { MOUSE_TICK } else { TICK }) {
                return;
            }
        }
    }

    /// Çizen pencerelerin istekleri, bir arada.
    fn needs(&self) -> Needs {
        self.live().wins.iter().filter(|w| w.run == Run::On).fold(Needs::default(), |a, w| Needs {
            audio: a.audio || w.needs.audio,
            mouse: a.mouse || w.needs.mouse,
            keys: a.keys || w.needs.keys,
            weather: a.weather || w.needs.weather,
        })
    }

    fn ask_outside(&self, weather: bool) {
        if let Some(p) = place::find(&self.settings.with(|s| s.place.clone())) {
            self.live().sun = place::sun(time::Local::now().days(), p, place::utc_offset());
            if weather {
                match weather::fetch(p) {
                    Ok(w) => self.live().weather = Some(w),
                    Err(e) => log!("hava alınamadı: {e}"),
                }
            }
        }
        self.weather_busy.store(false, Ordering::Relaxed);
        self.stop.wake();
    }

    /// Pencereleri olması gerekene getirir: açar, kapatır, yerine koyar, durdurur.
    fn look(&self) {
        let guard = self.windows.lock().unwrap_or_else(|e| e.into_inner());
        if self.stop.stopped() {
            return;
        }
        let s = self.settings.get();
        let now = time::Local::now();
        let sun = self.live().sun.unwrap_or((7 * 60, 19 * 60));
        let mut wanted: Vec<(Screen, String)> = desktop::screens()
            .into_iter()
            .map(|x| {
                let id = s.pick(s.slot(&x.id, time::weekday(now.days()), now.minute_of_day(), sun));
                (x, id)
            })
            .filter(|(_, id)| !id.is_empty())
            .collect();

        let mut old = std::mem::take(&mut self.live().wins);
        let mut keep = Vec::new();
        let mut gone = Vec::new();
        for mut w in old.drain(..) {
            let i = wanted.iter().position(|(x, _)| x.id == w.screen.id);
            let silent = w.run != Run::Off && w.beat.elapsed() > SILENT;
            if !desktop::alive(w.hwnd) || silent || i.is_none() {
                if silent {
                    log!("duvar kâğıdı cevap vermiyor, yeniden açılıyor");
                    self.live().retries += 1;
                }
                gone.push(w.label);
                continue;
            }
            let (screen, id) = wanted.remove(i.unwrap_or(0));
            if !desktop::fits(w.hwnd, &screen) {
                desktop::place(w.hwnd, &screen);
            }
            if !desktop::in_place(w.hwnd) {
                desktop::restack(w.hwnd);
            }
            if w.wallpaper != id {
                (w.error, w.trouble) = (None, None);
            }
            (w.screen, w.wallpaper) = (screen, id);
            keep.push(w);
        }
        for label in &gone {
            self.ctx.host.close_window(label);
        }
        let blocked = self.live().retries > 3;
        for (screen, wallpaper) in wanted {
            if blocked || self.stop.stopped() {
                break;
            }
            match self.open(screen, wallpaper) {
                Ok(w) => keep.push(w),
                Err(e) => {
                    log!("duvar kâğıdı açılamadı: {e}");
                    let mut l = self.live();
                    l.error = Some(e);
                    l.retries += 1;
                }
            }
        }

        let hidden = if DISPLAY_OFF.load(Ordering::Relaxed) {
            Some("display")
        } else if win::locked() {
            Some("locked")
        } else {
            None
        };
        let still = if s.paused {
            Some("paused")
        } else if s.battery && desktop::battery() {
            Some("battery")
        } else {
            None
        };
        let mut show_photos = false;
        for w in &mut keep {
            let off = hidden.or_else(|| (s.covered && desktop::covered(&w.screen)).then_some("covered"));
            let run = if off.is_some() { Run::Off } else if still.is_some() { Run::Still } else { Run::On };
            // Duran pencere susar; yeniden başlayınca süresi baştan sayılır.
            if w.run == Run::Off && run != Run::Off {
                w.beat = Instant::now();
            }
            (w.run, w.why) = (run, off.or(still));
            show_photos |= w.wallpaper == PHOTOS && run == Run::On;
        }
        let mut l = self.live();
        if !keep.is_empty() {
            l.error = None;
        }
        // Arada gelen `ready` ve `beat` pencere listesi boşken gelmiş olabilir; sayfa yineler.
        l.wins = keep;
        let fresh = l.photos.now.is_none();
        let mut p = std::mem::take(&mut l.photos);
        drop(l);
        if show_photos || fresh {
            p.tick(&s.photos, &self.ctx.dir.join("cache"));
        }
        self.live().photos = p;
        drop(guard);
    }

    fn open(&self, screen: Screen, wallpaper: String) -> Result<Win, String> {
        let label = format!("wallpaper-{}", self.count.fetch_add(1, Ordering::Relaxed));
        let spec = WindowSpec { label: label.clone(), view: "wallpaper", x: screen.x, y: screen.y, w: screen.w, h: screen.h, topmost: false, focusable: false, visible: false };
        let hwnd = self.ctx.host.open_window(spec)?;
        if let Err(e) = desktop::attach(hwnd, &screen) {
            self.ctx.host.close_window(&label);
            return Err(e);
        }
        Ok(Win { label, hwnd, screen, wallpaper, run: Run::On, why: None, shown: false, needs: Needs::default(), beat: Instant::now(), fps: 0.0, error: None, trouble: None })
    }

    /// Ayar değişti: hemen uygulanır.
    fn apply(&self) {
        self.live().retries = 0;
        self.stop.wake();
        self.ctx.push(self.state());
    }

    /// Şu an görünen yerlere koyar.
    fn put(&self, f: impl Fn(&str) -> String) {
        let now = time::Local::now();
        let sun = self.live().sun.unwrap_or((7 * 60, 19 * 60));
        let screens = desktop::screens();
        self.settings.update(|s| {
            for x in &screens {
                let slot = s.slot(&x.id, time::weekday(now.days()), now.minute_of_day(), sun).to_string();
                let id = f(&s.pick(&slot));
                s.picks.insert(slot, id);
                if s.plan != Plan::Screens {
                    break;
                }
            }
        });
    }
}

impl Module for Wallpaper {
    fn state(&self) -> Value {
        let s = self.settings.get();
        let own: Vec<Value> = self.shaders().into_iter().map(|(id, name, at)| json!({ "id": id, "name": name, "at": at })).collect();
        let media: Vec<Value> = s
            .media
            .iter()
            .map(|m| json!({ "id": m.id, "video": m.video, "url": self.url(&m.path), "name": m.path.file_stem().map(|n| n.to_string_lossy()), "missing": !m.path.exists() }))
            .collect();
        let l = self.live();
        let wins: Vec<Value> = l
            .wins
            .iter()
            .map(|w| json!({ "label": w.label, "screen": w.screen.id, "wallpaper": w.wallpaper, "run": w.run, "why": w.why, "shown": w.shown, "error": w.error, "trouble": w.trouble }))
            .collect();
        let url = |p: &Option<PathBuf>| p.as_ref().map(|p| self.ctx.host.asset(p));
        json!({
            "plan": s.plan, "picks": s.picks, "values": s.values, "widgets": s.widgets,
            "fps": s.fps, "scale": s.scale, "paused": s.paused, "battery": s.battery, "covered": s.covered, "place": s.place,
            "photos": s.photos,
            "show": { "now": url(&l.photos.now), "next": url(&l.photos.next), "count": l.photos.count() },
            "own": own, "media": media, "files": self.files(),
            "screens": desktop::screens(), "windows": wins,
            "weather": l.weather, "sun": l.sun, "error": l.error,
        })
    }

    fn call(&self, method: &str, args: Value) -> Result<Value, String> {
        let text = |k: &str| arg::<String>(args[k].clone());
        let mut out = Value::Null;
        match method {
            // Pencereden: ilk kare çizildi (ya da duvar kâğıdı değişti).
            "ready" => {
                let (label, needs) = (text("label")?, arg::<Needs>(args["needs"].clone())?);
                let error: Option<String> = arg(args["error"].clone())?;
                if let Some(w) = self.live().wins.iter_mut().find(|w| w.label == label) {
                    (w.needs, w.error, w.trouble, w.beat) = (needs, error, arg(args["trouble"].clone())?, Instant::now());
                    // Açılmayan shader yerine Windows'un duvar kâğıdı görünsün.
                    if w.error.is_none() && !std::mem::replace(&mut w.shown, true) {
                        desktop::show(w.hwnd);
                    }
                }
                self.stop.wake();
                return Ok(Value::Null);
            }
            // Pencere sağ; bilinmiyorsa (liste o an değişiyordu) `ready`yi yineler.
            "beat" => {
                let label = text("label")?;
                let mut l = self.live();
                let Some(w) = l.wins.iter_mut().find(|w| w.label == label) else { return Ok(json!(false)) };
                (w.beat, w.fps) = (Instant::now(), arg(args["fps"].clone())?);
                return Ok(json!(w.shown || w.error.is_some()));
            }
            "speed" => return Ok(json!(self.live().wins.iter().map(|w| (w.screen.id.clone(), w.fps)).collect::<BTreeMap<_, _>>())),
            "shader" => return std::fs::read_to_string(self.shader_path(&text("id")?)?).map(Value::from).map_err(|e| e.to_string()),
            "config" => {
                self.settings.patch(args)?;
            }
            "pick" => {
                let (slot, id) = (text("slot")?, text("id")?);
                self.settings.update(|s| s.picks.insert(slot, id));
            }
            "values" => {
                let id = text("id")?;
                self.settings.update(|s| s.values.insert(id, args["values"].clone()));
            }
            "pause" => {
                self.settings.update(|s| s.paused = !s.paused);
            }
            "next" | "random" => {
                let all = self.all();
                let step = if method == "next" { 1 } else { 1 + (std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.subsec_nanos() as usize / 100)) % (all.len() - 1) };
                self.put(|now| all[(all.iter().position(|x| x == now).unwrap_or(all.len() - 1) + step) % all.len()].clone());
            }
            "photo_next" => self.live().photos.skip(),
            "folder" => {
                if let Some(f) = pick::folder() {
                    self.settings.update(|s| s.photos.folder = f);
                    out = json!(PHOTOS);
                }
            }
            "open_files" => {
                let video: bool = arg(args["video"].clone())?;
                let files = if video { pick::files(t!("Videos", "Videolar"), "*.mp4;*.webm;*.m4v;*.mov;*.mkv") } else { pick::files(t!("Photos", "Fotoğraflar"), "*.jpg;*.jpeg;*.png;*.webp;*.avif;*.bmp;*.gif;*.heic;*.heif;*.tif;*.tiff;*.jxr") };
                out = json!(self.add_media(files));
            }
            "add_files" => out = json!(self.add_media(arg(args["paths"].clone())?)),
            "shader_save" => out = json!(self.save_shader(arg(args["id"].clone())?, &text("name")?, &text("code")?)?),
            "shader_remove" => {
                let id = text("id")?;
                std::fs::remove_file(self.shader_path(&id)?).map_err(|e| e.to_string())?;
                self.forget(&id);
            }
            // Shader kanallarının dosyaları.
            "file_add" => out = json!(self.pick_files(&text("kind")?)?),
            "file_drop" => out = json!(self.take_files(arg(args["paths"].clone())?)?),
            "file_remove" => self.remove_file(&text("name")?)?,
            "media_remove" => self.forget(&text("id")?),
            _ => return Err(format!("{method}?")),
        }
        self.apply();
        Ok(out)
    }

    fn stop(&self) {
        self.stop.stop();
        // Döngü pencere açıyorsa o bitsin ki kapatılmamış pencere kalmasın; uygulama kapanırken açma
        // ana iş parçacığını bekliyor olabilir, o zaman beklenmez (süreç bitince pencere de gider).
        let until = Instant::now() + Duration::from_secs(2);
        let guard = loop {
            match self.windows.try_lock() {
                Ok(g) => break Some(g),
                Err(_) if Instant::now() > until => break None,
                Err(_) => std::thread::sleep(Duration::from_millis(20)),
            }
        };
        let wins = std::mem::take(&mut self.live().wins);
        for w in &wins {
            self.ctx.host.close_window(&w.label);
        }
        drop(guard);
        desktop::restore();
    }

    fn summary(&self) -> Option<Summary> {
        let l = self.live();
        if let Some(e) = &l.error {
            return Summary::new(t!("Could not open", "Açılamadı"), e.clone(), Tone::Bad);
        }
        let Some(w) = l.wins.first() else { return Summary::new(t!("Off", "Kapalı"), t!("Windows’ own wallpaper", "Windows’un duvar kâğıdı"), Tone::Plain) };
        match w.why {
            None => Summary::new(t!("Live", "Canlı"), format!("{:.0} fps", w.fps), Tone::Good),
            Some(why) => Summary::new(t!("Resting", "Duruyor"), reason(why), Tone::Plain),
        }
    }

    fn actions(&self) -> Vec<Action> {
        let a = |method, en, tr, tray| Action { method, args: json!({}), title: Text::new(en, tr), tray };
        vec![
            a("pause", "Wallpaper: pause / continue", "Duvar kâğıdı: durdur / sürdür", true),
            a("next", "Wallpaper: next", "Duvar kâğıdı: sonraki", true),
            a("random", "Wallpaper: a random one", "Duvar kâğıdı: rastgele biri", false),
            a("photo_next", "Wallpaper: next photo", "Duvar kâğıdı: sonraki fotoğraf", false),
        ]
    }
}

fn reason(why: &str) -> &'static str {
    match why {
        "covered" => t!("a window covers the desktop", "bir pencere masaüstünü kaplıyor"),
        "battery" => t!("on battery", "pilde"),
        "paused" => t!("you paused it", "sen durdurdun"),
        _ => t!("the screen is off or locked", "ekran kapalı ya da kilitli"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yer_secimi() {
        let mut s = Settings::default();
        s.picks = [("all", "a"), ("night", "n"), ("5", "c"), ("ekran", "e")].map(|(k, v)| (k.to_string(), v.to_string())).into();
        let at = |s: &Settings, day, minute| s.pick(s.slot("ekran", day, minute, (400, 1100)));
        assert_eq!(at(&s, 5, 0), "a");
        s.plan = Plan::Screens;
        assert_eq!(at(&s, 5, 0), "e");
        s.plan = Plan::DayNight;
        assert_eq!((at(&s, 5, 399).as_str(), at(&s, 5, 400).as_str(), at(&s, 5, 1100).as_str()), ("n", "a", "n"));
        s.plan = Plan::Week;
        assert_eq!((at(&s, 5, 0).as_str(), at(&s, 6, 0).as_str()), ("c", "a"));
    }

    #[test]
    fn adlar_temizlenir() {
        assert_eq!(files::clean(r" ..\a/b: c* "), "ab c");
        assert_eq!(files::clean("Gece Yağmuru"), "Gece Yağmuru");
    }

    /// Arayüzdeki dosyalarla buradaki liste aynı.
    #[test]
    fn hazirlar_yerinde() {
        let ui = include_str!("../../../../ui/src/modules/wallpaper/list.ts");
        for id in BUILTIN {
            assert!(ui.contains(&format!("'{id}'")), "{id}");
        }
    }

    #[test]
    fn ekranlar() {
        let v = desktop::screens();
        assert!(v.iter().filter(|s| s.primary).count() <= 1);
        assert!(v.iter().all(|s| s.w > 0 && !s.id.is_empty()));
    }
}
