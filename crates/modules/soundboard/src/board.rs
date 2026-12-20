//! Panelin kendisi: sesler, çalma, son saniyeler, kısayollar ve mikrofon bir arada.

use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::Duration;

use windows::Win32::UI::Shell::{FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, SHFILEOPSTRUCTW, SHFileOperationW};
use windows::core::PCWSTR;

use crate::clip::Clipper;
use crate::engine::{Engine, Talk};
use crate::mic::{self, Auto, Link, Mic};
use crate::sounds::{self, CLIP, Config, STOP, Sound};
use crate::{decode, dialog, install, monitor, myinstants};
use winloom_core::hotkey::{self, Callback};
use winloom_core::module::Stopper;
use winloom_core::time::Local;
use winloom_core::{Action, Ctx, Module, Store, Summary, Text, Tone, arg, http, log, osd, t, win};

const ICON_CLIP: char = '\u{E81C}';
const ICON_BAD: char = '\u{E7BA}';
const AMBER: u32 = 0xfbbf24;
const GREY: u32 = 0x8b8b93;
const RED: u32 = 0xff7d72;

#[derive(Default)]
struct Live {
    mic: Mic,
    auto: Auto,
    outputs: Vec<(String, String)>,
    /// Alınamayan kısayollar: kimlik → neden.
    errors: BTreeMap<u64, String>,
}

pub struct Board {
    ctx: Ctx,
    config: Store<Config>,
    live: Mutex<Live>,
    engine: Mutex<Engine>,
    clipper: Mutex<Option<Clipper>>,
    talk: Talk,
    stop: Arc<Stopper>,
    me: Weak<Board>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Çalanlar değişince: sayfa yenilenir, bas-konuş tuşu basılır ya da bırakılır.
fn on_change(me: &Weak<Board>) -> impl Fn(Option<String>) + Send + 'static {
    let me = me.clone();
    move |error| {
        let Some(b) = me.upgrade() else { return };
        let playing = !lock(&b.engine).player.playing().is_empty();
        b.talk.hold(&if playing { b.config.with(|c| c.talk_key.clone()) } else { String::new() });
        if let Some(e) = error {
            b.complain(&e);
        }
        b.push();
    }
}

impl Board {
    pub fn start(ctx: Ctx) -> Result<Arc<dyn Module>, String> {
        let _ = std::fs::remove_dir_all(preview_dir());
        let fresh = !ctx.dir.join("settings.json").exists();
        let config: Store<Config> = ctx.store("settings");
        if fresh && let Some(old) = sounds::import_old(&ctx.dir.join("sounds")) {
            config.set(old);
        }
        let b = Arc::new_cyclic(|me| Board {
            engine: Mutex::new(Engine::start(&config.get(), on_change(me))),
            config,
            live: Mutex::default(),
            clipper: Mutex::default(),
            talk: Talk::default(),
            stop: Stopper::new(),
            me: me.clone(),
            ctx,
        });
        b.record();
        b.bind();
        let watch = b.clone();
        std::thread::spawn(move || {
            while {
                watch.look();
                watch.stop.wait(Duration::from_secs(if watch.ctx.host.visible() { 2 } else { 20 }))
            } {}
        });
        Ok(b)
    }

    fn dir(&self) -> PathBuf {
        self.ctx.dir.join("sounds")
    }

    fn push(&self) {
        if self.ctx.host.visible() {
            self.ctx.push(self.state());
        }
    }

    /// Kısayolla yapılan işin hatası: sayfa görünmüyorsa ekranda.
    fn complain(&self, e: &str) {
        match self.ctx.host.visible() {
            true => self.ctx.emit("error", json!(e)),
            false => osd::show(ICON_BAD, RED, e),
        }
    }

    // --- Çalma ---

    fn play(&self, id: u64) -> Result<(), String> {
        let c = self.config.get();
        let s = c.find(id).ok_or(t!("this sound is gone", "bu ses artık yok"))?;
        lock(&self.engine).player.play(c.play(s, &self.dir()), c.again, !c.together);
        Ok(())
    }

    fn silence(&self, id: Option<u64>) {
        lock(&self.engine).player.stop(id);
    }

    /// Efekt kuruldu ya da kaldırıldı: ortak belleğe ya da süreç içi belleğe geçer.
    fn reopen(&self) {
        let mut e = lock(&self.engine);
        if e.shared != install::present() {
            self.talk.hold("");
            *e = Engine::start(&self.config.get(), on_change(&self.me));
        }
    }

    // --- Son saniyeler ---

