//! Ekran görüntüsü: ekran donar (`veil`), üstünde alan seçilip çizilir (`ui/src/windows/shot.svelte`); sonuç
//! panoya, dosyaya ya da ekrana iğnelenmiş küçük bir pencereye (`pin.svelte`) gider.

mod grab;
mod out;
mod picture;
mod veil;

use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::*;
use picture::Picture;
use winloom_core::{Action, Ctx, Def, Module, Store, Summary, Text, Tone, WindowSpec, arg, log, t};

pub static MODULE: Def = Def { id: "screenshot", create, keys: &[("area", "PrintScreen")], ..Def::BASE };

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Config {
    /// Boşsa Resimler\Ekran görüntüleri.
    folder: Option<PathBuf>,
    /// Kopyalanan görüntü klasöre de yazılsın.
    always_save: bool,
    /// Kaydedilen görüntü panoya da konsun.
    always_copy: bool,
    cursor: bool,
    notify: bool,
    /// Çekmeden önce beklenen saniye (menü açmaya yetsin diye).
    delay: u32,
    /// Çizim araçlarının son hâli; biçimini arayüz bilir.
    tools: Value,
}

impl Default for Config {
    fn default() -> Self {
        Config { folder: None, always_save: false, always_copy: true, cursor: false, notify: true, delay: 0, tools: Value::Null }
    }
}

struct Pin {
    file: PathBuf,
    hwnd: isize,
    size: (i32, i32),
}

/// Donmuş ekran.
struct Frozen {
    scene: grab::Scene,
    frame: Arc<grab::Frame>,
    file: PathBuf,
    /// Dosya yazıldı mı.
    written: bool,
    /// Seçimden önce öndeki pencere: bitince ona dönülür.
    front: isize,
}

struct Shots {
    ctx: Ctx,
    config: Store<Config>,
    /// Seçim sürerken dolu.
    scene: Mutex<Option<Frozen>>,
    veil: Mutex<Option<Arc<veil::Veil>>>,
    /// Seçim sayfasının penceresi ve en son konduğu yer.
    window: Mutex<(isize, grab::Area)>,
    stopped: AtomicBool,
    /// Son seçilen alan: aynısını yeniden çekmek için.
    last: Mutex<Option<grab::Area>>,
    pins: Mutex<BTreeMap<String, Pin>>,
    number: AtomicU32,
}

fn create(ctx: Ctx) -> Result<Arc<dyn Module>, String> {
    let shots = Arc::new(Shots {
        config: ctx.store("config"),
        scene: Mutex::default(),
        veil: Mutex::default(),
        window: Mutex::default(),
        stopped: AtomicBool::new(false),
        last: Mutex::default(),
        pins: Mutex::default(),
        number: AtomicU32::new(0),
        ctx,
    });
    // Seçim sayfası önceden hazırlanır ki ilk basışta beklenmesin; açılışın kalabalığına girmesin.
    let me = shots.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(3));
        if me.stopped.load(Relaxed) {
            return;
        }
        let scene = grab::scene();
        if let Err(e) = me.veil().and_then(|_| me.prepare(&scene)) {
            log!("ekran görüntüsü hazırlanamadı: {e}");
        }
        // İlk kopya sürücüyü uyandırır; o da şimdi olsun.
        let _ = grab::Frame::take(&scene, false);
    });
    Ok(shots)
}

impl Shots {
    fn folder(&self) -> PathBuf {
        self.config.with(|c| c.folder.clone()).unwrap_or_else(|| out::pictures().join(t!("Screenshots", "Ekran görüntüleri")))
    }

    /// Geçici dosya: webview görüntüyü buradan okur.
    fn temp(&self, kind: &str, ext: &str) -> PathBuf {
        let dir = self.ctx.dir.join("gecici");
        let _ = std::fs::create_dir_all(&dir);
        dir.join(format!("{kind}-{}-{}.{ext}", std::process::id(), self.number.fetch_add(1, Relaxed)))
    }

    fn veil(&self) -> Result<Arc<veil::Veil>, String> {
        let mut v = self.veil.lock().unwrap();
        if v.is_none() {
            *v = Some(Arc::new(veil::Veil::new()?));
        }
        Ok(v.clone().unwrap())
    }

