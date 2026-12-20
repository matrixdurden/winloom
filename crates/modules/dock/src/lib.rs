//! dock modülü: ekranın kenarında, Windows'un görev çubuğunun yerine geçen dock.
//!
//!   shell     iş parçacığı, Windows'un bildirimleri
//!   model     dock'taki liste ve tıklama
//!   bars      ekranlardaki pencereler: bölge, yer ayırma, tam ekran, önizleme
//!   wins/pins pencerelerin ve sabitlenenlerin hangi uygulama olduğu
//!   taskbar   görev çubuğunu saklamak ve her durumda geri getirmek

mod act;
mod bars;
mod icons;
mod jump;
mod keys;
mod model;
mod pins;
mod shell;
mod status;
mod taskbar;
mod toasts;
mod tray;
mod wins;

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_A, VK_LWIN, VK_N};

use bars::{Box4, Panel};
use model::{Icon, Live};
use pins::{IconSource, Pin};
use winloom_core::{Action, Ctx, Def, Module, Store, Summary, Text, Tone, arg, log, t, win};

pub static MODULE: Def = Def {
    id: "dock",
    keys: &[],
    create: |ctx| Ok(Dock::start(ctx)),
    uninstall: |ctx| {
        taskbar::restore(&ctx.dir);
        verb(false);
        Ok(())
    },
    cli: |args| {
        match args {
            [a, pid, file] if a == "guard" => taskbar::run_guard(pid.parse().unwrap_or(0), Path::new(file)),
            [a, path] if a == "pin" => shell::send_pin(path),
            _ => return Err("dock guard|pin".into()),
        }
        Ok(())
    },
};

#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Edge {
    #[default]
    Bottom,
    Left,
    Right,
}