    /// Dinleyiciyi ayara uydurur.
    fn record(&self) {
        let want = self.config.with(|c| c.clip.then_some(c.seconds.clamp(5, 60)));
        let mut c = lock(&self.clipper);
        if c.as_ref().map(|c| c.seconds) != want {
            *c = want.map(Clipper::start);
        }
    }

    fn clip(&self) -> Result<(), String> {
        let now = Local::now();
        let name = format!("{} {:02}.{:02}.{:02}", t!("Clip", "Klip"), now.hour, now.minute, now.second);
        let path = sounds::free_path(&self.dir(), &name, "wav");
        let saved = match lock(&self.clipper).as_ref() {
            Some(c) => c.save(&path).map(|s| (s, c.seconds)),
            None => return Err(t!("remembering the last seconds is off", "son saniyeleri hatırlama kapalı").into()),
        };
        match saved {
            Ok((Some(secs), _)) => {
                self.add(&[path], "")?;
                osd::show(ICON_CLIP, AMBER, &format!("{} · {:.0} {}", t!("Clip added", "Klip eklendi"), secs.max(1.0), t!("s", "sn")));
            }
            Ok((None, n)) => osd::show(ICON_CLIP, GREY, &t!(format!("Nothing heard in the last {n} seconds"), format!("Son {n} saniyede ses yok"))),
            Err(e) => return Err(format!("{}: {e}", t!("the clip could not be saved", "klip kaydedilemedi"))),
        }
        Ok(())
    }

    // --- Kısayollar ---

    fn bind(&self) {
        let c = self.config.get();
        let mut all = vec![(STOP, c.stop_key)];
        if c.clip {
            all.push((CLIP, c.clip_key));
        }
        all.extend(c.sounds.into_iter().map(|s| (s.id, s.key)));
        all.retain(|(_, k)| !k.is_empty());
        let keys = all.iter().map(|(id, k)| (k.clone(), self.pressed(*id))).collect();
        let errors = all.iter().zip(hotkey::set("soundboard", keys)).filter_map(|((id, _), e)| Some((*id, e?))).collect();
        lock(&self.live).errors = errors;
    }

    fn pressed(&self, id: u64) -> Callback {
        let me = self.me.clone();
        Arc::new(move || {
            let Some(b) = me.upgrade() else { return };
            match id {
                STOP => b.silence(None),
                // Dosya yazar ve tanır: kısayolları dinleyen iş parçacığını bekletmesin.
                CLIP => {
                    std::thread::spawn(move || b.clip().unwrap_or_else(|e| b.complain(&e)));
                }
                _ => b.play(id).unwrap_or_else(|e| b.complain(&e)),
            }
        })
    }

    // --- Liste ---

    /// Dosyaları (klasörse içindekileri) ekler; eklenemeyenlerin nedenlerini döndürür.
    fn add(&self, paths: &[PathBuf], category: &str) -> Result<Value, String> {
        let files = paths.iter().flat_map(|p| match std::fs::read_dir(p) {
            Ok(d) => {
                let mut l: Vec<PathBuf> = d.flatten().map(|e| e.path()).filter(|p| sounds::is_audio(p)).collect();
                l.sort();
                l
            }
            Err(_) => vec![p.clone()],
        });
        let (mut ids, mut errors) = (Vec::new(), Vec::new());
        for f in files {
            match sounds::import(&self.dir(), &f, &sounds::stem(&f)) {
                Ok(s) => ids.push(self.config.update(|c| c.push(Sound { category: category.into(), ..s }))),
                Err(e) => errors.push(e),
            }
        }
        if !ids.is_empty() {
            self.ctx.host.actions_changed();
        }
        self.push();
        match errors.first() {
            Some(e) if ids.is_empty() => Err(e.clone()),
            _ => Ok(json!({ "added": ids, "errors": errors })),
        }
    }

