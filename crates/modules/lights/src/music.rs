//! Müzikle yanan ışık: çalan ses dinlenir, `beat` vuruşları bulur, ışığa komut gider.
//!
//! Vuruşların kaynağı: Ritim (tempo ızgarası; vuruş tahmin edildiği için ışık sesle aynı anda değişir) ya da
//! Davul (bas ve trampet darbeleri; ziller ve ızgaraya oturmayan zayıf vuruşlar elenir; darbe duyulduktan
//! sonra bulunduğu için ışık biraz geriden gelir). Tepki sade: Renk'te bas vuruşu bir renkte, trampet
//! öbüründe yanar, Flaş'ta ışık yanıp söner. Renkle parlaklığı birlikte oynatmak ışıkta bulanık bir dalgaya
//! dönüşüyor, %70–%100 parlaklık oynaması gözle seçilmiyordu (kamerayla ölçüldü).
//! Bluetooth kulaklıkta ses geç geldiği için komutlar geciktirilebilir.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::CLSCTX_ALL;
use windows::core::Interface;
use winloom_core::audio::{self, Loopback};
use winloom_core::{log, win};

use crate::beat::{Detector, HOP, Kind, N};
use crate::model::Cmd;
use crate::{Rgb, Sink};

/// Komutun ışıkta görünmesine kadar geçen süre: tahmin edilen vuruş bu kadar önden gönderilir (Bluetooth
/// yazması, ışığın komutu işlemesi ve geçişinin yarısı). 70 ms'de ışık geriden geliyordu.
const LEAD: Duration = Duration::from_millis(100);
const DEVICE_CHECK: Duration = Duration::from_secs(2);
/// Tempo bilinmezken bir vuruşun süresi.
const BEAT_GUESS: Duration = Duration::from_millis(500);
/// Bir vuruşun bu kadarı içinde gelen ikinci darbe ışığa yansımaz.
const MIN_BEAT_FRACTION: f32 = 0.4;

/// "Yalnızca müzik uygulaması" derken dinlenenler, öncelik sırasıyla.
const APPS: [(&str, &str); 9] = [
    ("spotify.exe", "Spotify"),
    ("applemusic.exe", "Apple Music"),
    ("chrome.exe", "Chrome"),
    ("msedge.exe", "Edge"),
    ("firefox.exe", "Firefox"),
    ("brave.exe", "Brave"),
    ("opera.exe", "Opera"),
    ("vivaldi.exe", "Vivaldi"),
    ("arc.exe", "Arc"),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum React {
    Colors,
    Flash,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Beat,
    Drums,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Yalnızca müzik uygulaması (Spotify, tarayıcı); değilse bilgisayarda çalan her şey.
    pub only_music: bool,
    pub react: React,
    pub source: Source,
    /// Eşik çarpanı: küçüldükçe daha hafif vuruşlar da sayılır.
    pub threshold: f32,
    /// ms: artı geciktirir, eksi önden gönderir (yalnızca Ritim'de işe yarar).
    pub delay: i32,
    pub bass: Rgb,
    pub snare: Rgb,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            only_music: false,
            react: React::Colors,
            source: Source::Drums,
            threshold: 1.5,
            delay: 0,
            bass: Rgb([0xFF, 0x20, 0x20]),
            snare: Rgb([0x10, 0x60, 0xFF]),
        }
    }
}

/// Sayfadaki ölçer.
#[derive(Clone, Copy, Default, PartialEq, Serialize)]
pub struct Meter {
    pub bpm: u32,
    pub sound: bool,
    /// Yalnızca müzik uygulaması dinlenirken: hangisi.
    pub app: Option<&'static str>,
}

