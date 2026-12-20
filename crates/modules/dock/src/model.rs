//! Dock'taki liste: sabitlenenler, yanlarında açık olanlar. Kim önde, kim dikkat istiyor, tıklanınca ne olur.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

use crate::bars::{Bar, Flyout};
use crate::pins::{self, IconSource, Pin, Running};
use crate::wins::{self, Win, h};
use crate::{Dock, act, shell, status, taskbar};

const LAUNCH_MAX: Duration = Duration::from_secs(8);

pub struct Item {
    /// Sabitliyse hedefi (küçük harf), değilse grubun anahtarı.
    pub id: String,
    pub name: String,
    pub icon: IconSource,
    /// Açılacak (ve sabitlenince saklanacak) hedef.
    pub target: Option<String>,
    pub pin: Option<Pin>,
    pub windows: Vec<isize>,
}

impl Item {
    pub fn folder(&self) -> bool {
        self.pin.as_ref().is_some_and(|p| p.folder)
    }

    fn is_app(&self, aumid: &str) -> bool {
        self.id.eq_ignore_ascii_case(aumid) || self.pin.as_ref().and_then(|p| p.aumid.as_deref()).is_some_and(|a| a.eq_ignore_ascii_case(aumid))
    }
}

pub struct Icon {
    pub url: Option<String>,
    pub px: u32,
    pub tries: u32,
}

#[derive(Default)]
pub struct Live {
    pub pins: Vec<Pin>,
    pub items: Vec<Item>,
    /// Sabitlenmemiş uygulamaların görünme sırası.
    order: Vec<String>,
    running: HashMap<String, Running>,
    /// Dock dışındaki son öndeki pencere.
    pub front: isize,
    /// Pencerelerin en son öne geldiği an.
    used: HashMap<isize, Instant>,
    /// Art arda tıklamayla pencereler arasında dolaşma: öğe, sıra, yer, son tıklama.
    cycle: Option<(String, Vec<isize>, usize, Instant)>,
    launched: HashMap<String, Instant>,
    /// Yanıp sönen pencereler ve bildirim sayaçları.
    flashing: HashSet<isize>,
    badges: HashMap<String, u32>,
    titles: HashMap<isize, (String, Instant)>,
    pub icons: HashMap<String, Icon>,
    pub bars: Vec<Bar>,
    pub flyout: Flyout,
    pub status: status::View,
    /// Arayüze giden son durum: aynısı yeniden gönderilmez.
    pub sent: Value,
}

/// Pencereleri sabitlenenlere dağıtır, kalanları uygulamaya göre gruplar.
fn arrange(pins: &[Pin], wins: &[Win], order: &mut Vec<String>, mut describe: impl FnMut(&Win, &str) -> Running) -> Vec<Item> {
    let mut items: Vec<Item> = pins
        .iter()
        .map(|p| Item {
            id: p.target.to_lowercase(),
            name: p.name.clone(),
            icon: IconSource::Shell(p.icon.clone()),
            target: Some(p.target.clone()),
            pin: Some(p.clone()),
            windows: Vec::new(),
        })
        .collect();
    let mut extra: Vec<Item> = Vec::new();
    for w in wins {
        if let Some(it) = items.iter_mut().find(|it| it.pin.as_ref().is_some_and(|p| p.owns(w))) {
            it.windows.push(w.hwnd);
            continue;
        }
        let key = w.key();
        if let Some(it) = extra.iter_mut().find(|it| it.id == key) {
            it.windows.push(w.hwnd);
            continue;
        }
        let r = describe(w, &key);
        extra.push(Item { id: key, name: r.name, icon: r.icon, target: r.pin, pin: None, windows: vec![w.hwnd] });
    }
    order.retain(|k| extra.iter().any(|it| it.id == *k));
    for it in &extra {
        if !order.contains(&it.id) {
            order.push(it.id.clone());
        }
    }
    extra.sort_by_key(|it| order.iter().position(|k| *k == it.id));
    items.extend(extra);
    items
}

/// Sıradaki pencere: uygulama öndeyse dolaşılır, değilse en son kullanılan gelir. `order` en yeniden eskiye.
fn next_window(order: &[isize], front: isize, step: i32) -> isize {
    match order.iter().position(|w| *w == front) {
        Some(i) => order[(i as i32 + step).rem_euclid(order.len() as i32) as usize],
        None => order[0],
    }
}

