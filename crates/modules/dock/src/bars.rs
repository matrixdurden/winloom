//! Dock'un pencereleri: her ekranda bir webview. Pencere kenar boyunca uzanır ve menüye, önizlemeye yetecek
//! kadar geniştir; görünen ve tıklanan kısmını arayüzün bildirdiği bölge (`SetWindowRgn`) belirler. Böylece
//! menü açılırken webview yeniden boyutlanmaz, bölge dışındaki tıklama alttaki pencereye gider.

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

use crate::model::Live;
use crate::wins::{self, h};
use crate::{Dock, Edge, Hide, act, shell, taskbar};
use winloom_core::{WindowSpec, log};

/// Pencerenin kenardan içeri uzunluğu (DIP): menü ve önizleme buraya sığar.
const DEPTH_BOTTOM: f32 = 720.0;
const DEPTH_SIDE: f32 = 900.0;

#[derive(Clone, Copy, PartialEq, Default, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Cover {
    #[default]
    Clear,
    /// Öndeki pencere dock'un üstünde.
    Window,
    /// Tam ekran uygulama: dock tamamen saklı.
    Full,
}

/// Dock'un yanına taşınan Windows paneli (hızlı ayarlar, bildirimler).
#[derive(Default)]
pub struct Flyout {
    /// Az önce istendi: öne gelecek pencere beklenir.
    pending: Option<(Instant, Panel, usize)>,
    open: Option<(isize, Panel, usize)>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Panel {
    Quick,
    Notices,
}

#[derive(Default)]
pub struct Bar {
    pub label: String,
    pub hwnd: isize,
    pub monitor: RECT,
    /// Ekranın, görünen görev çubuğundan kalan kısmı.
    area: RECT,
    /// Pencerenin ekrandaki yeri.
    place: RECT,
    pub scale: f32,
    pub cover: Cover,
    pub screens: usize,
    /// Dock'un kendisi (büyümemiş hali), ekran pikseli; arayüz bildirene kadar boş.
    pub pill: RECT,
    /// Yer ayıran (appbar) görünmez pencere ve ayırdığı yer.
    appbar: isize,
    reserved: RECT,
    /// (pencere, DWM küçük resmi)
    thumbs: Vec<(isize, isize)>,
}

impl Bar {
    pub fn holds(&self, hwnd: isize) -> bool {
        on_monitor(hwnd, self.monitor)
    }

    /// Pencerenin sol üst köşesi: arayüzün verdiği konumlar buna göredir.
    pub fn origin(&self) -> (i32, i32) {
        (self.place.left, self.place.top)
    }
}

/// Pencerenin ortası bu ekranda mı.
pub fn on_monitor(hwnd: isize, m: RECT) -> bool {
    let r = wins::frame(h(hwnd));
    let (x, y) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
    x >= m.left && x < m.right && y >= m.top && y < m.bottom
}

/// Arayüzün verdiği dikdörtgen: pencere içinde, fiziksel piksel.
#[derive(Clone, Copy, Deserialize)]
pub struct Box4(i32, i32, i32, i32);

impl Box4 {
    fn rect(self) -> RECT {
        RECT { left: self.0, top: self.1, right: self.0 + self.2, bottom: self.1 + self.3 }
    }
}

struct Monitor {
    rect: RECT,
    scale: f32,
    primary: bool,
}

fn monitors() -> Vec<Monitor> {
    unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, lp: LPARAM) -> windows::core::BOOL {
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        unsafe {
            let (mut x, mut y) = (96, 96);
            let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
            if GetMonitorInfoW(m, &mut mi).as_bool() {
                (*(lp.0 as *mut Vec<Monitor>)).push(Monitor { rect: mi.rcMonitor, scale: x as f32 / 96.0, primary: mi.dwFlags & 1 != 0 });
            }
        }
        true.into()
    }
    let mut v: Vec<Monitor> = Vec::new();
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut v as *mut _ as isize)) };
    v.sort_by_key(|m| (!m.primary, m.rect.left, m.rect.top));
    v
}