    fn delete(&self, id: u64) {
        self.silence(Some(id));
        let Some(s) = self.config.with(|c| c.find(id).cloned()) else { return };
        self.config.update(|c| c.sounds.retain(|s| s.id != id));
        self.bind();
        self.ctx.host.actions_changed();
        // Çalıyorduysa dosya bir an daha açık kalır.
        let path = self.dir().join(&s.file);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            recycle(&path);
        });
    }

    /// Sayfanın değiştirebildiği alanlar.
    fn edit(&self, args: Value) -> Result<(), String> {
        #[derive(Deserialize)]
        struct Edit {
            id: u64,
            name: Option<String>,
            category: Option<String>,
            volume: Option<f32>,
            start: Option<f64>,
            end: Option<f64>,
            looped: Option<bool>,
        }
        let e: Edit = arg(args)?;
        let renamed = self.config.update(|c| {
            let Some(s) = c.sounds.iter_mut().find(|s| s.id == e.id) else { return false };
            let name = e.name.map(|n| n.trim().to_string()).filter(|n| !n.is_empty() && *n != s.name);
            let renamed = name.is_some();
            s.name = name.unwrap_or(std::mem::take(&mut s.name));
            s.category = e.category.unwrap_or(std::mem::take(&mut s.category));
            s.volume = e.volume.unwrap_or(s.volume).clamp(0.0, 2.0);
            s.start = e.start.unwrap_or(s.start).max(0.0);
            s.end = e.end.unwrap_or(s.end).max(0.0);
            s.looped = e.looped.unwrap_or(s.looped);
            renamed
        });
        if renamed {
            self.ctx.host.actions_changed();
        }
        Ok(())
    }

    /// Kategoriyi yeniden adlandırır; `to` boşsa siler. Sesler kalır.
    fn category(&self, name: &str, to: &str) {
        self.config.update(|c| {
            match c.categories.iter().position(|x| x == name) {
                Some(i) if to.is_empty() || c.categories.iter().any(|x| x == to) => {
                    c.categories.remove(i);
                }
                Some(i) => c.categories[i] = to.into(),
                None if !to.is_empty() && !c.categories.iter().any(|x| x == to) => c.categories.push(to.into()),
                None => {}
            }
            c.sounds.iter_mut().filter(|s| !name.is_empty() && s.category == name).for_each(|s| s.category = to.into());
        });
    }

    // --- Mikrofon ---

    /// Mikrofonun durumunu okur; efekt yeni mikrofona takılı değilse kendiliğinden takar.
    fn look(&self) {
        let bus = lock(&self.engine).bus;
        let (mic, outputs) = (Mic::read(bus), monitor::outputs());
        let mut l = lock(&self.live);
        let mic = Mic { busy: l.mic.busy, ..mic };
        let changed = l.mic != mic || l.outputs != outputs;
        (l.mic, l.outputs) = (mic, outputs);
        let mic = l.mic.clone();
        let due = l.auto.due(&mic);
        drop(l);
        if due {
            log!("ses paneli: {} bağlı değil, görev çalıştırılıyor", mic.name);
            let done = self.busy(mic::attach_quietly);
            if let Err(e) = done {
                log!("ses paneli: görevle bağlanılamadı: {e}");
                lock(&self.live).auto.block();
            }
        } else if changed {
            self.push();
        }
    }

    /// Uzun süren kurulum işi: sürerken sayfa bunu gösterir, bitince durum yeniden okunur.
    fn busy<T>(&self, f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
        lock(&self.live).mic.busy = true;
        self.push();
        let r = f();
        lock(&self.live).mic.busy = false;
        self.reopen();
        self.look();
        self.push();
        r
    }

    // --- Myinstants ---

    /// Sesi önbelleğe indirir; daha önce indirildiyse onu verir.
    fn fetch(&self, url: &str) -> Result<PathBuf, String> {
        let path = preview_dir().join(format!("{}.mp3", &http::sha256(url.as_bytes())[..16]));
        if !path.is_file() {
            let data = myinstants::download(url)?;
            std::fs::create_dir_all(preview_dir()).and_then(|_| std::fs::write(&path, data)).map_err(|e| e.to_string())?;
        }
        Ok(path)
    }
}

/// Yalnızca dinlemek için indirilenler: geçici klasörde, her açılışta boşalır.
fn preview_dir() -> PathBuf {
    std::env::temp_dir().join("winloom-onizleme")
}

/// Geri dönüşüm kutusuna atar: klibin başka kopyası olmayabilir.
fn recycle(path: &Path) {
    let mut from = win::wide(path);
    from.push(0);
    let flags = FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI;
    let mut op = SHFILEOPSTRUCTW { wFunc: FO_DELETE, pFrom: PCWSTR(from.as_ptr()), fFlags: flags.0 as u16, ..Default::default() };
    let code = unsafe { SHFileOperationW(&mut op) };
    if code != 0 {
        log!("ses paneli: {} silinemedi: {code}", path.display());
    }
}

impl Module for Board {
    fn state(&self) -> Value {
        let playing: Vec<Value> = lock(&self.engine).player.playing().iter().map(|p| json!({ "id": p.id, "elapsed": p.started.elapsed().as_secs_f64(), "length": p.length })).collect();
        let l = lock(&self.live);
        json!({
            "config": self.config.get(),
            "playing": playing,
            "mic": l.mic,
            "outputs": l.outputs,
            "errors": l.errors,
        })
    }

