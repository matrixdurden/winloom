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

/// Bütün ekranların 24 bitlik görüntüsü: BMP dosyasının piksel sırası (alttan üste, satırlar 4 bayta tam).
pub fn pixels(s: &Scene, cursor: bool) -> Result<Vec<u8>, String> {
    let (w, h) = s.size;
    let stride = (w as usize * 3).next_multiple_of(4);
    let mut out = vec![0u8; stride * h as usize];
    let mut info = BITMAPINFO { bmiHeader: header(w, h, 24), ..Default::default() };
    unsafe {
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let bmp = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(dc, bmp.into());
        let ok = BitBlt(dc, 0, 0, w, h, Some(screen), s.origin.0, s.origin.1, SRCCOPY | CAPTUREBLT);
        if cursor {
            draw_cursor(dc, s);
        }
        SelectObject(dc, old);
        let lines = GetDIBits(dc, bmp, 0, h as u32, Some(out.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
        ok.map_err(|e| e.message())?;
        if lines != h {
            return Err("GetDIBits".into());
        }
    }
    Ok(out)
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

pub fn write_bmp(path: &Path, (w, h): (i32, i32), px: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut f = std::fs::File::create(path)?;
    let mut head = Vec::with_capacity(54);
    head.extend(b"BM");
    head.extend((54 + px.len() as u32).to_le_bytes());
    head.extend([0; 4]);
    head.extend(54u32.to_le_bytes());
    head.extend(40u32.to_le_bytes());
    head.extend(w.to_le_bytes());
    head.extend(h.to_le_bytes());
    head.extend(1u16.to_le_bytes());
    head.extend(24u16.to_le_bytes());
    head.extend([0; 24]);
    f.write_all(&head)?;
    f.write_all(px)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ekran_kopyalanir() {
        let s = scene();
        assert!(!s.monitors.is_empty() && s.size.0 > 0);
        let px = pixels(&s, true).unwrap();
        assert_eq!(px.len(), (s.size.0 as usize * 3).next_multiple_of(4) * s.size.1 as usize);
        println!("{s:?}");
    }
}