/// Ekranın görünen görev çubuğundan kalan kısmı.
fn without(m: RECT, bar: Option<RECT>) -> RECT {
    let Some(b) = bar else { return m };
    let mut r = m;
    if b.right - b.left >= b.bottom - b.top {
        if b.top > m.top { r.bottom = b.top } else { r.top = b.bottom }
    } else if b.left > m.left {
        r.right = b.left
    } else {
        r.left = b.right
    }
    r
}

fn window_rect(area: RECT, edge: Edge, scale: f32) -> RECT {
    let (w, hh) = (area.right - area.left, area.bottom - area.top);
    let deep = |dip: f32, max: i32| ((dip * scale) as i32).min(max * 85 / 100);
    match edge {
        Edge::Bottom => RECT { top: area.bottom - deep(DEPTH_BOTTOM, hh), ..area },
        Edge::Left => RECT { right: area.left + deep(DEPTH_SIDE, w), ..area },
        Edge::Right => RECT { left: area.right - deep(DEPTH_SIDE, w), ..area },
    }
}

/// Ayrılacak yer: dock ve iki yanındaki boşluk.
fn band(area: RECT, pill: RECT, edge: Edge) -> RECT {
    let m = area;
    match edge {
        Edge::Bottom => RECT { top: pill.top - (m.bottom - pill.bottom), ..m },
        Edge::Left => RECT { right: pill.right + (pill.left - m.left), ..m },
        Edge::Right => RECT { left: pill.left - (m.right - pill.right), ..m },
    }
}

fn overlaps(a: RECT, b: RECT) -> bool {
    a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top
}

fn moved(r: RECT, by: RECT) -> RECT {
    RECT { left: r.left + by.left, top: r.top + by.top, right: r.right + by.left, bottom: r.bottom + by.top }
}

impl Dock {
    /// Pencereleri ekranlara yerleştirir; eksikleri açar, fazlaları kapatır.
    pub fn layout(&self) {
        let c = self.config.get();
        let all = monitors();
        let screens = all.len();
        let want: Vec<Monitor> = all.into_iter().take(if c.all_screens { 8 } else { 1 }).collect();
        for (i, m) in want.iter().enumerate() {
            let label = format!("dock-{i}");
            let area = without(m.rect, taskbar::rect_on(m.rect));
            let r = window_rect(area, c.edge, m.scale);
            let known = self.live().bars.get(i).map(|b| b.place);
            if known == Some(r) {
                let mut l = self.live();
                l.bars[i].screens = screens;
                continue;
            }
            let spec = WindowSpec {
                label: label.clone(),
                view: "dock",
                x: r.left,
                y: r.top,
                w: (r.right - r.left) as u32,
                h: (r.bottom - r.top) as u32,
                topmost: true,
                focusable: false,
                visible: false,
            };
            let hwnd = match self.ctx.host.open_window(spec) {
                Ok(w) => w,
                Err(e) => return log!("dock: pencere açılamadı: {e}"),
            };
            let mut l = self.live();
            if i >= l.bars.len() {
                l.bars.push(Bar::default());
                unsafe {
                    // Alt+Tab'da görünmez, "masaüstünü göster" onu saydamlaştırmaz.
                    let ex = GetWindowLongPtrW(h(hwnd), GWL_EXSTYLE);
                    SetWindowLongPtrW(h(hwnd), GWL_EXSTYLE, ex | (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) as isize);
                    let on = windows::core::BOOL::from(true);
                    let _ = DwmSetWindowAttribute(h(hwnd), DWMWA_EXCLUDED_FROM_PEEK, &on as *const _ as _, 4);
                }
            }
            let b = &mut l.bars[i];
            (b.label, b.hwnd, b.monitor, b.area, b.place, b.scale, b.screens) = (label, hwnd, m.rect, area, r, m.scale, screens);
        }
        let extra: Vec<Bar> = {
            let mut l = self.live();
            let keep = want.len().min(l.bars.len());
            l.bars.drain(keep..).collect()
        };
        for b in extra {
            self.drop_bar(b);
        }
        self.refresh();
        self.reserve();
    }