pub enum Event {
    Meter(Meter),
    /// "beat", "kick", "snare", "hat"
    Hit(&'static str),
}

pub type Tell = Arc<dyn Fn(Event) + Send + Sync>;

pub struct Music {
    cfg: Arc<Mutex<Config>>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Music {
    pub fn start(sink: Sink, cfg: Config, tell: Tell) -> Music {
        let shared = Arc::new(Mutex::new(cfg));
        let stop = Arc::new(AtomicBool::new(false));
        let (c, s) = (shared.clone(), stop.clone());
        let thread = std::thread::spawn(move || {
            win::com();
            let mut show = Show::new(sink, cfg);
            while !s.load(Ordering::Relaxed) {
                if let Err(e) = listen(&c, &s, &tell, &mut show) {
                    log!("ışıklar: ses dinlenemedi · {}", e.message());
                    tell(Event::Meter(Meter::default()));
                    rest(&s, DEVICE_CHECK);
                }
            }
        });
        Music { cfg: shared, stop, thread: Some(thread) }
    }

    pub fn set(&self, cfg: Config) {
        *self.cfg.lock().unwrap() = cfg;
    }
}

impl Drop for Music {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn rest(stop: &AtomicBool, d: Duration) {
    let until = Instant::now() + d;
    while Instant::now() < until && !stop.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Çalan müzik uygulaması: etkin oturumu olan olmayandan, listede önde olan sonrakinden önce gelir.
fn music_app(en: &IMMDeviceEnumerator) -> Option<(u32, &'static str)> {
    let names = win::processes();
    unsafe {
        let mgr: IAudioSessionManager2 = audio::default_output(en).ok()?.Activate(CLSCTX_ALL, None).ok()?;
        let list = mgr.GetSessionEnumerator().ok()?;
        (0..list.GetCount().ok()?)
            .filter_map(|i| {
                let ctl = list.GetSession(i).ok()?;
                let state = ctl.GetState().ok().filter(|s| *s != AudioSessionStateExpired)?;
                let pid = ctl.cast::<IAudioSessionControl2>().ok()?.GetProcessId().ok()?;
                let exe = &names.iter().find(|(p, _)| *p == pid)?.1;
                let rank = APPS.iter().position(|(e, _)| exe.eq_ignore_ascii_case(e))?;
                Some((state != AudioSessionStateActive, rank, pid))
            })
            .min()
            .map(|(_, rank, pid)| (pid, APPS[rank].1))
    }
}

/// Dinler; aygıt, uygulama ya da ayar değişince (yeniden kurulsun diye) ve durdurulunca döner.
fn listen(cfg: &Mutex<Config>, stop: &AtomicBool, tell: &Tell, show: &mut Show) -> windows::core::Result<()> {
    let en = audio::devices()?;
    let device = audio::default_output(&en)?;
    let id = audio::id_of(&device)?;
    let only_music = cfg.lock().unwrap().only_music;
    let app = if only_music { music_app(&en) } else { None };
    if only_music && app.is_none() {
        show.config(*cfg.lock().unwrap());
        tell(Event::Meter(Meter::default()));
        rest(stop, DEVICE_CHECK);
        return Ok(());
    }
    let mut source = match app {
        Some((pid, _)) => Loopback::process(pid)?,
        None => Loopback::device(&device)?,
    };
    let rate = source.rate as f64;
    let mut det = Detector::new(source.rate);
    let mut buf: Vec<f32> = Vec::with_capacity(N * 2);
    // Ses saati: işlenen örnek sayısı.
    let mut done = 0u64;
    let mut meter = Meter { app: app.map(|a| a.1), ..Default::default() };
    tell(Event::Meter(meter));
    let (mut last_packet, mut last_check) = (Instant::now(), Instant::now());

    while !stop.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(4));
        let now = Instant::now();
        let c = *cfg.lock().unwrap();
        show.config(c);
        if c.only_music != only_music {
            return Ok(());
        }
        if now - last_check >= DEVICE_CHECK {
            last_check = now;
            let changed = audio::id_of(&audio::default_output(&en)?)? != id;
            if changed || only_music && music_app(&en).map(|a| a.0) != app.map(|a| a.0) {
                return Ok(());
            }
        }
        let got = source.read(&mut buf)?;