impl Edge {
    /// `size` boyundaki pencerenin, dock'un yanındaki `at` noktasına dayanan sol üst köşesi.
    fn beside(self, at: (i32, i32), size: (i32, i32)) -> (i32, i32) {
        match self {
            Edge::Bottom => (at.0 - size.0 / 2, at.1 - size.1),
            Edge::Left => (at.0, at.1 - size.1 / 2),
            Edge::Right => (at.0 - size.0, at.1 - size.1 / 2),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Hide {
    /// Hep görünür, ekranda yer ayırır.
    Never,
    /// Bir pencere üstüne gelince çekilir.
    #[default]
    Dodge,
    /// Fare kenara değene kadar saklı.
    Always,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
struct Config {
    edge: Edge,
    hide: Hide,
    all_screens: bool,
    /// Her ekranın dock'u yalnızca kendi pencerelerini gösterir.
    own_windows: bool,
    /// Windows'un görev çubuğunu sakla.
    replace: bool,
    // Görünüm
    size: u32,
    /// Büyüteç: 1 kapalı.
    zoom: f32,
    opacity: f32,
    radius: u32,
    gap: u32,
    margin: u32,
    indicator: String,
    labels: bool,
    // Davranış
    locked: bool,
    /// Orta tık: yeni pencere ("new") ya da kapat ("close").
    middle: String,
    wheel: bool,
    previews: bool,
    badges: bool,
    digits: bool,
    corner_tl: bool,
    corner_br: bool,
    /// Dosyaların sağ tık menüsünde "Dock'a sabitle".
    verb: bool,
    /// Klasör yığını: yeniden eskiye ("date") ya da ada göre ("name").
    stack_sort: String,
    // Durum alanı
    start: bool,
    tray: bool,
    vpn: bool,
    net: bool,
    volume: bool,
    battery: bool,
    clock: bool,
    date: bool,
    // Uygulamalar
    running: bool,
    /// Boşsa ilk açılış: liste görev çubuğundan alınır.
    pins: Option<Vec<String>>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            edge: Edge::Bottom,
            hide: Hide::Dodge,
            all_screens: false,
            own_windows: false,
            replace: true,
            size: 48,
            zoom: 1.5,
            opacity: 0.94,
            radius: 16,
            gap: 6,
            margin: 8,
            indicator: "line".into(),
            labels: true,
            locked: false,
            middle: "new".into(),
            wheel: true,
            previews: true,
            badges: true,
            digits: true,
            corner_tl: false,
            corner_br: false,
            verb: false,
            stack_sort: "date".into(),
            start: true,
            tray: true,
            vpn: true,
            net: true,
            volume: true,
            battery: true,
            clock: true,
            date: false,
            running: true,
            pins: None,
        }
    }
}

struct IconJob {
    src: IconSource,
    px: u32,
}

pub struct Dock {
    ctx: Ctx,
    config: Store<Config>,
    live: Mutex<Live>,
    icons: Mutex<Option<Sender<IconJob>>>,
    /// Dock'un iş parçacığı bitince haber gelir.
    done: Mutex<Receiver<()>>,
}

impl Dock {
    fn start(ctx: Ctx) -> Arc<dyn Module> {
        let (icon_tx, icon_rx) = channel();
        let (done_tx, done_rx) = channel();
        let _ = std::fs::remove_dir_all(ctx.dir.join("icons"));
        let d = Arc::new(Dock { config: ctx.store("settings"), live: Mutex::default(), icons: Mutex::new(Some(icon_tx)), done: Mutex::new(done_rx), ctx });
        if d.config.with(|c| c.pins.is_none()) {
            let first = seed(&d.ctx.dir);
            d.config.update(|c| c.pins = Some(first));
        }
        let weak = Arc::downgrade(&d);
        std::thread::spawn(move || load_icons(weak, icon_rx));
        let me = d.clone();
        std::thread::spawn(move || {
            win::com();
            me.resolve_pins();
            me.apply();
            if me.config.with(|c| c.verb) {
                verb(true);
            }
            shell::run(me);
            let _ = done_tx.send(());
        });
        d
    }

    fn live(&self) -> MutexGuard<'_, Live> {
        self.live.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Ayarların pencere dışında kalan etkileri.
    fn apply(&self) {
        let c = self.config.get();
        keys::set(c.digits, c.corner_tl, c.corner_br);
        if c.badges {
            toasts::start();
        } else {
            toasts::stop();
        }
        // Dock görünmeden çubuk saklanmaz: ilk saklama `ready`'de.
        let shown = self.live().bars.iter().any(|b| b.pill != Default::default());
        if !c.replace {
            taskbar::restore(&self.ctx.dir);
        } else if shown && !taskbar::hidden() {
            taskbar::hide(&self.ctx.dir);
            shell::timer(shell::T_TRAY, 1500);
        }
    }

    // --- Sabitlenenler ---

    fn resolve_pins(&self) {
        win::com();
        let list = self.config.with(|c| c.pins.clone().unwrap_or_default());
        let old = std::mem::take(&mut self.live().pins);
        // Çözülemeyen (kısayolu şimdilik yok) ayarda kalır, yalnızca gösterilmez.
        let pins = list.iter().filter_map(|l| old.iter().find(|p| p.target == *l).cloned().or_else(|| Pin::resolve(l))).collect();
        self.live().pins = pins;
        shell::post(shell::REFRESH, 0, 0);
    }

    fn pin(&self, target: &str, at: Option<usize>) -> Result<(), String> {
        win::com();
        if Pin::resolve(target).is_none() {
            return Err(format!("{}: {target}", t!("not found", "bulunamadı")));
        }
        self.config.update(|c| {
            let v = c.pins.get_or_insert_default();
            if !v.iter().any(|p| p.eq_ignore_ascii_case(target)) {
                v.insert(at.unwrap_or(v.len()).min(v.len()), target.into());
            }
        });
        self.resolve_pins();
        Ok(())
    }

    /// Yeni sıra. Çözülemeyenler sonda kalır, kaybolmaz.
    fn order(&self, list: Vec<String>) {
        let known: Vec<String> = self.live().pins.iter().map(|p| p.target.clone()).collect();
        self.config.update(|c| c.pins = Some(merge_order(list, c.pins.as_deref().unwrap_or_default(), &known)));
        self.resolve_pins();
    }

    // --- Simgeler ---

    /// Eksik ya da boyu değişen simgeleri arka planda yüklenmeye gönderir; yenisi gelene kadar eskisi görünür.
    fn request_icons(&self, l: &mut Live) {
        let scale = l.bars.iter().map(|b| b.scale).fold(1.0, f32::max);
        let want = self.config.with(|c| c.size) as f32 * scale * 2.0;
        let px = [64, 96, 128, 192].into_iter().find(|p| *p as f32 >= want).unwrap_or(256);
        let guard = self.icons.lock().unwrap();
        let Some(tx) = guard.as_ref() else { return };
        for it in &l.items {
            let e = l.icons.entry(it.icon.id()).or_insert(Icon { url: None, px: 0, tries: 0 });
            if e.px != px {
                (e.px, e.tries) = (px, 0);
                let _ = tx.send(IconJob { src: it.icon.clone(), px });
            }
        }
    }

    fn icon_url(&self, src: &IconSource, px: u32, thumb: bool) -> Option<String> {
        icons::save(&self.ctx.dir.join("icons"), src, px, thumb).map(|p| self.ctx.host.asset(&p))
    }

    // --- Menü ---

    /// Sağ tık menüsünün içeriği: pencereler, atlama listesi, yapılabilecekler.
    fn menu(&self, id: &str) -> Option<Value> {
        win::com();
        let (windows, target, aumid, pinned, folder) = {
            let l = self.live();
            let it = l.items.iter().find(|it| it.id == id)?;
            (it.windows.clone(), it.target.clone(), it.pin.as_ref().and_then(|p| p.aumid.clone()), it.pin.is_some(), it.folder())
        };
        let w = windows.first().and_then(|w| wins::win(wins::h(*w)));
        let exe = exe_of(target.as_deref(), w.as_ref());
        let aumids: Vec<String> = aumid.into_iter().chain(w.and_then(|w| w.aumid)).collect();
        let jumps = if folder { Vec::new() } else { jump::list(&aumids, exe.as_deref()) };
        let is_file = |t: &&String| !t.starts_with("shell:");
        let loose = exe.clone().filter(|e| !act::is_packaged(e));
        Some(json!({
            "windows": windows.iter().map(|w| json!({ "hwnd": w, "title": wins::title(wins::h(*w)) })).collect::<Vec<_>>(),
            "jumps": jumps,
            "admin": if folder { None } else { target.as_ref().filter(is_file).cloned().or(loose.clone()) },
            "location": if folder { None } else { target.as_ref().filter(is_file).cloned().or(loose) },
            "open": target.is_some(),
            "pin": target.is_some() && !pinned,
            "unpin": pinned,
            // Dosya Gezgini'ni zorla kapatmak masaüstünü de götürür.
            "kill": !windows.is_empty() && exe.is_some_and(|e| wins::file_name(&e) != "explorer.exe"),
        }))
    }

    fn windows_of(&self, id: &str) -> Vec<isize> {
        self.live().items.iter().find(|it| it.id == id).map(|it| it.windows.clone()).unwrap_or_default()
    }

    /// Durum alanındaki bir parçaya tıklandı: Windows'un kendi paneli açılır. `at`: parçanın yanı, ekran pikseli.
    fn part(&self, label: &str, part: &str, at: (i32, i32)) {
        let place = self.live().bars.iter().find(|b| b.label == label).map(|b| b.origin()).unwrap_or_default();
        let at = (place.0 + at.0, place.1 + at.1);
        match part {
            "start" => act::press(&[VK_LWIN]),
            "tray" => tray::toggle(self.config.with(|c| c.edge), at),
            // Windows 10'da Win+N boş: bildirimler İşlem Merkezi'nde (Win+A).
            "clock" if windows11() => {
                self.expect_flyout(Panel::Notices, label);
                act::press(&[VK_LWIN, VK_N]);
            }
            "net" if !windows11() => act::open("ms-availablenetworks:"),
            "volume" if !windows11() => drop(win::command("SndVol.exe").args(["-f", &(((at.1 as u32) << 16) | at.0 as u32 & 0xffff).to_string()]).spawn()),
            _ => {
                self.expect_flyout(Panel::Quick, label);
                act::press(&[VK_LWIN, VK_A]);
            }
        }
    }
}

impl Module for Dock {
    fn state(&self) -> Value {
        self.view(&self.live())
    }

    fn call(&self, method: &str, args: Value) -> Result<Value, String> {
        let text = |k: &str| args[k].as_str().unwrap_or_default();
        let (id, label) = (text("id"), text("label"));
        let hwnd = || wins::h(args["hwnd"].as_i64().unwrap_or(0) as isize);
        match method {
            "config" => {
                let layout = ["edge", "all_screens", "replace", "hide"].iter().any(|k| args.get(k).is_some());
                let menu = args["verb"].as_bool();
                self.config.patch(args)?;
                if let Some(on) = menu {
                    verb(on);
                }
                self.apply();
                shell::post(if layout { shell::LAYOUT } else { shell::REFRESH }, 0, 0);
            }
            "taskbar" => {
                let on = self.config.with(|c| !c.replace);
                return self.call("config", json!({ "replace": on }));
            }
            // Dock pencerelerinden
            "region" => self.region(label, &arg::<Vec<Box4>>(args["rects"].clone())?, arg(args["pill"].clone())?),
            "focus" => self.focus(label, args["on"] == true),
            "click" => {
                let monitor = self.live().bars.iter().find(|b| b.label == label).map(|b| b.monitor);
                let own = self.config.with(|c| c.own_windows && c.all_screens);
                self.click(id, |w| !own || monitor.is_none_or(|m| bars::on_monitor(w, m)));
            }
            "launch" => self.launch(id),
            "wheel" => self.wheel(id, args["step"].as_i64().unwrap_or(1) as i32),
            "volume" => drop(shell::post(shell::VOLUME, args["step"].as_i64().unwrap_or(0) as usize, 0)),
            "part" => self.part(label, text("part"), arg(args["at"].clone())?),
            "activate" => act::activate(hwnd()),
            "close" => act::close(hwnd()),
            "close_all" => self.windows_of(id).into_iter().for_each(|w| act::close(wins::h(w))),
            "kill" => act::force_quit(&self.windows_of(id)),
            "menu" => return Ok(self.menu(id).unwrap_or_default()),
            "jump" => arg::<jump::Entry>(args["entry"].clone())?.open(),
            "admin" => act::run_as_admin(text("path")),
            "location" => act::show_in_folder(text("path")),
            "preview" => return Ok(self.preview(label, id)),
            "thumbs" => self.thumbs(label, &arg::<Vec<(isize, Box4)>>(args["places"].clone())?),
            "folder" => return folder(text("path"), &self.config.with(|c| c.stack_sort.clone())),
            "icon" => {
                win::com();
                let px = args["px"].as_u64().unwrap_or(96).clamp(16, 256) as u32;
                return Ok(json!(self.icon_url(&IconSource::Shell(text("path").into()), px, args["thumb"] == true)));
            }
            "open" => {
                win::com();
                act::open(text("path"));
            }
            "show" => self.ctx.host.show(Some(text("page"))),
            // Sabitlenenler
            "pin" => self.pin(text("target"), args["at"].as_u64().map(|n| n as usize))?,
            "unpin" => {
                self.config.update(|c| c.pins.get_or_insert_default().retain(|p| !p.eq_ignore_ascii_case(id)));
                self.resolve_pins();
            }
            "order" => self.order(arg(args["pins"].clone())?),
            "installed" => {
                win::com();
                return Ok(json!(pins::installed().into_iter().map(|(name, target)| json!({ "name": name, "target": target })).collect::<Vec<_>>()));
            }
            _ => return Err(format!("{method}?")),
        }
        Ok(Value::Null)
    }

    fn stop(&self) {
        // Önce görev çubuğu: gerisi takılsa da kullanıcı çubuksuz kalmaz.
        taskbar::restore(&self.ctx.dir);
        keys::stop();
        toasts::stop();
        if self.config.with(|c| c.verb) {
            verb(false);
        }
        self.icons.lock().unwrap().take();
        shell::stop();
        let _ = self.done.lock().unwrap().recv_timeout(Duration::from_secs(2));
    }

    fn summary(&self) -> Option<Summary> {
        let l = self.live();
        let open = l.items.iter().filter(|it| !it.windows.is_empty()).count();
        let detail = if self.config.with(|c| c.replace) { t!("in place of the taskbar", "görev çubuğunun yerinde") } else { t!("beside the taskbar", "görev çubuğuyla birlikte") };
        Summary::new(t!(format!("{open} apps open"), format!("{open} uygulama açık")), detail, Tone::Plain)
    }

    fn actions(&self) -> Vec<Action> {
        vec![Action { method: "taskbar", args: json!({}), title: Text::new("Dock: show or hide the Windows taskbar", "Dock: Windows görev çubuğunu göster ya da sakla"), tray: true }]
    }
}

/// Sıradaki simgeyi yükler; okunamayanı (açılışta kabuk meşgulken boş dönebiliyor) birkaç kez daha dener.
fn load_icons(dock: Weak<Dock>, jobs: Receiver<IconJob>) {
    win::com();
    while let Ok(job) = jobs.recv() {
        let Some(d) = dock.upgrade() else { return };
        let id = job.src.id();
        let url = d.icon_url(&job.src, job.px, false);
        let mut l = d.live();
        let Some(e) = l.icons.get_mut(&id).filter(|e| e.px == job.px) else { continue };
        if url.is_some() {
            e.url = url;
            d.send(&mut l);
        } else if e.tries < 3 {
            e.tries += 1;
            let wait = Duration::from_millis(1500 * e.tries as u64);
            let Some(tx) = d.icons.lock().unwrap().clone() else { return };
            std::thread::spawn(move || {
                std::thread::sleep(wait);
                let _ = tx.send(job);
            });
        }
    }
}

/// İlk liste: eski dock'unki, yoksa görev çubuğuna sabitlenmiş kısayollar.
fn seed(dir: &Path) -> Vec<String> {
    if let Ok(old) = std::fs::read_to_string(dir.join("dock.txt")) {
        return old.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect();
    }
    let pinned = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar");
    let mut v: Vec<String> = std::fs::read_dir(pinned)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")))
        .map(|p| p.display().to_string())
        .collect();
    v.sort();
    v
}

/// Arayüzün verdiği sıra + arayüzün göremediği (çözülemeyen) hedefler.
fn merge_order(list: Vec<String>, all: &[String], known: &[String]) -> Vec<String> {
    let hidden = all.iter().filter(|p| !known.contains(p)).cloned();
    let mut out: Vec<String> = Vec::new();
    for p in list.into_iter().chain(hidden) {
        if !out.iter().any(|o| o.eq_ignore_ascii_case(&p)) {
            out.push(p);
        }
    }
    out
}

/// Çalışıyorsa sürecinin exe'si, değilse kısayolun hedefi.
fn exe_of(target: Option<&str>, w: Option<&wins::Win>) -> Option<String> {
    if let Some(w) = w {
        return Some(w.exe.clone());
    }
    let t = target?;
    let lower = t.to_lowercase();
    if lower.ends_with(".exe") {
        Some(t.into())
    } else if lower.ends_with(".lnk") {
        pins::link_target(t)
    } else {
        None
    }
}

/// Klasör yığınının içeriği; gizli dosyalar yok.
fn folder(path: &str, sort: &str) -> Result<Value, String> {
    use std::os::windows::fs::MetadataExt;
    const HIDDEN_OR_SYSTEM: u32 = 0x2 | 0x4;
    const MOST: usize = 60;
    let mut v: Vec<(String, String, bool, u64)> = std::fs::read_dir(path)
        .map_err(|e| format!("{path}: {e}"))?
        .flatten()
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            (m.file_attributes() & HIDDEN_OR_SYSTEM == 0)
                .then(|| (e.file_name().to_string_lossy().into_owned(), e.path().display().to_string(), m.is_dir(), m.last_write_time()))
        })
        .collect();
    if sort == "name" {
        v.sort_by_key(|f| (!f.2, f.0.to_lowercase()));
    } else {
        v.sort_by_key(|f| std::cmp::Reverse(f.3));
    }
    let total = v.len();
    let items: Vec<Value> = v.into_iter().take(MOST).map(|(name, path, dir, _)| json!({ "name": name, "path": path, "dir": dir })).collect();
    Ok(json!({ "items": items, "total": total }))
}