    fn drop_bar(&self, b: Bar) {
        self.ctx.host.close_window(&b.label);
        unreserve(b.appbar);
    }

    /// Kapanırken (dock'un iş parçacığında).
    pub fn release(&self) {
        let bars = std::mem::take(&mut self.live().bars);
        for b in bars {
            self.drop_bar(b);
        }
    }

    /// Arayüz yüklendi ve ilk bölgesini bildirdi: pencere görünür, görev çubuğu ancak şimdi saklanır
    /// (dock açılamazsa kullanıcı çubuksuz kalmasın).
    pub fn ready(&self) {
        if self.config.with(|c| c.replace) {
            taskbar::hide(&self.ctx.dir);
            shell::timer(shell::T_TRAY, 1500);
            shell::post(shell::LAYOUT, 0, 0);
        }
        self.update_cover();
    }

    /// Arayüzün görünen parçaları.
    pub fn region(&self, label: &str, rects: &[Box4], pill: Box4) {
        let mut l = self.live();
        let Some(b) = l.bars.iter_mut().find(|b| b.label == label) else { return };
        let (hwnd, first) = (b.hwnd, b.pill == RECT::default());
        let pill = moved(pill.rect(), b.place);
        let changed = b.pill != pill;
        b.pill = pill;
        drop(l);
        unsafe {
            let all = CreateRectRgn(0, 0, 0, 0);
            for r in rects {
                let one = CreateRectRgnIndirect(&r.rect());
                CombineRgn(Some(all), Some(all), Some(one), RGN_OR);
                let _ = DeleteObject(one.into());
            }
            SetWindowRgn(h(hwnd), Some(all), true);
        }
        if first {
            self.ready();
        }
        if changed {
            shell::post(shell::RESERVE, 0, 0);
            self.update_cover();
        }
    }

    // --- Ayrılan yer: hep görünür dock, büyütülen pencereleri kendi üstünde durdurur ---

    pub fn reserve(&self) {
        let (hide, edge) = self.config.with(|c| (c.hide, c.edge));
        let bars: Vec<(usize, isize, RECT, RECT, RECT)> =
            self.live().bars.iter().enumerate().map(|(i, b)| (i, b.appbar, b.area, b.pill, b.reserved)).collect();
        for (i, mut appbar, area, pill, old) in bars {
            if hide != Hide::Never || pill == RECT::default() {
                unreserve(appbar);
                self.set_reserved(i, 0, RECT::default());
                continue;
            }
            let want = band(area, pill, edge);
            if want == old && appbar != 0 {
                continue;
            }
            let side = match edge {
                Edge::Bottom => ABE_BOTTOM,
                Edge::Left => ABE_LEFT,
                Edge::Right => ABE_RIGHT,
            };
            unsafe {
                if appbar == 0 {
                    let Ok(w) = CreateWindowExW(WS_EX_TOOLWINDOW, w!("STATIC"), w!("dock"), WS_POPUP, 0, 0, 0, 0, None, None, None, None) else { return };
                    appbar = w.0 as isize;
                    SHAppBarMessage(ABM_NEW, &mut appbar_data(appbar));
                }
                let mut d = APPBARDATA { uEdge: side, rc: want, ..appbar_data(appbar) };
                SHAppBarMessage(ABM_SETPOS, &mut d);
            }
            self.set_reserved(i, appbar, want);
        }
    }

    fn set_reserved(&self, i: usize, appbar: isize, reserved: RECT) {
        if let Some(b) = self.live().bars.get_mut(i) {
            (b.appbar, b.reserved) = (appbar, reserved);
        }
    }

