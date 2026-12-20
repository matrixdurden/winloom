//! tunnel modülü: bilgisayarın trafiğini ağ engellerinin ötesine geçiren tunnel programını
//! (github.com/matrixdurden/tunnel) yönetir ve onu bir haftalık düzene bağlar.
//!
//!   engine     tunnel'ın durumu ve komutları
//!   tasks      izin penceresi açmadan mod değiştirme
//!   schedule   hangi mod, ne zaman (saf hesap)
//!   net        bağlı ağlar, ağ testi

mod engine;
mod net;
mod schedule;
mod tasks;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use engine::{Counts, Phase, Status};
use schedule::{At, Decision, Mode, Schedule};
use winloom_core::module::Stopper;
use winloom_core::{Action, Ctx, Def, Module, Store, Summary, Text, Tone, arg, log, t, time, win};

pub static MODULE: Def = Def {
    keys: &[],
    id: "tunnel",
    create: |ctx| Ok(Tunnel::start(ctx)),
    uninstall: |_| tasks::revoke(),
    cli: tasks::cli,
};

/// Elle seçilen mod düzenin önüne ne kadar geçer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
enum HoldFor {
    /// Düzenin bir sonraki değişimine kadar.
    #[default]
    Next,
    Hour,
    Day,
    /// "Düzene dön" denene kadar.
    Forever,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Hold {
    mode: Mode,
    until: Option<At>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
struct Config {
    schedule: Schedule,
    hold_for: HoldFor,
    hold: Option<Hold>,
    /// VPN açılamazsa DPI dene.
    fallback: bool,
    /// Düzen mod değiştirince bildir.
    notify: bool,
    /// Ağ testinin denediği site.
    test_site: String,
}

impl Default for Config {
    fn default() -> Self {
        Config { schedule: Schedule::default(), hold_for: HoldFor::Next, hold: None, fallback: true, notify: true, test_site: "discord.com".into() }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Event {
    /// Unix, saniye.
    at: u64,
    mode: Mode,
    /// Elle mi, düzenle mi; düzenle ise kuralın adı.
    by: String,
    error: Option<String>,
}

/// Günlük kullanım: mod başına (indirilen, gönderilen) bayt.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Day {
    dpi: (u64, u64),
    vpn: (u64, u64),
}

impl Day {
    fn add(&mut self, mode: Mode, down: u64, up: u64) {
        let slot = match mode {
            Mode::Dpi => &mut self.dpi,
            Mode::Vpn => &mut self.vpn,
            Mode::Off => return,
        };
        *slot = (slot.0 + down, slot.1 + up);
    }
}

#[derive(Default)]
struct Live {
    status: Option<Status>,
    counts: Option<(Instant, Counts)>,
    /// Son iki dakikanın hızı: (indirme, gönderme) bayt/sn.
    speed: VecDeque<(u64, u64)>,
    version: Option<String>,
    latest: Option<String>,
    granted: bool,
    networks: Vec<String>,
    busy: Option<Mode>,
    error: Option<String>,
    decision: Option<Decision>,
    /// Uygulanan son karar; değişmedikçe yeniden uygulanmaz.
    applied: Option<Mode>,
    /// Kaç kez denendi, bir sonraki deneme ne zaman.
    retry: Option<(u32, Instant)>,
    /// Dosyaya yazılmayı bekleyen kullanım.
    pending: Day,
    testing: bool,
    test: Vec<net::Step>,
    server_link: Option<String>,
}

struct Tunnel {
    ctx: Ctx,
    config: Store<Config>,
    history: Store<Vec<Event>>,
    usage: Store<BTreeMap<String, Day>>,
    live: Mutex<Live>,
    /// Aynı anda tek bir mod değişimi.
    switching: Mutex<()>,
    stop: Arc<Stopper>,
}

impl Tunnel {
    fn start(ctx: Ctx) -> Arc<dyn Module> {
        let t = Arc::new(Tunnel {
            config: ctx.store("settings"),
            history: ctx.store("history"),
            usage: ctx.store("usage"),
            live: Mutex::default(),
            switching: Mutex::new(()),
            stop: Stopper::new(),
            ctx,
        });
        let me = t.clone();
        std::thread::spawn(move || me.run());
        t
    }

    fn live(&self) -> MutexGuard<'_, Live> {
        self.live.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn push(&self) {
        self.ctx.push(self.state());
    }

    // --- Döngü ---

    fn run(&self) {
        self.refresh_engine();
        let mut networks_at: Option<Instant> = None;
        let mut saved = Instant::now();
        loop {
            if networks_at.is_none_or(|at| at.elapsed() >= Duration::from_secs(10)) {
                networks_at = Some(Instant::now());
                let n = net::networks();
                self.live().networks = n;
            }
            self.observe();
            self.follow();
            let visible = self.ctx.host.visible();
            if visible {
                self.push();
            }
            if saved.elapsed() > Duration::from_secs(60) {
                saved = Instant::now();
                self.save_usage();
            }
            if !self.stop.wait(Duration::from_secs(if visible { 1 } else { 5 })) {
                self.save_usage();
                return;
            }
        }
    }

    fn refresh_engine(&self) {
        let version = engine::exe().is_file().then(engine::version).flatten();
        let granted = tasks::granted();
        let status = engine::status();
        let mut l = self.live();
        l.version = version;
        l.granted = granted;
        l.status = Some(status);
    }

    /// Durumu okur; düzen açıkken mod dışarıdan (terminalden) değiştiyse bunu elle seçim sayar.
    fn observe(&self) {
        let now = engine::status();
        let counts = engine::counts().filter(|_| now.phase == Phase::On);
        let mut l = self.live();
        let before = l.status.replace(now.clone());
        let speed = match (counts, l.counts) {
            (Some(c), Some((at, old))) if c.down >= old.down && c.up >= old.up => {
                let secs = at.elapsed().as_secs_f64().max(0.2);
                l.pending.add(now.mode, c.down - old.down, c.up - old.up);
                (((c.down - old.down) as f64 / secs) as u64, ((c.up - old.up) as f64 / secs) as u64)
            }
            _ => (0, 0),
        };
        l.speed.push_back(speed);
        while l.speed.len() > 120 {
            l.speed.pop_front();
        }
        l.counts = counts.map(|c| (Instant::now(), c));
        let outside = l.busy.is_none()
            && l.applied.is_some_and(|m| m != now.mode)
            && before.is_some_and(|b| settled(&b) && settled(&now) && b.mode != now.mode);
        drop(l);
        if outside && self.config.with(|c| c.schedule.on) {
            log!("tunnel: mod dışarıdan değişti, düzen bekliyor");
            self.hold(now.mode);
        }
    }

    fn save_usage(&self) {
        let add = std::mem::take(&mut self.live().pending);
        if add == Day::default() {
            return;
        }
        let today = time::Local::now().days();
        self.usage.update(|u| {
            let d = u.entry(time::date_text(today)).or_default();
            d.add(Mode::Dpi, add.dpi.0, add.dpi.1);
            d.add(Mode::Vpn, add.vpn.0, add.vpn.1);
            let oldest = time::date_text(today - 90);
            u.retain(|k, _| *k >= oldest);
        });
    }

    // --- Düzen ---

    /// Düzenin kararına uyar: karar değişince uygular, olmazsa artan aralıkla yeniden dener.
    fn follow(&self) {
        let now = At::now();
        if self.config.with(|c| c.hold.as_ref().is_some_and(|h| h.until.is_some_and(|u| now >= u))) {
            self.config.update(|c| c.hold = None);
        }
        let c = self.config.get();
        let apps: Vec<String> =
            if c.schedule.on && c.schedule.apps.iter().any(|a| a.on) { win::processes().into_iter().map(|(_, n)| n).collect() } else { Vec::new() };
        let networks = self.live().networks.clone();
        let decision = c.schedule.decide(now, &networks, &apps);

        let (target, by) = {
            let mut l = self.live();
            l.decision = decision.clone();
            let Some(st) = l.status.clone().filter(|s| s.installed) else { return };
            let Some(d) = decision.filter(|_| c.hold.is_none()) else {
                l.applied = None;
                l.retry = None;
                return;
            };
            if st.mode == d.mode && settled(&st) {
                l.applied = Some(d.mode);
                l.retry = None;
                return;
            }
            let waiting = l.retry.is_some_and(|(_, at)| Instant::now() < at);
            // Uygulanmış karar yeniden uygulanmaz: tünel kendi içinde yeniden bağlanıyor olabilir.
            let done = l.applied == Some(d.mode) && l.retry.is_none();
            // İzin verilmeden arka planda mod değişmez; sayfa izni ister.
            if l.busy.is_some() || waiting || done || !l.granted {
                return;
            }
            (d.mode, rule_name(&d))
        };
        let Err(e) = self.switch(target, &by, false) else {
            if c.notify {
                self.ctx.host.notify(mode_name(target), &format!("{} {by}", t!("Schedule:", "Düzen:")));
            }
            return;
        };
        let tries = self.live().retry.map_or(0, |r| r.0) + 1;
        let wait = [60, 120, 300, 600][(tries as usize - 1).min(3)];
        if tries == 1 && c.notify {
            self.ctx.host.notify(&format!("{}: {}", mode_name(target), t!("did not work", "olmadı")), &e);
        }
        if target == Mode::Vpn && c.fallback && engine::status().mode == Mode::Off {
            let _ = self.switch(Mode::Dpi, t!("the server did not answer", "sunucu cevap vermedi"), false);
        }
        let mut l = self.live();
        l.applied = None;
        l.retry = Some((tries, Instant::now() + Duration::from_secs(wait)));
    }

    /// Elle seçimi düzenin önüne koyar.
    fn hold(&self, mode: Mode) {
        self.config.update(|c| {
            let now = At::now();
            let until = match c.hold_for {
                HoldFor::Next => c.schedule.next_change(now).map(|(at, _)| at).or(Some(now.plus(schedule::DAY))),
                HoldFor::Hour => Some(now.plus(60)),
                HoldFor::Day => Some(At { day: now.day + 1, minute: 0 }),
                HoldFor::Forever => None,
            };
            c.hold = c.schedule.on.then_some(Hold { mode, until });
        });
    }

    /// Modu değiştirir. `ask`: izin yoksa Windows'un sorusu açılabilir (kullanıcı düğmeye bastı).
    fn switch(&self, mode: Mode, by: &str, ask: bool) -> Result<(), String> {
        let _one = self.switching.lock().unwrap_or_else(|e| e.into_inner());
        if mode == Mode::Vpn && engine::status().server.is_none() {
            let e: String = t!("add your server's link first", "önce sunucunun bağlantısını ekle").into();
            self.live().error = Some(e.clone());
            return Err(e);
        }
        let granted = {
            let mut l = self.live();
            l.busy = Some(mode);
            l.error = None;
            l.granted
        };
        self.push();
        let command = match mode {
            Mode::Off => "off",
            Mode::Dpi => "dpi",
            Mode::Vpn => "on",
        };
        let r = if granted {
            tasks::run(command, Duration::from_secs(150)).map_err(|e| self.reason(mode, e))
        } else if ask {
            engine::run(&[command]).map(|_| ())
        } else {
            Err(t!("permission is needed once", "bir kerelik izin gerekiyor").into())
        };
        self.finish(mode, by, &r);
        r
    }

    /// Bir mod değişiminin sonucunu kaydeder ve sayfaya gösterir.
    fn finish(&self, mode: Mode, by: &str, r: &Result<(), String>) {
        let error = r.as_ref().err().cloned();
        log!("tunnel: {mode:?} ({by}) → {}", error.as_deref().unwrap_or("tamam"));
        let at = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        self.history.update(|h| {
            h.insert(0, Event { at, mode, by: by.into(), error: error.clone() });
            h.truncate(60);
        });
        let st = engine::status();
        let mut l = self.live();
        l.busy = None;
        l.counts = None;
        l.status = Some(st);
        if error.is_none() {
            l.applied = Some(mode);
            l.retry = None;
        }
        l.error = error;
        drop(l);
        self.push();
    }

    /// Görevin çıktısı görünmez; nedeni sunucuya bakarak ve tunnel'ın günlüğünden bulur.
    fn reason(&self, mode: Mode, e: String) -> String {
        if mode == Mode::Vpn
            && let Some(s) = engine::status().server
            && engine::dial(&s, Duration::from_secs(4)).is_err()
        {
            return format!("{} ({s})", t!("the server does not answer", "sunucu cevap vermiyor"));
        }
        match engine::log_tail(1).pop() {
            Some(l) => format!("{e} · {l}"),
            None => e,
        }
    }

    fn plan(&self, s: &Schedule) -> Value {
        let now = At::now();
        let monday = now.day - time::weekday(now.day) as i64;
        let days: Vec<Value> = (monday..monday + 7)
            .map(|d| {
                let slices: Vec<Value> = s.slices(d).into_iter().map(|(a, b, d)| json!({ "from": a, "to": b, "decision": d })).collect();
                json!({ "date": time::date_text(d), "slices": slices })
            })
            .collect();
        let next = s
            .next_change(now)
            .map(|(at, d)| json!({ "in": now.minutes_until(at), "date": time::date_text(at.day), "minute": at.minute, "decision": d }));
        json!({ "days": days, "now": { "day": time::weekday(now.day), "minute": now.minute }, "next": next })
    }
}

fn settled(s: &Status) -> bool {
    matches!(s.phase, Phase::Off | Phase::On)
}

fn mode_name(m: Mode) -> &'static str {
    match m {
        Mode::Off => t!("Tunnel off", "Tünel kapalı"),
        Mode::Dpi => t!("DPI on", "DPI açık"),
        Mode::Vpn => t!("VPN on", "VPN açık"),
    }
}

fn rule_name(d: &Decision) -> String {
    use schedule::Why;
    match (d.why, d.name.is_empty()) {
        (Why::Day, _) => t!("the day's mode", "günün modu").into(),
        (_, false) => d.name.clone(),
        (Why::Exception, _) => t!("special date", "özel tarih").into(),
        _ => t!("hour rule", "saat kuralı").into(),
    }
}

impl Module for Tunnel {
    fn state(&self) -> Value {
        let c = self.config.get();
        let plan = self.plan(&c.schedule);
        let l = self.live();
        json!({
            "status": l.status,
            "counts": l.counts.map(|(_, c)| c),
            "speed": l.speed,
            "version": l.version,
            "latest": l.latest.as_ref().filter(|n| l.version.as_ref().is_some_and(|v| engine::newer(n, v))),
            "granted": l.granted,
            "networks": l.networks,
            "busy": l.busy,
            "error": l.error,
            "decision": l.decision,
            "retry": l.retry.map(|(n, at)| json!({ "tries": n, "in": at.saturating_duration_since(Instant::now()).as_secs() })),
            "testing": l.testing,
            "test": l.test,
            "server_link": l.server_link,
            "config": c,
            "plan": plan,
        })
    }

    fn call(&self, method: &str, args: Value) -> Result<Value, String> {
        match method {
            "mode" => {
                let mode = arg(args["mode"].clone())?;
                // Önce düzen bekletilir: değişim sürerken döngü araya girmesin.
                self.hold(mode);
                if let Err(e) = self.switch(mode, t!("by hand", "elle"), true) {
                    self.config.update(|c| c.hold = None);
                    return Err(e);
                }
            }
            "resume" => {
                self.config.update(|c| c.hold = None);
                self.live().applied = None;
                self.stop.wake();
            }
            // Bağlantı önce denenir; çalışmazsa tunnel hiçbir şeyi değiştirmez.
            "link" => {
                let link: String = arg(args["link"].clone())?;
                if engine::place(&link).is_none() {
                    return Err(t!("this is not a tunnel link: it begins with tunnel:", "bu bir tunnel bağlantısı değil: tunnel: ile başlar").into());
                }
                let _one = self.switching.lock().unwrap_or_else(|e| e.into_inner());
                self.hold(Mode::Vpn);
                self.live().busy = Some(Mode::Vpn);
                self.push();
                let r = engine::run(&["on", link.trim()]).map(|_| ());
                if r.is_err() {
                    self.config.update(|c| c.hold = None);
                }
                self.finish(Mode::Vpn, t!("new link", "yeni bağlantı"), &r);
                r?;
            }
            "config" => {
                let schedule_changed = args.get("schedule").is_some();
                self.config.patch(args)?;
                if schedule_changed {
                    let mut l = self.live();
                    l.applied = None;
                    l.retry = None;
                }
                self.stop.wake();
            }
            "grant" => {
                tasks::grant(args["install"].as_bool().unwrap_or(false))?;
                self.refresh_engine();
                self.stop.wake();
            }
            "revoke" => {
                tasks::revoke()?;
                self.refresh_engine();
            }
            "check_update" => {
                let v = engine::latest()?;
                self.live().latest = Some(v.clone());
                self.push();
                return Ok(json!({ "latest": v }));
            }
            "update" => {
                if self.live().granted {
                    tasks::run("update", Duration::from_secs(300))?;
                } else {
                    engine::run(&["update"])?;
                }
                self.refresh_engine();
            }
            "test" => {
                if std::mem::replace(&mut self.live().testing, true) {
                    return Ok(Value::Null);
                }
                self.live().test.clear();
                self.push();
                let site = self.config.with(|c| c.test_site.clone());
                net::test(&site, engine::status().server.as_deref(), |s| {
                    self.live().test.push(s);
                    self.push();
                });
                self.live().testing = false;
            }
            "ping" => {
                let s = engine::status().server.ok_or(t!("no server", "sunucu yok"))?;
                return engine::dial(&s, Duration::from_secs(4)).map(|d| json!(d.as_millis() as u64));
            }
            "report" => return engine::run(&["report"]).map(|said| json!(said)),
            "serve" => {
                let address: Option<String> = arg(args["address"].clone())?;
                let mut words = vec!["server"];
                words.extend(address.as_deref().map(str::trim).filter(|a| !a.is_empty()));
                let said = engine::run(&words)?;
                self.live().server_link = said.split_whitespace().find(|w| w.starts_with("tunnel:")).map(str::to_string);
                self.push();
                return Ok(json!(said));
            }
            "serve_off" => {
                engine::run(&["server", "off"])?;
                self.live().server_link = None;
            }
            "log" => return Ok(json!(engine::log_tail(200))),
            "history" => return Ok(json!(self.history.get())),
            "usage" => {
                self.save_usage();
                return Ok(json!(self.usage.get()));
            }
            "apps" => {
                let mut names: Vec<String> = win::processes().into_iter().map(|(_, n)| n).filter(|n| n.to_lowercase().ends_with(".exe")).collect();
                names.sort_by_key(|n| n.to_lowercase());
                names.dedup();
                return Ok(json!(names));
            }
            _ => return Err(format!("{method}?")),
        }
        self.push();
        Ok(Value::Null)
    }

    /// Tünel winloom'dan bağımsız bir hizmettir: modül kapanınca olduğu gibi kalır.
    fn stop(&self) {
        self.stop.stop();
    }

    fn summary(&self) -> Option<Summary> {
        let l = self.live();
        let s = l.status.as_ref()?;
        if !s.installed {
            return Summary::new(t!("Not installed", "Kurulu değil"), "", Tone::Plain);
        }
        let detail = match (&l.decision, self.config.with(|c| c.hold.is_some())) {
            (_, true) => t!("chosen by hand", "elle seçildi").to_string(),
            (Some(d), _) => rule_name(d),
            _ => s.server.clone().filter(|_| s.mode == Mode::Vpn).unwrap_or_default(),
        };
        let (value, tone) = match (s.mode, s.phase) {
            (Mode::Off, _) => (t!("Off", "Kapalı"), Tone::Plain),
            (_, Phase::Starting) => (t!("Connecting", "Bağlanıyor"), Tone::Warn),
            (Mode::Dpi, _) => ("DPI", Tone::Good),
            (Mode::Vpn, _) => ("VPN", Tone::Good),
        };
        Summary::new(value, detail, tone)
    }

    fn actions(&self) -> Vec<Action> {
        let mode = |m: &str, en, tr| Action { method: "mode", args: json!({ "mode": m }), title: Text::new(en, tr), tray: true };
        vec![
            mode("vpn", "Tunnel: VPN", "Tünel: VPN"),
            mode("dpi", "Tunnel: DPI", "Tünel: DPI"),
            mode("off", "Tunnel: off", "Tünel: kapat"),
            Action { method: "resume", args: Value::Null, title: Text::new("Tunnel: back to the schedule", "Tünel: düzene dön"), tray: false },
        ]
    }
}