impl Dock {
    /// Pencere listesini yeniler (dock'un iş parçacığında).
    pub fn refresh(&self) {
        taskbar::keep_hidden();
        let wins = wins::windows();
        shell::set_known(wins.iter().map(|w| w.hwnd));
        let fg = unsafe { GetForegroundWindow() };
        let mut l = self.live();
        let l = &mut *l;
        if !fg.is_invalid() && !l.bars.iter().any(|b| b.hwnd == fg.0 as isize) {
            l.front = fg.0 as isize;
            l.used.insert(l.front, Instant::now());
        }
        let alive: HashSet<isize> = wins.iter().map(|w| w.hwnd).collect();
        l.used.retain(|w, _| alive.contains(w));
        l.titles.retain(|w, _| alive.contains(w));
        for w in &alive {
            l.titles.entry(*w).or_insert_with(|| (wins::title(h(*w)), Instant::now()));
        }
        let front = l.front;
        l.flashing.retain(|w| alive.contains(w) && *w != front);
        let running = &mut l.running;
        l.items = arrange(&l.pins, &wins, &mut l.order, |w, key| {
            // Taşıyıcı süreçteki pencerenin adı başlığıdır, değişebilir.
            if w.standalone() {
                return pins::running(w);
            }
            running.entry(key.into()).or_insert_with(|| pins::running(w)).clone()
        });
        let items = &l.items;
        l.badges.retain(|id, _| items.iter().any(|it| it.id == *id && !it.windows.contains(&front)));
        l.launched.retain(|id, t| t.elapsed() < LAUNCH_MAX && items.iter().any(|it| it.id == *id && it.windows.is_empty()));
        l.icons.retain(|id, _| !id.starts_with("pencere:") || items.iter().any(|it| it.icon.id() == *id));
        self.request_icons(l);
        self.cover_bars(l);
        self.send(l);
    }

    pub fn view(&self, l: &Live) -> Value {
        let items: Vec<Value> = l
            .items
            .iter()
            .map(|it| {
                let windows: Vec<(isize, usize)> = it.windows.iter().map(|w| (*w, l.bars.iter().position(|b| b.holds(*w)).unwrap_or(0))).collect();
                json!({
                    "id": it.id,
                    "name": it.name,
                    "icon": l.icons.get(&it.icon.id()).and_then(|i| i.url.as_ref()),
                    "target": it.target,
                    "pinned": it.pin.is_some(),
                    "folder": it.folder(),
                    "windows": windows,
                    "front": it.windows.contains(&l.front),
                    "flash": it.windows.iter().any(|w| l.flashing.contains(w)),
                    "badge": l.badges.get(&it.id).copied().unwrap_or(0),
                    "launching": l.launched.contains_key(&it.id),
                })
            })
            .collect();
        json!({
            "config": self.config.get(),
            "items": items,
            "status": l.status,
            "bars": l.bars.iter().map(|b| json!({ "label": b.label, "cover": b.cover })).collect::<Vec<_>>(),
            "screens": l.bars.first().map_or(1, |b| b.screens),
        })
    }

    pub fn send(&self, l: &mut Live) {
        let v = self.view(l);
        if v != l.sent {
            l.sent = v.clone();
            self.ctx.push(v);
        }
    }

    pub fn push(&self) {
        self.send(&mut self.live());
    }

    // --- Tıklama ---

    /// Simgeye tıklandı: kapalıysa açar, arkadaysa öne getirir, tek penceresi öndeyse küçültür; birden çok
    /// penceresi varsa art arda tıklamalar en yeniden eskiye dolaşır.
    pub fn click(&self, id: &str, only: impl Fn(isize) -> bool) {
        let mut l = self.live();
        let front = l.front;
        let Some(it) = l.items.iter().find(|it| it.id == id) else { return };
        let windows: Vec<isize> = it.windows.iter().copied().filter(|w| only(*w)).collect();
        if windows.is_empty() {
            drop(l);
            return self.launch(id);
        }
        if windows == [front] {
            drop(l);
            return act::minimize(h(front));
        }
        let cycling = l.cycle.as_ref().is_some_and(|(i, order, _, t)| i == id && t.elapsed() < Duration::from_secs(3) && order.contains(&front));
        let target = if cycling {
            let (_, order, at, t) = l.cycle.as_mut().unwrap();
            *at = (*at + 1) % order.len();
            *t = Instant::now();
            order[*at]
        } else {
            let mut order = windows;
            order.sort_by_key(|w| std::cmp::Reverse(l.used.get(w).copied()));
            let at = (order[0] == front && order.len() > 1) as usize;
            let target = order[at];
            l.cycle = Some((id.into(), order, at, Instant::now()));
            target
        };
        drop(l);
        act::activate(h(target));
    }

    /// Tekerlek: uygulamanın pencereleri arasında, sabit sırayla.
    pub fn wheel(&self, id: &str, step: i32) {
        let target = {
            let l = self.live();
            let Some(it) = l.items.iter().find(|it| it.id == id && !it.windows.is_empty()) else { return };
            let mut order = it.windows.clone();
            order.sort_unstable();
            next_window(&order, l.front, step)
        };
        act::activate(h(target));
    }