        // Ses saatinden duvar saatine: en son gelen örnek şu an çaldı sayılır.
        let end = (done + buf.len() as u64) as f64 / rate;
        let wall = |t: f64| {
            if t <= end { now.checked_sub(Duration::from_secs_f64(end - t)).unwrap_or(now) } else { now + Duration::from_secs_f64(t - end) }
        };
        while buf.len() >= N {
            let t = (done + N as u64) as f64 / rate;
            if let Some(hit) = det.frame(&buf[..N], t, c.threshold * 2.0) {
                tell(Event::Hit(["kick", "snare", "hat"][hit.kind as usize]));
                // Davul: ızgaraya oturmayan zayıf vuruşlar (808 basın nota değişimi gibi) elenir.
                if c.source == Source::Drums && hit.kind != Kind::Hat && (hit.strength >= c.threshold * 4.0 || det.on_grid(hit.at)) {
                    show.schedule(wall(hit.at), Play::Hit(hit.kind));
                }
                if let Some(k) = det.on_beat(hit.at) {
                    show.learn(hit.kind, k);
                }
            }
            buf.drain(..HOP);
            done += HOP as u64;
        }
        // Ritim vuruşu: tahmin edilen an, komutun ışığa varma süresi kadar önden.
        let early = Duration::from_millis((-c.delay).max(0) as u64);
        if let Some(b) = det.next_beat()
            && wall(b) <= now + LEAD + early
        {
            if det.playing(end) {
                if c.source == Source::Beat {
                    show.schedule(wall(b).checked_sub(LEAD).unwrap_or(now), Play::Beat(det.beat_no()));
                }
                tell(Event::Hit("beat"));
            }
            det.advance_beat();
        }
        if det.bpm() > 0.0 {
            show.beat_len = Duration::from_secs_f32(60.0 / det.bpm());
        }
        show.tick(now);

        if got {
            last_packet = now;
        }
        let m = Meter {
            bpm: if det.playing(end) { det.bpm().round() as u32 } else { 0 },
            sound: now - last_packet < Duration::from_millis(300),
            app: meter.app,
        };
        if m != meter {
            meter = m;
            tell(Event::Meter(m));
        }
    }
    Ok(())
}

// --- Işık ---

#[derive(Clone, Copy, Debug)]
enum Play {
    /// Ritim ızgarasının vuruşu ve sıra numarası.
    Beat(u64),
    Hit(Kind),
}

struct Show {
    sink: Sink,
    cfg: Config,
    /// Renk'te şu an ikinci renk mi.
    other: bool,
    color: Option<Rgb>,
    beat_len: Duration,
    /// Işığın son vuruşa tepki verdiği an.
    last: Option<Instant>,
    queue: VecDeque<(Instant, Play)>,
    /// Parlamadan dönüş anı.
    dim_at: Option<Instant>,
    /// Bas vuruşunun tek (1) mi çift (0) sıralı vuruşlarda olduğuna dair birikmiş kanıt: duyulan kick'ler
    /// kendi vuruşunu, trampetler öbürünü destekler. Böylece Ritim'de ışık önden giderken doğru renk yanar.
    bass_on: [f32; 2],
    /// Varılan karar; öbür taraf açıkça öne geçene dek tutulur.
    bass_parity: Option<u64>,
}

impl Show {
    fn new(sink: Sink, cfg: Config) -> Show {
        let mut s = Show {
            sink,
            cfg,
            other: false,
            color: None,
            beat_len: BEAT_GUESS,
            last: None,
            queue: VecDeque::new(),
            dim_at: None,
            bass_on: [0.0; 2],
            bass_parity: None,
        };
        s.enter();
        s
    }

    /// Vuruşlar arası parlaklık: Renk'te hep tam, Flaş'ta loş.
    fn rest(&self) -> f32 {
        if self.cfg.react == React::Colors { 1.0 } else { 0.12 }
    }

    fn enter(&mut self) {
        self.dim_at = None;
        self.color = None;
        self.other = false;
        (self.sink)(Cmd::Brightness(self.rest()));
        self.set_color(self.cfg.bass);
    }

    fn config(&mut self, cfg: Config) {
        let old = std::mem::replace(&mut self.cfg, cfg);
        // Eşik ve gecikme ışığın o anki hâlini değiştirmez.
        if (Config { threshold: cfg.threshold, delay: cfg.delay, ..old }) != cfg {
            self.queue.clear();
            self.enter();
        }
    }