    pub fn explorer_restarted(&self) {
        if taskbar::hidden() {
            taskbar::hide(&self.ctx.dir);
        }
        for b in &mut self.live().bars {
            b.reserved = RECT::default();
            unreserve(std::mem::take(&mut b.appbar));
        }
        shell::post(shell::LAYOUT, 0, 0);
    }

    // --- Üstüne gelen pencere, tam ekran ---

    /// Öndeki pencere değişti: dock her zaman üstteki pencerelerin de üstüne çıkar, menüler kapanır.
    pub fn front_changed(&self, hwnd: HWND) {
        let target = hwnd.0 as isize;
        let mut l = self.live();
        if l.bars.iter().any(|b| b.hwnd == target) {
            return;
        }
        l.flyout.open = None;
        if let Some((_, panel, bar)) = l.flyout.pending.take_if(|p| p.0.elapsed() < Duration::from_secs(2)) {
            let class = wins::class_name(hwnd);
            if class == if panel == Panel::Quick { "ControlCenterWindow" } else { "Windows.UI.Core.CoreWindow" } {
                l.flyout.open = Some((target, panel, bar));
            }
        }
        for b in l.bars.iter().filter(|b| b.cover != Cover::Full && b.pill != RECT::default()) {
            let _ = unsafe { SetWindowPos(h(b.hwnd), Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS) };
        }
        drop(l);
        self.place_flyout();
        self.ctx.emit("front", Value::Null);
    }

    pub fn update_cover(&self) {
        self.place_flyout();
        let mut l = self.live();
        if self.cover_bars(&mut l) {
            self.send(&mut l);
        }
    }

    /// Her dock'un üstünü neyin örttüğüne bakar; tam ekranda pencereyi saklar. Değişti mi döner.
    pub fn cover_bars(&self, l: &mut Live) -> bool {
        let edge = self.config.with(|c| c.edge);
        let fg = unsafe { GetForegroundWindow() };
        let own = l.bars.iter().any(|b| b.hwnd == fg.0 as isize) || l.flyout.open.is_some_and(|f| f.0 == fg.0 as isize);
        let mut changed = false;
        for b in l.bars.iter_mut().filter(|b| b.pill != RECT::default()) {
            let cover = if own { Cover::Clear } else { cover(fg, b.monitor, zone(b.area, b.pill, edge)) };
            unsafe {
                if cover == Cover::Full {
                    let _ = ShowWindowAsync(h(b.hwnd), SW_HIDE);
                } else if b.cover == Cover::Full || !IsWindowVisible(h(b.hwnd)).as_bool() {
                    let _ = ShowWindowAsync(h(b.hwnd), SW_SHOWNA);
                }
            }
            changed |= cover != b.cover;
            b.cover = cover;
        }
        crate::keys::FULLSCREEN.store(l.bars.first().is_some_and(|b| b.cover == Cover::Full), std::sync::atomic::Ordering::Relaxed);
        changed
    }

    /// Menü açıkken dock odağı alır (oklar, Esc, başka yere tıklayınca kapanma); kapanınca geri verir.
    pub fn focus(&self, label: &str, on: bool) {
        let (bar, front) = {
            let l = self.live();
            (l.bars.iter().find(|b| b.label == label).map(|b| b.hwnd), l.front)
        };
        let Some(bar) = bar.map(h) else { return };
        unsafe {
            let ex = GetWindowLongPtrW(bar, GWL_EXSTYLE);
            let flag = WS_EX_NOACTIVATE.0 as isize;
            SetWindowLongPtrW(bar, GWL_EXSTYLE, if on { ex & !flag } else { ex | flag });
            if on {
                act::activate(bar);
            } else if GetForegroundWindow() == bar && IsWindow(Some(h(front))).as_bool() {
                act::activate(h(front));
            }
        }
    }

    // --- Pencere önizlemesi: DWM küçük resmi webview'in boş bıraktığı yere çizer ---

