//! audio modülü: ses çıkışları ve girişleri, uygulama başına ses, kayıtlı düzenler.
//!
//!   devices   aygıtlar, varsayılanlar, değişiklik olayları
//!   apps      ses çıkaran uygulamalar
//!   route     uygulamayı başka çıkışa yönlendirme
//!   presets   kayıtlı düzenler (saf hesap)
//!   media     çalan medyayı duraklatma
//!
//! Kulaklık gidince müzik hoparlörden devam etmesin: Windows aygıt gidince sesi sormadan bir
//! sonrakine aktarır ve uygulamalara haber vermez. Varsayılan çıkış değiştiğinde eskisi artık bağlı
//! değilse çalan medya duraklatılır; elle değiştirmede eski aygıt hâlâ bağlıdır, dokunulmaz.

mod apps;
mod devices;
mod media;
mod presets;
mod route;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::{EDataFlow, IAudioClient, IMMDevice, IMMDeviceEnumerator, eCapture, eRender};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

use apps::{App, Session};
use devices::{Device, DeviceWatch, MicWatch, Use};
use presets::{AppLevel, Preset};
use winloom_core::module::Stopper;
use winloom_core::{Action, Ctx, Def, Module, Store, Summary, Text, Tone, arg, log, osd, t};

pub static MODULE: Def = Def {
    id: "audio",
    create: Audio::start,
    keys: &[("next_output", "Ctrl+Alt+O"), ("next_input", "Ctrl+Alt+I"), ("mute_mics", "Ctrl+Alt+K")],
    ..Def::BASE
};

const ICON_OUT: char = '\u{E7F6}';
const ICON_OUT_OFF: char = '\u{E74F}';
const ICON_MIC: char = '\u{E720}';
const ICON_MIC_OFF: char = '\u{F781}';
const ICON_PRESET: char = '\u{E9E9}';
const BLUE: u32 = 0x8ec5ff;
const RED: u32 = 0xff7d72;
const GREEN: u32 = 0x6fcf97;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
struct Config {
    presets: Vec<Preset>,
    /// Çıkış kopunca çalan medyayı duraklat.
    pause: bool,
    /// Kısayolla yapılanı ekranda göster.
    osd: bool,
    /// Aramaların aygıtı ayrı seçilir.
    calls: bool,
    /// "Sonraki çıkış/giriş"in atladığı aygıtlar.
    skip: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Config { presets: Vec::new(), pause: true, osd: true, calls: false, skip: Vec::new() }
    }
}

#[derive(Default)]
struct Live {
    outputs: Vec<Device>,
    inputs: Vec<Device>,
    apps: Vec<App>,
    /// Sayfa açık: son "bakıyorum" haberi.
    watched: Option<Instant>,
    /// Ölçeri denenen mikrofon.
    listening: Option<String>,
    /// Kısayolla en son seçilen çıkış ve giriş: Windows yeni varsayılanı bir an geç bildirir, arka
    /// arkaya basışlar bundan devam eder.
    chosen: [Option<(String, Instant)>; 2],
    /// Kısayolla bütün mikrofonlar susturuldu: sonradan takılan da susturulur.
    mics_off: bool,
    /// Düzende olup henüz açılmamış uygulamalar: açılınca düzeyleri verilir.
    pending: Vec<AppLevel>,
}

impl Live {
    fn output(&self) -> Option<&Device> {
        self.outputs.iter().find(|d| d.default)
    }

    fn input(&self) -> Option<&Device> {
        self.inputs.iter().find(|d| d.default)
    }

    fn muted(&self) -> bool {
        self.input().is_some_and(|d| d.muted)
    }
}

struct Audio {
    ctx: Ctx,
    config: Store<Config>,
    live: Mutex<Live>,
    /// Core Audio bir değişiklik bildirdi.
    dirty: Arc<AtomicBool>,
    routing: bool,
    stop: Arc<Stopper>,
}