    fn call(&self, method: &str, args: Value) -> Result<Value, String> {
        let id = || arg::<u64>(args["id"].clone());
        let text = |k: &str| args[k].as_str().unwrap_or_default().trim().to_string();
        match method {
            "play" => return self.play(id()?).map(|_| Value::Null),
            "stop" => {
                self.silence(Some(id()?));
                return Ok(Value::Null);
            }
            "stop_all" => {
                self.silence(None);
                return Ok(Value::Null);
            }
            "clip" => self.clip()?,
            "add" => return self.add(&dialog::pick()?, &text("category")),
            "drop" => return self.add(&arg::<Vec<PathBuf>>(args["paths"].clone())?, &text("category")),
            "set" => self.edit(args)?,
            "delete" => self.delete(id()?),
            "reorder" => {
                let (id, before) = (id()?, arg(args["before"].clone())?);
                self.config.update(|c| c.reorder(id, before));
            }
            "key" => {
                let (id, key) = (id()?, text("key"));
                self.config.update(|c| c.bind(id, &key));
                self.bind();
            }
            "category" => self.category(&text("name"), &text("to")),
            "shape" => {
                let s = self.config.with(|c| c.find(args["id"].as_u64().unwrap_or(0)).cloned()).ok_or(t!("this sound is gone", "bu ses artık yok"))?;
                return Ok(winloom_core::json(&decode::shape(&self.dir().join(&s.file))?));
            }
            "search" => return Ok(winloom_core::json(&myinstants::search(&text("query"))?)),
            "preview" => return Ok(json!(self.ctx.host.asset(&self.fetch(&text("url"))?))),
            "take" => {
                let s = sounds::import(&self.dir(), &self.fetch(&text("url"))?, &text("name"))?;
                self.config.update(|c| c.push(Sound { category: text("category"), ..s }));
                self.ctx.host.actions_changed();
            }
            "folder" => {
                std::fs::create_dir_all(self.dir()).map_err(|e| e.to_string())?;
                win::open(&self.dir().to_string_lossy())?;
            }
            "look" => self.look(),
            "connect" => {
                lock(&self.live).auto.reset();
                self.busy(mic::connect)?;
            }
            "remove" => {
                self.silence(None);
                self.busy(mic::remove)?;
            }
            "test" => {
                self.silence(None);
                let bus = lock(&self.engine).bus;
                return Ok(json!(mic::test(bus)?));
            }
            "config" => {
                let c = self.config.patch(args)?;
                lock(&self.engine).set(&c);
                self.record();
                self.bind();
            }
            _ => return Err(format!("{method}?")),
        }
        self.push();
        Ok(Value::Null)
    }

    /// Mikrofondaki efekt kalır (kaldırmak yönetici izni ister); sesler gelmeyince hiçbir şey karıştırmaz.
    fn stop(&self) {
        self.stop.stop();
        hotkey::clear("soundboard");
        self.silence(None);
        self.talk.hold("");
        *lock(&self.clipper) = None;
    }

    fn summary(&self) -> Option<Summary> {
        let l = lock(&self.live);
        let (detail, tone) = match l.mic.link {
            _ if l.mic.busy => (t!("Connecting…", "Bağlanıyor…"), Tone::Plain),
            Link::Missing => (t!("No microphone", "Mikrofon yok"), Tone::Warn),
            Link::Attached => (t!("Connected to the microphone", "Mikrofona bağlı"), Tone::Good),
            Link::Detached => (t!("Not connected to the microphone", "Mikrofona bağlı değil"), Tone::Plain),
        };
        let n = self.config.with(|c| c.sounds.len());
        Summary::new(t!(format!("{n} sounds"), format!("{n} ses")), detail, tone)
    }

    fn actions(&self) -> Vec<Action> {
        let mut list = vec![
            Action { method: "stop_all", args: json!({}), title: Text::new("Soundboard: stop all", "Ses paneli: hepsini durdur"), tray: true },
            Action { method: "clip", args: json!({}), title: Text::new("Soundboard: add the last seconds", "Ses paneli: son saniyeleri ekle"), tray: false },
        ];
        list.extend(self.config.get().sounds.into_iter().map(|s| Action {
            method: "play",
            args: json!({ "id": s.id }),
            title: Text::named(format!("Soundboard: {}", s.name), format!("Ses paneli: {}", s.name)),
            tray: false,
        }));
        list
    }
}