    /// Seçim sayfasını ekranların üstüne, örtülü olarak yerleştirir. Yeri değişmediyse hiçbir şey yapmaz.
    fn prepare(&self, s: &grab::Scene) -> Result<isize, String> {
        let mut w = self.window.lock().unwrap();
        let place = [s.origin.0, s.origin.1, s.size.0, s.size.1];
        if w.0 != 0 && w.1 == place && unsafe { IsWindow(Some(HWND(w.0 as *mut _))) }.as_bool() {
            return Ok(w.0);
        }
        let spec = WindowSpec { label: "shot".into(), view: "shot", x: place[0], y: place[1], w: place[2] as u32, h: place[3] as u32, topmost: true, focusable: true, visible: false };
        let h = self.ctx.host.open_window(spec)?;
        veil::ready(h);
        *w = (h, place);
        Ok(h)
    }

    /// Ekranı dondurur: görüntü ve seçim sayfası birlikte belirir, sayfa pikselleri sonradan okur.
    fn freeze(&self) -> Result<(), String> {
        let c = self.config.get();
        if c.delay > 0 && self.scene.lock().unwrap().is_none() {
            std::thread::sleep(Duration::from_secs(c.delay.min(30) as u64));
        }
        let at = Instant::now();
        let mut slot = self.scene.lock().unwrap();
        if slot.is_some() {
            return Ok(());
        }
        let front = unsafe { GetForegroundWindow() }.0 as isize;
        let scene = grab::scene();
        let frame = Arc::new(grab::Frame::take(&scene, c.cursor)?);
        let taken = at.elapsed();
        let file = self.temp("ekran", "bmp");
        *slot = Some(Frozen { scene: scene.clone(), frame: frame.clone(), file: file.clone(), written: false, front });
        drop(slot);
        let shown = || -> Result<(), String> {
            self.veil()?.show(&scene, frame.clone());
            let h = self.prepare(&scene)?;
            self.ctx.emit("frozen", self.frozen());
            unsafe {
                let _ = SetWindowPos(HWND(h as *mut _), Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                veil::cloak(h, false);
            }
            veil::focus(h);
            Ok(())
        };
        shown().inspect_err(|_| self.thaw())?;
        let took = at.elapsed();
        if took > Duration::from_millis(250) {
            log!("ekran görüntüsü geç açıldı: {} ms (kopya {} ms)", took.as_millis(), taken.as_millis());
        }
        grab::write_bmp(&file, &frame).map_err(|e| e.to_string())?;
        // Bu arada vazgeçildiyse dosya da gider.
        let mut slot = self.scene.lock().unwrap();
        if let Some(f) = slot.as_mut().filter(|f| f.file == file) {
            f.written = true;
            drop(slot);
            self.ctx.emit("pixels", json!(self.ctx.host.asset(&file)));
        } else {
            let _ = std::fs::remove_file(&file);
        }
        Ok(())
    }

    fn frozen(&self) -> Value {
        match self.scene.lock().unwrap().as_ref() {
            Some(f) => json!({ "url": f.written.then(|| self.ctx.host.asset(&f.file)), "scene": f.scene, "tools": self.config.with(|c| c.tools.clone()) }),
            None => Value::Null,
        }
    }

    fn thaw(&self) {
        let h = self.window.lock().unwrap().0;
        if h != 0 {
            veil::cloak(h, true);
        }
        if let Some(v) = self.veil.lock().unwrap().as_ref() {
            v.hide();
        }
        if let Some(f) = self.scene.lock().unwrap().take() {
            // Örtülen pencere odağı bırakmaz.
            if unsafe { GetForegroundWindow() }.0 as isize == h {
                let _ = unsafe { SetForegroundWindow(HWND(f.front as *mut _)) };
            }
            let _ = std::fs::remove_file(f.file);
        }
    }

    /// Seçim penceresi olmadan, doğrudan: bir alan ya da imlecin ekranı.
    fn direct(&self, area: Option<grab::Area>) -> Result<(), String> {
        let c = self.config.get();
        std::thread::sleep(Duration::from_secs(c.delay.min(30) as u64));
        let s = grab::scene();
        let (cx, cy) = s.cursor;
        let a = area.or_else(|| s.monitors.iter().copied().find(|m| cx >= m[0] && cy >= m[1] && cx < m[0] + m[2] && cy < m[1] + m[3])).ok_or("ekran?")?;
        let p = Picture::crop(&grab::Frame::take(&s, c.cursor)?, a)?;
        self.deliver("copy", &p, a)
    }

    fn deliver(&self, how: &str, p: &Picture, area: grab::Area) -> Result<(), String> {
        let c = self.config.get();
        *self.last.lock().unwrap() = Some(area);
        let mut said = Vec::new();
        let mut file = None;
        // Pano önce dolar: hemen yapıştırmak isteyen dosyanın sıkıştırılmasını beklemez.
        let copied = how == "copy";
        if copied {
            out::copy(p)?;
        }
        if how == "save" || (how == "copy" && c.always_save) {
            file = Some(out::file_in(&self.folder()));
        } else if how == "saveas" {
            let Some(p) = out::ask_file(self.window.lock().unwrap().0, &self.folder()) else { return Err(String::new()) };
            file = Some(p);
        }
        if let Some(path) = &file {
            out::save(path, p.png())?;
            said.push(path.display().to_string());
        }
        if copied || (file.is_some() && c.always_copy) {
            if !copied {
                out::copy(p)?;
            }
            said.insert(0, t!("Copied", "Kopyalandı").into());
        }
        if how == "pin" {
            self.pin(p.png(), area)?;
        } else if c.notify {
            self.ctx.host.notify(t!("Screenshot", "Ekran görüntüsü"), &said.join(" · "));
        }
        self.ctx.push(self.state());
        Ok(())
    }

    fn pin(&self, png: &[u8], a: grab::Area) -> Result<(), String> {
        let file = self.temp("igne", "png");
        out::save(&file, png)?;
        let label = format!("pin-{}", self.number.fetch_add(1, Relaxed));
        let origin = grab::scene().origin;
        let size = (a[2].max(32), a[3].max(32));
        self.pins.lock().unwrap().insert(label.clone(), Pin { file, hwnd: 0, size });
        let hwnd = self.ctx.host.open_window(WindowSpec { label: label.clone(), view: "pin", x: a[0] + origin.0, y: a[1] + origin.1, w: size.0 as u32, h: size.1 as u32, topmost: true, focusable: true, visible: true })?;
        if let Some(p) = self.pins.lock().unwrap().get_mut(&label) {
            p.hwnd = hwnd;
        }
        Ok(())
    }

    fn unpin(&self, label: &str) {
        self.ctx.host.close_window(label);
        if let Some(p) = self.pins.lock().unwrap().remove(label) {
            let _ = std::fs::remove_file(p.file);
        }
    }

    fn recent(&self) -> Vec<Value> {
        let mut v: Vec<_> = std::fs::read_dir(self.folder())
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("png")))
            .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
            .collect();
        v.sort_by(|a, b| b.0.cmp(&a.0));
        v.truncate(24);
        v.iter().map(|(_, p)| json!({ "path": p, "name": p.file_stem().unwrap_or_default().to_string_lossy(), "url": self.ctx.host.asset(p) })).collect()
    }
}