/// Döngünün elindeki Core Audio nesneleri.
struct Hands {
    enumerator: IMMDeviceEnumerator,
    _devices: DeviceWatch,
    mic: Option<MicWatch>,
    meters: Vec<(&'static str, String, IAudioMeterInformation)>,
    listen: Option<(String, IAudioClient)>,
    /// Varsayılanlıktan düştüğünde hâlâ bağlı görünen çıkış ve ne zamana dek bakılacağı.
    doubt: Option<(String, Instant)>,
}

/// Bir okumanın elde kalan nesneleri.
struct Seen {
    devices: Vec<(Device, IMMDevice)>,
    sessions: Vec<Session>,
    changed: bool,
}

impl Audio {
    fn start(ctx: Ctx) -> Result<Arc<dyn Module>, String> {
        let e = devices::enumerator().map_err(|e| format!("{}: {}", t!("Windows audio is not available", "Windows’un sesi kullanılamıyor"), e.message()))?;
        let me = Arc::new(Audio {
            config: ctx.store("settings"),
            live: Mutex::default(),
            dirty: Arc::default(),
            routing: route::supported(),
            stop: Stopper::new(),
            ctx,
        });
        me.read(&e);
        let run = me.clone();
        std::thread::spawn(move || run.run().unwrap_or_else(|e| log!("audio: {}", e.message())));
        Ok(me)
    }

    fn live(&self) -> MutexGuard<'_, Live> {
        self.live.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn push(&self) {
        self.ctx.push(self.state());
    }

    /// Döngü hemen yeniden okusun.
    fn touch(&self) {
        self.dirty.store(true, Relaxed);
        self.stop.wake();
    }

    fn waker(&self) -> devices::Wake {
        let (dirty, stop) = (self.dirty.clone(), self.stop.clone());
        Arc::new(move || {
            dirty.store(true, Relaxed);
            stop.wake();
        })
    }

    fn show(&self, icon: char, color: u32, text: &str) {
        if self.config.with(|c| c.osd) {
            osd::show(icon, color, text);
        }
    }

    /// Aygıtları ve uygulamaları okur.
    fn read(&self, e: &IMMDeviceEnumerator) -> Seen {
        let get = |flow: EDataFlow| {
            devices::list(e, flow).unwrap_or_else(|e| {
                log!("audio: aygıtlar okunamadı: {}", e.message());
                Vec::new()
            })
        };
        let (outs, ins) = (get(eRender), get(eCapture));
        let sessions = apps::sessions(outs.iter().map(|(_, d)| d));
        let found = apps::list(&sessions);
        let only = |l: &[(Device, IMMDevice)]| l.iter().map(|(d, _)| d.clone()).collect::<Vec<_>>();
        let (o, i) = (only(&outs), only(&ins));
        let mut l = self.live();
        let changed = l.outputs != o || l.inputs != i || l.apps != found;
        (l.outputs, l.inputs, l.apps) = (o, i, found);
        Seen { devices: outs.into_iter().chain(ins).collect(), sessions, changed }
    }

    fn sessions(&self) -> Result<Vec<Session>, String> {
        let outs = devices::enumerator().and_then(|e| devices::list(&e, eRender)).map_err(|e| e.message())?;
        Ok(apps::sessions(outs.iter().map(|(_, d)| d)))
    }

    // --- Döngü ---

    fn watching(&self) -> bool {
        self.live().watched.is_some_and(|at| at.elapsed() < Duration::from_secs(8)) && self.ctx.host.visible()
    }

    fn run(&self) -> windows::core::Result<()> {
        let enumerator = devices::enumerator()?;
        let watch = DeviceWatch::new(&enumerator, self.waker())?;
        let mut h = Hands { enumerator, _devices: watch, mic: None, meters: Vec::new(), listen: None, doubt: None };
        let mut last = Instant::now();
        let mut watched = false;
        self.dirty.store(true, Relaxed);
        loop {
            let watching = self.watching();
            // Uygulamaların düzeyi haber vermez: sayfa açıkken ya da beklenen bir şey varken bakılır.
            let every = match () {
                _ if h.doubt.is_some() => Some(Duration::from_millis(300)),
                _ if watching => Some(Duration::from_millis(700)),
                _ if !self.live().pending.is_empty() => Some(Duration::from_secs(3)),
                _ => None,
            };
            let due = every.is_some_and(|e| last.elapsed() >= e) || watching && !watched;
            if self.dirty.swap(false, Relaxed) || due {
                last = Instant::now();
                self.look(&mut h, watching);
            }
            watched = watching;
            self.listen(&mut h, watching);
            if watching {
                self.levels(&h);
            } else {
                h.meters.clear();
            }
            let wait = if watching { Duration::from_millis(33) } else { every.unwrap_or(Duration::from_secs(60)) };
            if !self.stop.wait(wait) {
                return Ok(());
            }
        }
    }