    /// Pencereleri ve küçük resimlerinin asıl boyunu verir (resim yoksa 0).
    pub fn preview(&self, label: &str, id: &str) -> Value {
        let mut l = self.live();
        let windows = l.items.iter().find(|it| it.id == id).map(|it| it.windows.clone()).unwrap_or_default();
        let Some(b) = l.bars.iter_mut().find(|b| b.label == label) else { return Value::Null };
        clear_thumbs(b);
        windows
            .into_iter()
            .map(|w| {
                let mut size = SIZE::default();
                if let Ok(t) = unsafe { DwmRegisterThumbnail(h(b.hwnd), h(w)) } {
                    size = unsafe { DwmQueryThumbnailSourceSize(t) }.unwrap_or_default();
                    if size.cx < 120 || size.cy < 60 {
                        // Küçültülmüş bazı pencerelerde yalnızca başlık şeridi vardır.
                        let _ = unsafe { DwmUnregisterThumbnail(t) };
                        size = SIZE::default();
                    } else {
                        b.thumbs.push((w, t));
                    }
                }
                json!({ "hwnd": w, "title": wins::title(h(w)), "w": size.cx, "h": size.cy })
            })
            .collect()
    }

    /// Küçük resimleri yerleştirir; listede olmayan kaldırılır, boş liste hepsini kaldırır.
    pub fn thumbs(&self, label: &str, places: &[(isize, Box4)]) {
        let mut l = self.live();
        let Some(b) = l.bars.iter_mut().find(|b| b.label == label) else { return };
        b.thumbs.retain(|(w, t)| {
            let Some((_, to)) = places.iter().find(|(p, _)| p == w) else {
                let _ = unsafe { DwmUnregisterThumbnail(*t) };
                return false;
            };
            let props = DWM_THUMBNAIL_PROPERTIES {
                dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY | DWM_TNP_SOURCECLIENTAREAONLY,
                rcDestination: to.rect(),
                opacity: 255,
                fVisible: true.into(),
                ..Default::default()
            };
            let _ = unsafe { DwmUpdateThumbnailProperties(*t, &props) };
            true
        });
    }

    // --- Windows'un panelleri ---

    /// Öne gelecek paneli bekler; `label` dock'u istedi.
    pub fn expect_flyout(&self, panel: Panel, label: &str) {
        let mut l = self.live();
        let bar = l.bars.iter().position(|b| b.label == label).unwrap_or(0);
        l.flyout.pending = Some((Instant::now(), panel, bar));
    }