impl Module for Shots {
    fn state(&self) -> Value {
        json!({ "config": self.config.get(), "folder": self.folder(), "again": self.last.lock().unwrap().is_some(), "pins": self.pins.lock().unwrap().len() })
    }

    fn call(&self, method: &str, args: Value) -> Result<Value, String> {
        let label = || args["label"].as_str().unwrap_or_default().to_string();
        match method {
            "area" => self.freeze()?,
            "screen" => self.direct(None)?,
            "again" => {
                let a = self.last.lock().unwrap().ok_or(t!("Take a screenshot first", "Önce bir ekran görüntüsü al"))?;
                self.direct(Some(a))?;
            }
            "frozen" => return Ok(self.frozen()),
            "cancel" => self.thaw(),
            "done" => {
                let area = arg(args["area"].clone())?;
                let frame = self.scene.lock().unwrap().as_ref().map(|f| f.frame.clone()).ok_or("ekran?")?;
                let mut p = Picture::crop(&frame, area)?;
                // Çizimler saydam bir PNG olarak gelir; çizilmediyse hiç gelmez.
                if let Some(marks) = args["marks"].as_str() {
                    p.lay(&STANDARD.decode(marks).map_err(|e| e.to_string())?)?;
                }
                let how = args["how"].as_str().unwrap_or("copy");
                // "Farklı kaydet" vazgeçilince seçim ekranı durur; öbürlerinde önce ekran çözülür ki bekletmesin.
                if how == "saveas" {
                    match self.deliver(how, &p, area) {
                        Err(e) if e.is_empty() => return Ok(json!(false)),
                        r => r?,
                    }
                    self.thaw();
                } else {
                    self.thaw();
                    if let Err(e) = self.deliver(how, &p, area) {
                        self.ctx.host.notify(t!("Screenshot", "Ekran görüntüsü"), &e);
                    }
                }
                return Ok(json!(true));
            }
            "tools" => self.config.update(|c| c.tools = args),
            "config" => {
                self.config.patch(args)?;
                self.ctx.push(self.state());
            }
            "folder" => {
                if let Some(p) = out::ask_folder(0, &self.folder()) {
                    self.config.update(|c| c.folder = Some(p));
                    self.ctx.push(self.state());
                }
            }
            "recent" => return Ok(json!(self.recent())),
            "copy_file" => {
                let p: PathBuf = arg(args["path"].clone())?;
                out::copy(&Picture::read(&p)?)?;
            }
            "pin" => {
                let l = label();
                let file = self.pins.lock().unwrap().get(&l).map(|p| p.file.clone());
                return Ok(json!(file.map(|f| self.ctx.host.asset(&f))));
            }
            "pin_scale" => {
                let k = args["scale"].as_f64().unwrap_or(1.0).clamp(0.1, 5.0);
                if let Some(p) = self.pins.lock().unwrap().get(&label()) {
                    let (w, h) = ((p.size.0 as f64 * k) as i32, (p.size.1 as f64 * k) as i32);
                    let _ = unsafe { SetWindowPos(HWND(p.hwnd as *mut _), None, 0, 0, w, h, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE) };
                }
            }
            "pin_copy" => {
                let file = self.pins.lock().unwrap().get(&label()).map(|p| p.file.clone()).ok_or("iğne?")?;
                out::copy(&Picture::read(&file)?)?;
            }
            "unpin" => {
                self.unpin(&label());
                self.ctx.push(self.state());
            }
            "unpin_all" => {
                let all: Vec<String> = self.pins.lock().unwrap().keys().cloned().collect();
                all.iter().for_each(|l| self.unpin(l));
                self.ctx.push(self.state());
            }
            _ => return Err(format!("{method}?")),
        }
        Ok(Value::Null)
    }