    /// Yeniden okur ve olanlara karşılık verir: kopan çıkış, takılan aygıt, susturulan mikrofon.
    fn look(&self, h: &mut Hands, watching: bool) {
        let (was_out, was_in, was_muted) = {
            let l = self.live();
            (l.outputs.clone(), l.inputs.clone(), l.muted())
        };
        let mut seen = self.read(&h.enumerator);
        let (outputs, inputs, mics_off) = {
            let mut l = self.live();
            // Windows seçileni bildirdi: bundan sonra gerçek varsayılandan devam edilir.
            let actual = [l.output().map(|d| d.id.clone()), l.input().map(|d| d.id.clone())];
            for (c, a) in l.chosen.iter_mut().zip(&actual) {
                c.take_if(|c| Some(&c.0) == a.as_ref());
            }
            (l.outputs.clone(), l.inputs.clone(), l.mics_off)
        };
        let default = |l: &[Device]| l.iter().find(|d| d.default).cloned();

        let now = default(&outputs).map(|d| d.id);
        if let Some(old) = default(&was_out).filter(|d| Some(&d.id) != now.as_ref()) {
            // Windows bazen önce varsayılanı değiştirir, aygıtın durumunu sonra yazar: bir süre bakılır.
            h.doubt = Some((old.id, Instant::now() + Duration::from_millis(1500)));
        }
        if let Some((id, until)) = &h.doubt {
            let gone = !devices::active(id);
            if gone && self.config.with(|c| c.pause) {
                // Medya denetimi bekletir.
                std::thread::spawn(|| media::pause().unwrap_or_else(|e| log!("audio: medya duraklatılamadı: {}", e.message())));
            }
            if gone || Instant::now() > *until {
                h.doubt = None;
            }
        }

        if mics_off {
            for d in inputs.iter().filter(|d| !d.muted && was_in.iter().all(|b| b.id != d.id)) {
                let _ = devices::set_mute(&d.id, true);
            }
        }
        let mic = default(&inputs);
        if h.mic.as_ref().map(|m| &m.id) != mic.as_ref().map(|m| &m.id) {
            h.mic = mic.and_then(|m| MicWatch::new(&m.id, self.waker()));
        } else if let Some(m) = mic.filter(|m| m.muted != was_muted) {
            // Dizüstünün mikrofon tuşu ya da Windows kapattı.
            self.show_mic(m.muted);
        }

        let (was, is): (Vec<_>, Vec<_>) = (was_out.into_iter().chain(was_in).collect(), outputs.into_iter().chain(inputs).collect());
        if let Some(p) = self.config.with(|c| presets::triggered(&c.presets, &was, &is).cloned()) {
            log!("audio: aygıt takıldı, düzen: {}", p.name);
            if let Err(e) = self.apply(p.id, true) {
                log!("audio: {e}");
            }
        }
        self.settle(&seen.sessions);

        if watching {
            h.meters = seen.devices.iter().filter_map(|(d, i)| Some(("device", d.id.clone(), devices::meter(i)?))).collect();
            h.meters.extend(seen.sessions.drain(..).map(|s| ("app", s.key, s.meter)));
        }
        if seen.changed && self.ctx.host.visible() {
            self.push();
        }
    }

    /// Mikrofon denemesi: sayfa kapanınca kendiliğinden biter.
    fn listen(&self, h: &mut Hands, watching: bool) {
        let mut l = self.live();
        if !watching {
            l.listening = None;
        }
        if h.listen.as_ref().map(|(id, _)| id) == l.listening.as_ref() {
            return;
        }
        h.listen = l.listening.clone().and_then(|id| match devices::listen(&id) {
            Ok(c) => Some((id, c)),
            Err(e) => {
                log!("audio: mikrofon dinlenemedi: {}", e.message());
                l.listening = None;
                None
            }
        });
    }

    fn levels(&self, h: &Hands) {
        let mut out = json!({ "device": {}, "app": {} });
        for (kind, id, meter) in &h.meters {
            let peak = unsafe { meter.GetPeakValue() }.unwrap_or(0.0) as f64;
            if peak > 0.001 {
                let slot = &mut out[*kind][id];
                *slot = json!((slot.as_f64().unwrap_or(0.0).max(peak) * 1000.0).round() / 1000.0);
            }
        }
        self.ctx.emit("levels", out);
    }