    /// Panel (ekran boyunda saydam bir kap, içi alta yaslı) dock'un bitişiğine konur. Windows onu geri
    /// taşırsa konum değişimi yeniden buraya getirir.
    fn place_flyout(&self) {
        let edge = self.config.with(|c| c.edge);
        let Some((hwnd, at)) = ({
            let l = self.live();
            l.flyout.open.and_then(|(w, panel, bar)| {
                let b = l.bars.get(bar)?;
                let mut r = RECT::default();
                unsafe { GetWindowRect(h(w), &mut r) }.ok()?;
                let (w_, h_) = (r.right - r.left, r.bottom - r.top);
                let near = (4.0 * b.scale) as i32;
                let (x, y) = match edge {
                    Edge::Bottom if panel == Panel::Quick => (b.pill.right + 3 * near - w_, b.pill.top + near - h_),
                    Edge::Bottom => (b.monitor.right - w_, b.pill.top + near - h_),
                    Edge::Left => (b.pill.right, b.pill.bottom + near - h_),
                    Edge::Right => (b.pill.left - w_, b.pill.bottom + near - h_),
                };
                ((r.left - x).abs() > 2 || (r.top - y).abs() > 2).then_some((w, (x, y)))
            })
        }) else {
            return;
        };
        let _ = unsafe { SetWindowPos(h(hwnd), None, at.0, at.1, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
    }
}

fn clear_thumbs(b: &mut Bar) {
    for (_, t) in b.thumbs.drain(..) {
        let _ = unsafe { DwmUnregisterThumbnail(t) };
    }
}

fn appbar_data(hwnd: isize) -> APPBARDATA {
    APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: h(hwnd), ..Default::default() }
}

fn unreserve(appbar: isize) {
    if appbar != 0 {
        unsafe {
            SHAppBarMessage(ABM_REMOVE, &mut appbar_data(appbar));
            let _ = DestroyWindow(h(appbar));
        }
    }
}

/// Dock ve kenarla arasındaki boşluk: buraya giren pencere dock'u örter.
fn zone(area: RECT, pill: RECT, edge: Edge) -> RECT {
    match edge {
        Edge::Bottom => RECT { bottom: area.bottom, ..pill },
        Edge::Left => RECT { left: area.left, ..pill },
        Edge::Right => RECT { right: area.right, ..pill },
    }
}

fn cover(fg: HWND, m: RECT, zone: RECT) -> Cover {
    if fg.is_invalid() || wins::is_shell_window(fg) || unsafe { IsIconic(fg) }.as_bool() {
        return Cover::Clear;
    }
    let mut r = RECT::default();
    let _ = unsafe { GetWindowRect(fg, &mut r) };
    let covers = r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom;
    // Ekranı kaplayan görünmez katmanlar (saydam, araç ya da etkinleşmeyen pencereler) tam ekran uygulama değildir.
    let ex = unsafe { GetWindowLongW(fg, GWL_EXSTYLE) } as u32;
    if covers && ex & (WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0 | WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) != 0 {
        return Cover::Clear;
    }
    // Büyütülmüş pencere de ekranı kaplar ama çerçevelidir; kenarsız büyütülmüş pencere (çoğu oyun) tam ekrandır.
    let framed = unsafe { GetWindowLongW(fg, GWL_STYLE) } as u32 & (WS_CAPTION.0 | WS_THICKFRAME.0) != 0;
    if covers && (!unsafe { IsZoomed(fg) }.as_bool() || !framed) {
        return Cover::Full;
    }
    if overlaps(r, m) && exclusive(fg) {
        return Cover::Full;
    }
    if overlaps(wins::frame(fg), zone) { Cover::Window } else { Cover::Clear }
}

/// Windows'un kendi algısı: DirectX'in özel tam ekranı, sunum modu. Explorer'a soruluyor; pencere sürüklenirken
/// her adımda sorulmasın diye öndeki pencere için bir saniye saklanır.
fn exclusive(fg: HWND) -> bool {
    static LAST: std::sync::Mutex<Option<(isize, Instant, bool)>> = std::sync::Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((w, t, v)) = *last
        && w == fg.0 as isize
        && t.elapsed() < Duration::from_secs(1)
    {
        return v;
    }
    let v = matches!(unsafe { SHQueryUserNotificationState() }, Ok(QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE));
    *last = Some((fg.0 as isize, Instant::now(), v));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    const M: RECT = RECT { left: 0, top: 0, right: 1920, bottom: 1200 };

    #[test]
    fn pencere_kenara_yaslanir() {
        let r = window_rect(M, Edge::Bottom, 1.25);
        assert_eq!((r.left, r.right, r.bottom, r.top), (0, 1920, 1200, 300));
        let r = window_rect(M, Edge::Right, 1.0);
        assert_eq!((r.left, r.right), (1020, 1920));
        // Altta görünen görev çubuğu varsa onun üstünde.
        let bar = RECT { left: 0, top: 1140, right: 1920, bottom: 1200 };
        assert_eq!(without(M, Some(bar)).bottom, 1140);
        let side = RECT { left: 0, top: 0, right: 60, bottom: 1200 };
        assert_eq!(without(M, Some(side)).left, 60);
    }

    #[test]
    fn ayrilan_yer_iki_yani_kapsar() {
        let pill = RECT { left: 700, top: 1110, right: 1200, bottom: 1190 };
        assert_eq!(band(M, pill, Edge::Bottom).top, 1100);
        let pill = RECT { left: 10, top: 300, right: 90, bottom: 900 };
        assert_eq!(band(M, pill, Edge::Left).right, 100);
    }
}
