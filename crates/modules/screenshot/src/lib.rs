//! Ekran görüntüsü: ekran donar, üstünde alan seçilip çizilir (`ui/src/windows/shot.svelte`); sonuç panoya,
//! dosyaya ya da ekrana iğnelenmiş küçük bir pencereye (`pin.svelte`) gider.

mod grab;
mod out;

use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::*;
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

struct Shots {
    ctx: Ctx,
    config: Store<Config>,
    /// Donmuş ekran; seçim sürerken dolu.
    scene: Mutex<Option<(grab::Scene, PathBuf)>>,
    window: Mutex<isize>,
    /// Son seçilen alan: aynısını yeniden çekmek için.
    last: Mutex<Option<grab::Area>>,
    pins: Mutex<BTreeMap<String, Pin>>,
    number: AtomicU32,
}

fn create(ctx: Ctx) -> Result<Arc<dyn Module>, String> {
    Ok(Arc::new(Shots {
        config: ctx.store("config"),
        scene: Mutex::default(),
        window: Mutex::default(),
        last: Mutex::default(),
        pins: Mutex::default(),
        number: AtomicU32::new(0),
        ctx,
    }))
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

    /// Ekranı dondurur ve seçim penceresini hazırlar; pencere görüntüyü çizince `ready` ile görünür.
    fn freeze(&self) -> Result<(), String> {
        if self.scene.lock().unwrap().is_some() {
            return Ok(());
        }
        let c = self.config.get();
        std::thread::sleep(Duration::from_secs(c.delay.min(30) as u64));
        let s = grab::scene();
        let file = self.temp("ekran", "bmp");
        grab::write_bmp(&file, s.size, &grab::pixels(&s, c.cursor)?).map_err(|e| e.to_string())?;
        let spec = WindowSpec { label: "shot".into(), view: "shot", x: s.origin.0, y: s.origin.1, w: s.size.0 as u32, h: s.size.1 as u32, topmost: true, focusable: true, visible: false };
        *self.scene.lock().unwrap() = Some((s, file));
        match self.ctx.host.open_window(spec) {
            Ok(h) => *self.window.lock().unwrap() = h,
            Err(e) => {
                self.thaw();
                return Err(e);
            }
        }
        // Pencere önceden açıksa olayı duyar; yeni açılıyorsa hazır olunca `frozen`'ı kendisi sorar.
        self.ctx.emit("frozen", self.frozen());
        Ok(())
    }

    fn frozen(&self) -> Value {
        match self.scene.lock().unwrap().as_ref() {
            Some((s, file)) => json!({ "url": self.ctx.host.asset(file), "scene": s, "tools": self.config.with(|c| c.tools.clone()) }),
            None => Value::Null,
        }
    }

    fn thaw(&self) {
        let h = *self.window.lock().unwrap();
        if h != 0 {
            let _ = unsafe { ShowWindow(HWND(h as *mut _), SW_HIDE) };
        }
        if let Some((_, file)) = self.scene.lock().unwrap().take() {
            let _ = std::fs::remove_file(file);
        }
    }

    /// Seçim penceresi olmadan, doğrudan: bir alan ya da imlecin ekranı.
    fn direct(&self, area: Option<grab::Area>) -> Result<(), String> {
        let c = self.config.get();
        std::thread::sleep(Duration::from_secs(c.delay.min(30) as u64));
        let s = grab::scene();
        let (cx, cy) = s.cursor;
        let a = area.or_else(|| s.monitors.iter().copied().find(|m| cx >= m[0] && cy >= m[1] && cx < m[0] + m[2] && cy < m[1] + m[3])).ok_or("ekran?")?;
        let png = crop(&grab::pixels(&s, c.cursor)?, s.size, a)?;
        self.deliver("copy", &png, a)
    }

    fn deliver(&self, how: &str, png: &[u8], area: grab::Area) -> Result<(), String> {
        let c = self.config.get();
        *self.last.lock().unwrap() = Some(area);
        let mut said = Vec::new();
        let mut file = None;
        if how == "save" || (how == "copy" && c.always_save) {
            file = Some(out::file_in(&self.folder()));
        } else if how == "saveas" {
            let Some(p) = out::ask_file(*self.window.lock().unwrap(), &self.folder()) else { return Err(String::new()) };
            file = Some(p);
        }
        if let Some(p) = &file {
            out::save(p, png)?;
            said.push(p.display().to_string());
        }
        if how == "copy" || (file.is_some() && c.always_copy) {
            out::copy(png)?;
            said.insert(0, t!("Copied", "Kopyalandı").into());
        }
        if how == "pin" {
            self.pin(png, area)?;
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

/// 24 bitlik alttan üste görüntünün bir parçasını PNG yapar.
fn crop(px: &[u8], (w, h): (i32, i32), [x, y, cw, ch]: grab::Area) -> Result<Vec<u8>, String> {
    let (x0, y0) = (x.clamp(0, w), y.clamp(0, h));
    let (x1, y1) = ((x + cw).clamp(x0, w), (y + ch).clamp(y0, h));
    let (cw, ch) = ((x1 - x0) as usize, (y1 - y0) as usize);
    if cw == 0 || ch == 0 {
        return Err(t!("That area is off the screen now", "O alan artık ekranın dışında").into());
    }
    let stride = (w as usize * 3).next_multiple_of(4);
    let mut rgb = Vec::with_capacity(cw * ch * 3);
    for row in y0..y1 {
        let start = (h - 1 - row) as usize * stride + x0 as usize * 3;
        for p in px[start..start + cw * 3].chunks_exact(3) {
            rgb.extend([p[2], p[1], p[0]]);
        }
    }
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, cw as u32, ch as u32);
    e.set_color(png::ColorType::Rgb);
    e.set_compression(png::Compression::Fast);
    e.write_header().and_then(|mut w| w.write_image_data(&rgb)).map_err(|e| e.to_string())?;
    Ok(out)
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
            "ready" => {
                let h = HWND(*self.window.lock().unwrap() as *mut _);
                unsafe {
                    let _ = ShowWindow(h, SW_SHOW);
                    let _ = SetForegroundWindow(h);
                }
            }
            "cancel" => self.thaw(),
            "done" => {
                let png = STANDARD.decode(args["png"].as_str().unwrap_or_default()).map_err(|e| e.to_string())?;
                let area = arg(args["area"].clone())?;
                let how = args["how"].as_str().unwrap_or("copy");
                // "Farklı kaydet" vazgeçilince seçim ekranı durur; öbürlerinde önce ekran çözülür ki bekletmesin.
                if how == "saveas" {
                    match self.deliver(how, &png, area) {
                        Err(e) if e.is_empty() => return Ok(json!(false)),
                        r => r?,
                    }
                    self.thaw();
                } else {
                    self.thaw();
                    if let Err(e) = self.deliver(how, &png, area) {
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
                out::copy(&std::fs::read(p).map_err(|e| e.to_string())?)?;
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
                out::copy(&std::fs::read(file).map_err(|e| e.to_string())?)?;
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
        self.thaw();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kirpma() {
        // 3x2 görüntü; satırlar alttan üste, 12 bayt.
        let mut px = vec![0u8; 24];
        px[12 + 3..12 + 6].copy_from_slice(&[1, 2, 3]); // üst satır, ikinci piksel
        let png = crop(&px, (3, 2), [1, 0, 5, 1]).unwrap();
        let mut r = png::Decoder::new(std::io::Cursor::new(png)).read_info().unwrap();
        let mut buf = vec![0; r.output_buffer_size().unwrap()];
        let i = r.next_frame(&mut buf).unwrap();
        assert_eq!((i.width, i.height), (2, 1));
        assert_eq!(&buf[..3], [3, 2, 1]);
        assert!(crop(&px, (3, 2), [9, 9, 4, 4]).is_err());
    }
}