    fn schedule(&mut self, at: Instant, e: Play) {
        let d = Duration::from_millis(self.cfg.delay.unsigned_abs() as u64);
        let at = if self.cfg.delay >= 0 { at + d } else { at.checked_sub(d).unwrap_or(at) };
        let i = self.queue.iter().position(|(t, _)| *t > at).unwrap_or(self.queue.len());
        self.queue.insert(i, (at, e));
    }

    fn tick(&mut self, now: Instant) {
        while self.queue.front().is_some_and(|(t, _)| *t <= now) {
            if let Some((_, e)) = self.queue.pop_front() {
                self.play(e, now);
            }
        }
        if self.dim_at.is_some_and(|t| now >= t) {
            self.dim_at = None;
            (self.sink)(Cmd::Brightness(self.rest()));
        }
    }

    /// Duyulan darbe ızgaranın `beat` numaralı vuruşundaysa kanıt sayılır; eskisi yavaşça söner (tempo
    /// yeniden oturunca sıra kayabilir).
    fn learn(&mut self, kind: Kind, beat: u64) {
        let p = match kind {
            Kind::Kick => beat % 2,
            Kind::Snare => (beat + 1) % 2,
            Kind::Hat => return,
        };
        self.bass_on = self.bass_on.map(|v| v * 0.92);
        self.bass_on[p as usize] += 1.0;
        let [a, b] = self.bass_on;
        if (a - b).abs() >= 1.5 {
            self.bass_parity = Some((b > a) as u64);
        }
    }

    fn set_color(&mut self, c: Rgb) {
        if self.color.replace(c) != Some(c) {
            (self.sink)(Cmd::Color(c.0));
        }
    }

    fn play(&mut self, e: Play, now: Instant) {
        // Sık darbeler (16'lıklar, çift kick) vuruşu bulandırmasın.
        if self.last.is_some_and(|t| now - t < self.beat_len.mul_f32(MIN_BEAT_FRACTION)) {
            return;
        }
        self.last = Some(now);
        match self.cfg.react {
            React::Colors => {
                self.other = match e {
                    Play::Hit(kind) => kind == Kind::Snare,
                    Play::Beat(n) => self.bass_parity.map_or(!self.other, |p| n % 2 != p),
                };
                self.set_color(if self.other { self.cfg.snare } else { self.cfg.bass });
            }
            React::Flash => {
                (self.sink)(Cmd::Brightness(1.0));
                self.dim_at = Some(now + (self.beat_len / 2).clamp(Duration::from_millis(90), Duration::from_millis(300)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show(cfg: Config) -> (Show, Arc<Mutex<Vec<Cmd>>>) {
        let log: Arc<Mutex<Vec<Cmd>>> = Arc::default();
        let l = log.clone();
        let s = Show::new(Arc::new(move |c| l.lock().unwrap().push(c)), cfg);
        log.lock().unwrap().clear();
        (s, log)
    }

    /// Ritim'de trampetin sırası öğrenilince vuruşlar doğru renkte yanar; sık darbe atlanır.
    #[test]
    fn bas_ve_trampet_rengi() {
        let c = Config { source: Source::Beat, ..Default::default() };
        let (mut s, log) = show(c);
        for n in 0..6 {
            s.learn(if n % 2 == 1 { Kind::Kick } else { Kind::Snare }, n);
        }
        let t = Instant::now();
        s.schedule(t, Play::Beat(10));
        s.schedule(t + Duration::from_millis(50), Play::Beat(11));
        s.schedule(t + Duration::from_millis(500), Play::Beat(11));
        for ms in [0, 50, 500] {
            s.tick(t + Duration::from_millis(ms));
        }
        assert_eq!(*log.lock().unwrap(), [Cmd::Color(c.snare.0), Cmd::Color(c.bass.0)]);
    }

    /// Müzik açıkken ayar değiştirmek ve kapatmak beklemeden döner.
    #[test]
    fn ayar_takilmaz() {
        let cfg = Config { react: React::Flash, ..Default::default() };
        let m = Music::start(Arc::new(|_| {}), cfg, Arc::new(|_| {}));
        std::thread::sleep(Duration::from_millis(300));
        let t = Instant::now();
        m.set(Config { react: React::Colors, ..cfg });
        drop(m);
        assert!(t.elapsed() < Duration::from_secs(3));
    }
}