    // --- İşler ---

    fn choose(&self, id: &str) -> Result<(), String> {
        devices::set_default(id, if self.config.with(|c| c.calls) { Use::Media } else { Use::All })
    }

    /// Listedeki bir sonraki aygıta geçer.
    fn next(&self, flow: EDataFlow) -> Result<(), String> {
        let skip = self.config.with(|c| c.skip.clone());
        let device = {
            let mut l = self.live();
            let (i, list) = if flow == eRender { (0, &l.outputs) } else { (1, &l.inputs) };
            let recent = l.chosen[i].as_ref().filter(|(_, at)| at.elapsed() < Duration::from_secs(2)).map(|c| c.0.clone());
            let current = recent.or_else(|| list.iter().find(|d| d.default).map(|d| d.id.clone()));
            let next = following(list, current.as_deref(), &skip).cloned().ok_or(t!("no device", "aygıt yok"))?;
            l.chosen[i] = Some((next.id.clone(), Instant::now()));
            next
        };
        self.choose(&device.id)?;
        self.show(if flow == eRender { ICON_OUT } else { ICON_MIC }, BLUE, &device.name);
        Ok(())
    }

    /// Bütün mikrofonlar: hangi uygulama hangisini seçmiş olursa olsun ses gitmez.
    fn mute_mics(&self, mute: bool) -> Result<(), String> {
        let ids: Vec<String> = {
            let mut l = self.live();
            l.mics_off = mute;
            l.inputs.iter_mut().for_each(|d| d.muted = mute);
            l.inputs.iter().map(|d| d.id.clone()).collect()
        };
        ids.iter().try_for_each(|id| devices::set_mute(id, mute))
    }

    fn show_mic(&self, muted: bool) {
        match muted {
            true => self.show(ICON_MIC_OFF, RED, t!("Microphone off", "Mikrofon kapalı")),
            false => self.show(ICON_MIC, GREEN, t!("Microphone on", "Mikrofon açık")),
        }
    }

    fn mute_output(&self) -> Result<(), String> {
        let d = self.live().output().cloned().ok_or(t!("no output", "çıkış yok"))?;
        devices::set_mute(&d.id, !d.muted)?;
        match d.muted {
            true => self.show(ICON_OUT, GREEN, t!("Sound on", "Ses açık")),
            false => self.show(ICON_OUT_OFF, RED, t!("Sound off", "Ses kapalı")),
        }
        Ok(())
    }

    fn mute_front(&self) -> Result<(), String> {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid)) };
        let key = apps::process_path(pid).map(|p| apps::key_of(&p)).unwrap_or_default();
        let sessions = self.sessions()?;
        let Some(a) = apps::list(&sessions).into_iter().find(|a| a.key == key) else {
            self.show(ICON_OUT_OFF, BLUE, t!("This app makes no sound", "Bu uygulama ses çıkarmıyor"));
            return Ok(());
        };
        apps::set(&sessions, &key, None, Some(!a.muted));
        match a.muted {
            true => self.show(ICON_OUT, GREEN, &format!("{}: {}", a.name, t!("on", "açık"))),
            false => self.show(ICON_OUT_OFF, RED, &format!("{}: {}", a.name, t!("muted", "susturuldu"))),
        }
        Ok(())
    }

    // --- Düzenler ---

    /// Düzeni uygular; bağlı olmayan aygıtların adlarını döndürür, gerisi yine uygulanır.
    fn apply(&self, id: u64, show: bool) -> Result<Vec<String>, String> {
        let p = self.config.with(|c| c.presets.iter().find(|p| p.id == id).cloned()).ok_or(t!("this preset is gone", "bu düzen artık yok"))?;
        let (outputs, inputs) = {
            let l = self.live();
            (l.outputs.clone(), l.inputs.clone())
        };
        let mut missing = Vec::new();
        for (want, list) in [(&p.output, &outputs), (&p.input, &inputs)] {
            let Some(want) = want else { continue };
            match devices::find(list, want) {
                Some(d) if d.default => {}
                Some(d) => self.choose(&d.id)?,
                None => missing.push(want.name.clone()),
            }
        }
        let target = match &p.output {
            Some(w) => devices::find(&outputs, w),
            None => outputs.iter().find(|d| d.default),
        };
        if let (Some(level), Some(d)) = (p.output_level, target) {
            devices::set_level(&d.id, level)?;
        }
        self.live().pending = p.apps;
        self.settle(&self.sessions()?);
        self.touch();
        if show {
            let text = if missing.is_empty() { p.name } else { format!("{} · {}: {}", p.name, t!("not connected", "takılı değil"), missing.join(", ")) };
            self.show(ICON_PRESET, BLUE, &text);
        }
        Ok(missing)
    }

    /// Düzende bekleyen uygulamalardan açılmış olanlara düzeylerini verir.
    fn settle(&self, sessions: &[Session]) {
        let mut pending = std::mem::take(&mut self.live().pending);
        pending.retain(|a| !self.set_app(sessions, a));
        self.live().pending.extend(pending);
    }

    fn set_app(&self, sessions: &[Session], a: &AppLevel) -> bool {
        if !apps::set(sessions, &a.key, Some(a.level), Some(a.muted)) {
            return false;
        }
        if self.routing && a.key != apps::SYSTEM {
            let want = a.output.as_ref().and_then(|w| devices::find(&self.live().outputs, w).map(|d| d.id.clone()));
            if let Err(e) = apps::send_to(sessions, &a.key, want.as_deref()) {
                log!("audio: {}: {e}", a.name);
            }
        }
        true
    }

    fn capture(&self, p: &mut Preset) {
        let l = self.live();
        presets::capture(p, &l.outputs, &l.inputs, &l.apps);
    }

    /// Düzenleri değiştirir; kısayol ve tepsi listesi de yenilenir.
    fn edit(&self, f: impl FnOnce(&mut Vec<Preset>)) {
        self.config.update(|c| f(&mut c.presets));
        self.ctx.host.actions_changed();
    }
}