/// Dosya, kısayol ve klasörlerin sağ tık menüsündeki "Dock'a sabitle".
fn verb(on: bool) {
    for key in [r"Software\Classes\*\shell\winloom.dock", r"Software\Classes\Directory\shell\winloom.dock"] {
        if !on {
            win::reg_delete_tree(HKEY_CURRENT_USER, key);
            continue;
        }
        let exe = std::env::current_exe().unwrap_or_default();
        let set = |path: &str, name: &str, value: String| {
            if let Err(e) = win::reg_set_string(HKEY_CURRENT_USER, path, name, &value) {
                log!("dock: {path}: {e}");
            }
        };
        set(key, "", t!("Pin to dock", "Dock'a sabitle").into());
        set(key, "Icon", format!("\"{}\",0", exe.display()));
        set(&format!(r"{key}\command"), "", format!("\"{}\" dock pin \"%1\"", exe.display()));
    }
}

pub fn windows11() -> bool {
    win::reg_string(windows::Win32::System::Registry::HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "CurrentBuildNumber")
        .and_then(|b| b.parse::<u32>().ok())
        .is_none_or(|b| b >= 22000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sira_gorunmeyeni_kaybetmez() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let out = merge_order(s(&["c", "a", "A"]), &s(&["a", "kayıp.lnk", "b", "c"]), &s(&["a", "b", "c"]));
        assert_eq!(out, ["c", "a", "kayıp.lnk"]); // b sürüklenip çıkarıldı
    }

    #[test]
    fn pencere_dockun_yanina() {
        assert_eq!(Edge::Bottom.beside((100, 500), (60, 40)), (70, 460));
        assert_eq!(Edge::Left.beside((90, 500), (60, 40)), (90, 480));
        assert_eq!(Edge::Right.beside((900, 500), (60, 40)), (840, 480));
    }

    #[test]
    fn ayarlar_eksik_dosyadan_okunur() {
        let c: Config = serde_json::from_str(r#"{"edge":"left","size":40}"#).unwrap();
        assert_eq!((c.edge, c.size, c.hide), (Edge::Left, 40, Hide::Dodge));
        assert!(c.pins.is_none());
    }
}
