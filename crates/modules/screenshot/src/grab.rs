//! Ekranın kopyası ve o andaki pencereler.

use std::path::Path;

use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::BOOL;

/// x, y, genişlik, yükseklik; bütün ekranların sol üst köşesine göre piksel.
pub type Area = [i32; 4];

#[derive(Clone, Debug, serde::Serialize)]
pub struct Scene {
    /// Bütün ekranların kapladığı yer (gerçek koordinat).
    #[serde(skip)]
    pub origin: (i32, i32),
    pub size: (i32, i32),
    pub cursor: (i32, i32),
    pub monitors: Vec<Area>,
    /// Önden arkaya.
    pub windows: Vec<Area>,
}

fn area(r: RECT, (ox, oy): (i32, i32)) -> Area {
    [r.left - ox, r.top - oy, r.right - r.left, r.bottom - r.top]
}

struct Found {
    origin: (i32, i32),
    list: Vec<Area>,
}

unsafe extern "system" fn on_monitor(_: HMONITOR, _: HDC, r: *mut RECT, l: LPARAM) -> BOOL {
    let f = unsafe { &mut *(l.0 as *mut Found) };
    f.list.push(area(unsafe { *r }, f.origin));
    true.into()
}

unsafe extern "system" fn on_window(w: HWND, l: LPARAM) -> BOOL {
    let f = unsafe { &mut *(l.0 as *mut Found) };
    unsafe {
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(w, DWMWA_CLOAKED, (&raw mut cloaked).cast(), 4);
        let style = GetWindowLongPtrW(w, GWL_EXSTYLE) as u32;
        if !IsWindowVisible(w).as_bool() || IsIconic(w).as_bool() || cloaked != 0 || style & WS_EX_TRANSPARENT.0 != 0 {
            return true.into();
        }
        // Gölge payı olmadan, görünen çerçeve.
        let mut r = RECT::default();
        if DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS, (&raw mut r).cast(), size_of::<RECT>() as u32).is_err() {
            return true.into();
        }
        let a = area(r, f.origin);
        if a[2] >= 40 && a[3] >= 24 {
            f.list.push(a);
        }
    }
    true.into()
}

pub fn scene() -> Scene {
    unsafe {
        let m = |i| GetSystemMetrics(i);
        let origin = (m(SM_XVIRTUALSCREEN), m(SM_YVIRTUALSCREEN));
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let mut monitors = Found { origin, list: Vec::new() };
        let _ = EnumDisplayMonitors(None, None, Some(on_monitor), LPARAM(&raw mut monitors as isize));
        let mut windows = Found { origin, list: Vec::new() };
        let _ = EnumWindows(Some(on_window), LPARAM(&raw mut windows as isize));
        Scene { origin, size: (m(SM_CXVIRTUALSCREEN), m(SM_CYVIRTUALSCREEN)), cursor: (p.x - origin.0, p.y - origin.1), monitors: monitors.list, windows: windows.list }
    }
}

/// Bütün ekranların 32 bitlik (BGRA) kopyası. Doğrudan bir DIB'e çekilir: donuk pencere de, kırpma da
/// aynı belleği okur, arada kopya yoktur.
pub struct Frame {
    pub size: (i32, i32),
    bmp: HBITMAP,
    bits: *mut u8,
}

// Çekildikten sonra yalnızca okunur.
unsafe impl Send for Frame {}
unsafe impl Sync for Frame {}

impl Drop for Frame {
    fn drop(&mut self) {
        let _ = unsafe { DeleteObject(self.bmp.into()) };
    }
}

impl Frame {
    pub fn take(s: &Scene, cursor: bool) -> Result<Frame, String> {
        let (w, h) = s.size;
        let info = BITMAPINFO { bmiHeader: header(w, -h, 32), ..Default::default() };
        let mut bits = std::ptr::null_mut();
        unsafe {
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(Some(screen));
            let made = CreateDIBSection(Some(screen), &info, DIB_RGB_COLORS, &mut bits, None, 0);
            let done = made.map_err(|e| e.message()).and_then(|bmp| {
                let frame = Frame { size: s.size, bmp, bits: bits.cast() };
                let old = SelectObject(dc, bmp.into());
                let ok = BitBlt(dc, 0, 0, w, h, Some(screen), s.origin.0, s.origin.1, SRCCOPY | CAPTUREBLT);
                if cursor {
                    draw_cursor(dc, s);
                }
                let _ = GdiFlush();
                SelectObject(dc, old);
                ok.map_err(|e| e.message()).map(|()| frame)
            });
            let _ = DeleteDC(dc);
            ReleaseDC(None, screen);
            // GDI saydamlığı doldurmaz.
            done.inspect(|f| f.words().iter_mut().for_each(|p| *p |= 0xff00_0000))
        }
    }

    #[allow(clippy::mut_from_ref)]
    unsafe fn words(&self) -> &mut [u32] {
        unsafe { std::slice::from_raw_parts_mut(self.bits.cast(), self.size.0 as usize * self.size.1 as usize) }
    }

    /// Üstten alta BGRA.
    pub fn bytes(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.bits, self.size.0 as usize * self.size.1 as usize * 4) }
    }

    pub fn paint(&self, dc: HDC) {
        let (w, h) = self.size;
        let info = BITMAPINFO { bmiHeader: header(w, -h, 32), ..Default::default() };
        unsafe { SetDIBitsToDevice(dc, 0, 0, w as u32, h as u32, 0, 0, 0, h as u32, self.bits.cast(), &info, DIB_RGB_COLORS) };
    }
}

pub fn header(w: i32, h: i32, bits: u16) -> BITMAPINFOHEADER {
    BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: h, biPlanes: 1, biBitCount: bits, ..Default::default() }
}

unsafe fn draw_cursor(dc: HDC, s: &Scene) {
    let mut c = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() };
    unsafe {
        if GetCursorInfo(&mut c).is_err() || c.flags != CURSOR_SHOWING {
            return;
        }
        let mut i = ICONINFO::default();
        if GetIconInfo(c.hCursor.into(), &mut i).is_ok() {
            let _ = DrawIconEx(dc, s.cursor.0 - i.xHotspot as i32, s.cursor.1 - i.yHotspot as i32, c.hCursor.into(), 0, 0, 0, None, DI_NORMAL);
            let _ = DeleteObject(i.hbmMask.into());
            let _ = DeleteObject(i.hbmColor.into());
        }
    }
}

/// Sayfa için: büyüteç, renk ve gizleme aracı pikselleri buradan okur.
pub fn write_bmp(path: &Path, f: &Frame) -> std::io::Result<()> {
    use std::io::Write;
    let px = f.bytes();
    let head = header(f.size.0, -f.size.1, 32);
    let mut file = std::fs::File::create(path)?;
    let mut b = Vec::with_capacity(54);
    b.extend(b"BM");
    b.extend((54 + px.len() as u32).to_le_bytes());
    b.extend([0; 4]);
    b.extend(54u32.to_le_bytes());
    b.extend(unsafe { std::slice::from_raw_parts((&raw const head).cast::<u8>(), 40) });
    file.write_all(&b)?;
    file.write_all(px)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ekran_kopyalanir() {
        let s = scene();
        assert!(!s.monitors.is_empty() && s.size.0 > 0);
        let f = Frame::take(&s, true).unwrap();
        assert_eq!(f.bytes().len(), s.size.0 as usize * 4 * s.size.1 as usize);
        assert!(f.bytes().chunks_exact(4).all(|p| p[3] == 255));
        println!("{s:?}");
    }
}