/// Listede `current`'tan sonra gelen; atlananlar sayılmaz.
fn following<'a>(list: &'a [Device], current: Option<&str>, skip: &[String]) -> Option<&'a Device> {
    let at = list.iter().position(|d| Some(d.id.as_str()) == current).map_or(0, |i| i + 1);
    let mut order = list.iter().cycle().skip(at).take(list.len());
    order.find(|d| !skip.contains(&d.id)).or(list.first())
}

impl Module for Audio {
    fn state(&self) -> Value {
        let c = self.config.get();
        let l = self.live();
        let active: Vec<u64> = c.presets.iter().filter(|p| presets::matches(p, &l.outputs, &l.inputs, &l.apps)).map(|p| p.id).collect();
        json!({
            "outputs": l.outputs,
            "inputs": l.inputs,
            "apps": l.apps,
            "listening": l.listening,
            "waiting": l.pending.iter().map(|a| &a.name).collect::<Vec<_>>(),
            "routing": self.routing,
            "active": active,
            "config": c,
        })
    }

    fn call(&self, method: &str, args: Value) -> Result<Value, String> {
        let id = || arg::<String>(args["id"].clone());
        let number = || arg::<u64>(args["id"].clone());
        match method {
            // Sayfa birkaç saniyede bir söyler; söylemez olunca ölçerler durur.
            "watch" => {
                let on = args["on"].as_bool().unwrap_or(false);
                self.live().watched = on.then(Instant::now);
                self.stop.wake();
                return Ok(Value::Null);
            }
            "listen" => self.live().listening = arg(args["id"].clone())?,
            "default" if args["calls"] == true => devices::set_default(&id()?, Use::Calls)?,
            "default" => self.choose(&id()?)?,
            // Kaydırıcı sürüklenirken sık gelir: durum, döngü okuyunca gider.
            "level" => {
                devices::set_level(&id()?, arg(args["level"].clone())?)?;
                self.touch();
                return Ok(Value::Null);
            }
            "mute" => {
                let (id, mute) = (id()?, args["muted"].as_bool().unwrap_or(true));
                devices::set_mute(&id, mute)?;
                let mut l = self.live();
                if let Some(d) = l.inputs.iter_mut().find(|d| d.id == id) {
                    d.muted = mute;
                    l.mics_off &= mute;
                }
            }
            "app" => {
                let key: String = arg(args["key"].clone())?;
                self.live().pending.retain(|p| p.key != key);
                if !apps::set(&self.sessions()?, &key, arg(args["level"].clone())?, arg(args["muted"].clone())?) {
                    return Err(t!("this app is closed", "bu uygulama kapanmış").into());
                }
                self.touch();
                return Ok(Value::Null);
            }
            "app_output" => {
                let (key, output): (String, Option<String>) = (arg(args["key"].clone())?, arg(args["output"].clone())?);
                apps::send_to(&self.sessions()?, &key, output.as_deref())?;
            }
            "icon" => return Ok(json!(apps::icon(&arg::<String>(args["path"].clone())?))),
            "next_output" => self.next(eRender)?,
            "next_input" => self.next(eCapture)?,
            "mute_mics" => {
                let mute = !self.live().muted();
                self.mute_mics(mute)?;
                self.show_mic(mute);
            }
            "mute_output" => self.mute_output()?,
            "mute_front" => self.mute_front()?,
            "preset" => return self.apply(number()?, args["quiet"] != true).map(|missing| json!(missing)),
            "preset_new" => {
                let id = self.config.with(|c| c.presets.iter().map(|p| p.id).max().unwrap_or(0) + 1);
                let mut p = Preset { id, name: arg(args["name"].clone())?, ..Default::default() };
                self.capture(&mut p);
                self.edit(|l| l.push(p));
            }
            "preset_capture" => {
                let id = number()?;
                self.edit(|l| l.iter_mut().filter(|p| p.id == id).for_each(|p| self.capture(p)));
            }
            "preset_set" => {
                let new: Preset = arg(args["preset"].clone())?;
                self.edit(|l| l.iter_mut().filter(|p| p.id == new.id).for_each(|p| *p = new.clone()));
            }
            "preset_delete" => {
                let id = number()?;
                self.edit(|l| l.retain(|p| p.id != id));
            }
            "config" => {
                self.config.patch(args)?;
            }
            _ => return Err(format!("{method}?")),
        }
        self.touch();
        self.push();
        Ok(Value::Null)
    }