    fn stop(&self) {
        self.stopped.store(true, Relaxed);
        self.thaw();
        self.veil.lock().unwrap().take();
        self.ctx.host.close_window("shot");
        let all: Vec<String> = self.pins.lock().unwrap().keys().cloned().collect();
        all.iter().for_each(|l| self.unpin(l));
        if let Err(e) = std::fs::remove_dir_all(self.ctx.dir.join("gecici"))
            && e.kind() != std::io::ErrorKind::NotFound
        {
            log!("ekran görüntüsü: geçici klasör silinemedi: {e}");
        }
    }

    fn summary(&self) -> Option<Summary> {
        Summary::new(t!("Ready", "Hazır"), self.folder().file_name().unwrap_or_default().to_string_lossy(), Tone::Plain)
    }

    fn actions(&self) -> Vec<Action> {
        [
            ("area", "Screenshot: select an area", "Ekran görüntüsü: alan seç", true),
            ("screen", "Screenshot: this screen", "Ekran görüntüsü: bu ekran", false),
            ("again", "Screenshot: same area again", "Ekran görüntüsü: aynı alan", false),
            ("unpin_all", "Screenshot: close the pinned ones", "Ekran görüntüsü: iğnelenenleri kapat", false),
        ]
        .into_iter()
        .map(|(method, en, tr, tray)| Action { method, args: json!({}), title: Text { en, tr }, tray })
        .collect()
    }
}