    /// Uygulamayı açar (çalışıyorsa yeni pencere).
    pub fn launch(&self, id: &str) {
        let target = {
            let mut l = self.live();
            let Some(it) = l.items.iter().find(|it| it.id == id) else { return };
            let (target, bounce) = (it.target.clone(), it.windows.is_empty() && !it.folder());
            if bounce {
                l.launched.insert(id.into(), Instant::now());
                self.send(&mut l);
            }
            target
        };
        if let Some(t) = target {
            act::open(&t);
            shell::timer(shell::T_LAUNCH, LAUNCH_MAX.as_millis() as u32 + 200);
        }
    }

    /// Win+rakam.
    pub fn press_key(&self, n: usize) {
        let id = self.live().items.get(n).map(|it| it.id.clone());
        if let Some(id) = id {
            self.click(&id, |_| true);
        }
    }

    // --- Dikkat ---

    /// Windows bildirimi geldi: sayaç artar (uygulama öndeyse gerek yok).
    pub fn toast(&self, aumid: &str) {
        let mut l = self.live();
        let front = l.front;
        let Some(id) = l.items.iter().find(|it| it.is_app(aumid) && !it.windows.contains(&front)).map(|it| it.id.clone()) else { return };
        *l.badges.entry(id).or_default() += 1;
        self.send(&mut l);
    }

    /// Pencere dikkat istiyor (görev çubuğundaki yanıp sönme).
    pub fn attention(&self, hwnd: isize) {
        let mut l = self.live();
        if hwnd != l.front && l.items.iter().any(|it| it.windows.contains(&hwnd)) && l.flashing.insert(hwnd) {
            self.send(&mut l);
        }
    }

    /// Başlık değişmeden gelen "yeniden çizildi" dikkat isteğidir; ama başlık az önce değiştiyse (şarkı değişti,
    /// tarayıcı ardından küçük resmi yeniledi) sıradan bir güncellemedir.
    pub fn redrawn(&self, hwnd: isize) {
        let title = wins::title(h(hwnd));
        let calm = {
            let mut l = self.live();
            match l.titles.get(&hwnd) {
                Some((old, at)) if *old == title => at.elapsed() > Duration::from_secs(3),
                Some(_) => {
                    l.titles.insert(hwnd, (title, Instant::now()));
                    // Adı pencerenin başlığı olan öğe (Minecraft gibi).
                    if l.items.iter().any(|it| it.windows == [hwnd] && matches!(it.icon, IconSource::Window(_))) {
                        shell::post(shell::REFRESH, 0, 0);
                    }
                    false
                }
                None => false,
            }
        };
        if calm {
            self.attention(hwnd);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pin(target: &str, exe: &str) -> Pin {
        Pin { target: target.into(), name: target.into(), folder: false, aumid: None, exe: Some(exe.into()), icon: target.into() }
    }

    fn win(hwnd: isize, exe: &str) -> Win {
        Win { hwnd, exe: format!(r"C:\x\{exe}"), aumid: None, host: false }
    }

    fn describe(_: &Win, key: &str) -> Running {
        Running { name: key.into(), icon: IconSource::Shell(key.into()), pin: Some(key.into()) }
    }

    #[test]
    fn pencereler_dagilir() {
        let pins = [pin("A.lnk", "a.exe"), pin("B.lnk", "b.exe")];
        let mut order = vec!["kapanan.exe".to_string(), "d.exe".into(), "c.exe".into()];
        let wins = [win(1, "c.exe"), win(2, "a.exe"), win(3, "d.exe"), win(4, "a.exe"), win(5, "yeni.exe")];
        let items = arrange(&pins, &wins, &mut order, describe);
        let ids: Vec<&str> = items.iter().map(|i| i.id.as_str()).collect();
        // Sabitler yerinde, açıklar eski sıralarıyla, yeni olan sonda.
        assert_eq!(ids, ["a.lnk", "b.lnk", "d.exe", "c.exe", "yeni.exe"]);
        assert_eq!(items[0].windows, [2, 4]);
        assert!(items[1].windows.is_empty());
        assert_eq!(order, ["d.exe", "c.exe", "yeni.exe"]);
    }

    #[test]
    fn pencereler_arasinda_dolasilir() {
        assert_eq!(next_window(&[1, 2, 3], 3, 1), 1);
        assert_eq!(next_window(&[1, 2, 3], 1, -1), 3);
        assert_eq!(next_window(&[1, 2, 3], 9, 1), 1);
    }
}