    /// Seçilen aygıtlar ve düzeyler Windows'un ayarıdır: modül kapanınca olduğu gibi kalır.
    fn stop(&self) {
        self.stop.stop();
    }

    fn summary(&self) -> Option<Summary> {
        let l = self.live();
        let Some(out) = l.output() else { return Summary::new(t!("No output", "Çıkış yok"), "", Tone::Warn) };
        let mic = match l.input() {
            None => t!("no microphone", "mikrofon yok"),
            Some(d) if d.muted => t!("microphone off", "mikrofon kapalı"),
            Some(_) => t!("microphone on", "mikrofon açık"),
        };
        let level = if out.muted { t!("muted", "sessiz").to_string() } else { format!("%{:.0}", out.level * 100.0) };
        Summary::new(out.name.clone(), format!("{level} · {mic}"), Tone::Plain)
    }

    fn actions(&self) -> Vec<Action> {
        let act = |method, en, tr, tray| Action { method, args: json!({}), title: Text::new(en, tr), tray };
        let mut list = vec![
            act("next_output", "Sound: next output", "Ses: sonraki çıkış", true),
            act("next_input", "Sound: next microphone", "Ses: sonraki mikrofon", false),
            act("mute_mics", "Sound: microphones on/off", "Ses: mikrofonları aç/kapat", true),
            act("mute_output", "Sound: output on/off", "Ses: çıkışı aç/kapat", false),
            act("mute_front", "Sound: mute the app in front", "Ses: öndeki uygulamayı sustur", false),
        ];
        list.extend(self.config.get().presets.into_iter().map(|p| Action {
            method: "preset",
            args: json!({ "id": p.id }),
            title: Text::named(format!("Sound preset: {}", p.name), format!("Ses düzeni: {}", p.name)),
            tray: true,
        }));
        list
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn siradaki_aygit() {
        let d = |id: &str| Device { id: id.into(), name: id.into(), role: String::new(), kind: "line", default: false, calls: false, level: 1.0, muted: false };
        let list = [d("a"), d("b"), d("c")];
        let next = |now: Option<&str>, skip: &[&str]| following(&list, now, &skip.iter().map(|s| s.to_string()).collect::<Vec<_>>()).unwrap().id.clone();
        assert_eq!(next(Some("a"), &[]), "b");
        assert_eq!(next(Some("c"), &[]), "a");
        assert_eq!(next(Some("a"), &["b"]), "c");
        assert_eq!(next(Some("b"), &["a", "c"]), "b");
        assert_eq!(next(None, &[]), "a");
        assert!(following(&[], None, &[]).is_none());
    }
}
