//! Simgeler: kabuktan büyük boyda alınır, aynı görsel boya getirilir ve PNG olarak `icons/` altına yazılır;
//! arayüz dosyayı gösterir. Dosyanın adı içeriğinden gelir: simge değişirse adres de değişir.

use std::fs::File;
use std::hash::{Hash, Hasher};
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{DeleteObject, HPALETTE};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Interface, PCWSTR};

use crate::pins::IconSource;
use winloom_core::win::wide;

/// Simgeyi (ya da `thumb` ise dosyanın küçük resmini) `dir` altına yazar; dosyanın yolu döner.
pub fn save(dir: &Path, src: &IconSource, px: u32, thumb: bool) -> Option<PathBuf> {
    let wic: IWICImagingFactory = unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }.ok()?;
    let mut data = pixels(&wic, src, px, thumb)?;
    for p in data.chunks_exact_mut(4) {
        // Önçarpımlı BGRA → düz RGBA.
        let a = p[3] as u32;
        let un = |v: u8| if a == 0 { 0 } else { (v as u32 * 255 / a).min(255) as u8 };
        (p[0], p[1], p[2]) = (un(p[2]), un(p[1]), un(p[0]));
    }
    let mut hash = std::hash::DefaultHasher::new();
    data.hash(&mut hash);
    let path = dir.join(format!("{:016x}.png", hash.finish()));
    if !path.exists() {
        std::fs::create_dir_all(dir).ok()?;
        let mut e = png::Encoder::new(BufWriter::new(File::create(&path).ok()?), px, px);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        e.write_header().ok()?.write_image_data(&data).ok()?;
    }
    Some(path)
}

/// `px` × `px` piksellik simge, 32 bit önçarpımlı BGRA.
fn pixels(wic: &IWICImagingFactory, src: &IconSource, size: u32, thumb: bool) -> Option<Vec<u8>> {
    let cx = size as i32;
    let bmp = match src {
        // Resim dosyası (tarayıcı uygulamasının ikonu): olduğu gibi okunur.
        IconSource::Shell(target) if target.to_lowercase().ends_with(".png") => unsafe {
            let t = wide(target);
            let d = wic
                .CreateDecoderFromFilename(PCWSTR(t.as_ptr()), None, GENERIC_READ, WICDecodeMetadataCacheOnLoad)
                .ok()?;
            d.GetFrame(0).ok()?.cast::<IWICBitmapSource>().ok()?
        },
        IconSource::Shell(target) => unsafe {
            let t = wide(target);
            let f: IShellItemImageFactory = SHCreateItemFromParsingName(PCWSTR(t.as_ptr()), None).ok()?;
            let h = f.GetImage(SIZE { cx, cy: cx }, if thumb { SIIGBF_RESIZETOFIT } else { SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK }).ok()?;
            let b = wic.CreateBitmapFromHBITMAP(h, HPALETTE::default(), WICBitmapUseAlpha);
            let _ = DeleteObject(h.into());
            b.ok()?.cast::<IWICBitmapSource>().ok()?
        },
        IconSource::Window(h) => unsafe {
            let hwnd = HWND(*h as *mut _);
            let mut r = 0usize;
            let _ = SendMessageTimeoutW(
                hwnd,
                WM_GETICON,
                WPARAM(ICON_BIG as usize),
                LPARAM(0),
                SMTO_ABORTIFHUNG | SMTO_BLOCK,
                100,
                Some(&mut r),
            );
            if r == 0 {
                r = GetClassLongPtrW(hwnd, GCLP_HICON);
            }
            if r == 0 {
                return None;
            }
            wic.CreateBitmapFromHICON(HICON(r as *mut _)).ok()?.cast::<IWICBitmapSource>().ok()?
        },
    };
    unsafe {
        let conv = wic.CreateFormatConverter().ok()?;
        conv.Initialize(&bmp, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)
            .ok()?;
        let (mut w, mut h) = (0u32, 0u32);
        conv.GetSize(&mut w, &mut h).ok()?;
        let mut px = vec![0u8; (w * h * 4) as usize];
        conv.CopyPixels(std::ptr::null(), w * 4, &mut px).ok()?;
        unframe(&mut px, w as usize, h as usize);
        let (pixels, side) = normalize(&px, w as usize, h as usize, thumb)?;
        let side = side as u32;
        let norm = wic.CreateBitmapFromMemory(side, side, &GUID_WICPixelFormat32bppPBGRA, side * 4, &pixels).ok()?;
        // Yüksek kaliteli kübik ölçekleme: küçük kaynak bulanık, büyüğü tırtıklı olmasın.
        let scaler = wic.CreateBitmapScaler().ok()?;
        scaler.Initialize(&norm, size, size, WICBitmapInterpolationModeHighQualityCubic).ok()?;
        let mut out = vec![0u8; (size * size * 4) as usize];
        scaler.CopyPixels(std::ptr::null(), size * 4, &mut out).ok()?;
        Some(out)
    }
}

/// Simgenin çevresindeki yarı saydam çerçeveyi siler: Windows küçük simgeleri ince bir karenin ortasında verir,
/// Brave'in PWA simgelerinde de iki piksellik gri bir halka vardır. Kenara kadar dolu (opak) simge olduğu gibi kalır.
fn unframe(px: &mut [u8], w: usize, h: usize) {
    for _ in 0..4 {
        let Some((l, t, r, b)) = bounds(px, w, h, 12) else { return };
        let ring: Vec<usize> = (l..r).flat_map(|x| [t * w + x, (b - 1) * w + x]).chain((t..b).flat_map(|y| [y * w + l, y * w + r - 1])).collect();
        let faint = ring.iter().filter(|i| (12..130).contains(&px[**i * 4 + 3])).count();
        if faint * 10 < ring.len() * 9 {
            return;
        }
        for i in ring {
            px[i * 4..i * 4 + 4].fill(0);
        }
    }
}

/// Alfası en az `min` olan piksellerin çevresi: sol, üst, sağ, alt.
fn bounds(px: &[u8], w: usize, h: usize, min: u8) -> Option<(usize, usize, usize, usize)> {
    let (mut l, mut t, mut r, mut b) = (w, h, 0, 0);
    for (i, _) in px.chunks_exact(4).enumerate().filter(|(_, p)| p[3] >= min) {
        let (x, y) = (i % w, i / w);
        (l, t, r, b) = (l.min(x), t.min(y), r.max(x + 1), b.max(y + 1));
    }
    (r > 0).then_some((l, t, r, b))
}

/// İkonları aynı görsel boya getirir: boş kenarlar kırpılır, içerik kare bir tuvalin ortasına
/// sabit oranda yerleşir. Kenara kadar dolu kare karolar (Claude, Store uygulamaları) biraz daha
/// küçük tutulur: aynı genişlikte bir kare, bir daireden iri görünür.
fn normalize(px: &[u8], w: usize, h: usize, thumb: bool) -> Option<(Vec<u8>, usize)> {
    let (l, t, r, b) = bounds(px, w, h, 32)?;
    let solid = px.chunks_exact(4).filter(|p| p[3] >= 32).count();
    let (bw, bh) = (r - l, b - t);
    let coverage = solid as f32 / (bw * bh) as f32;
    let fill = if thumb {
        1.0
    } else if coverage > 0.9 && bw.abs_diff(bh) * 10 < bw { 0.80 } else { 0.92 };
    let content = bw.max(bh);
    let side = ((content as f32 / fill).round() as usize).max(content);
    let (ox, oy) = ((side - bw) / 2, (side - bh) / 2);
    let mut out = vec![0u8; side * side * 4];
    for y in 0..bh {
        let src = ((t + y) * w + l) * 4;
        let dst = ((oy + y) * side + ox) * 4;
        out[dst..dst + bw * 4].copy_from_slice(&px[src..src + bw * 4]);
    }
    Some((out, side))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bos_kenar_kirpilir() {
        // 10×10 tuvalin ortasında 4×4 dolu kare.
        let mut px = vec![0u8; 400];
        for y in 3..7 {
            for x in 3..7 {
                px[(y * 10 + x) * 4 + 3] = 255;
            }
        }
        let (out, side) = normalize(&px, 10, 10, false).unwrap();
        assert_eq!(side, 5); // kare karo: 4 / 0,80
        assert_eq!(out.chunks(4).filter(|p| p[3] == 255).count(), 16);
        assert!(normalize(&[0; 400], 10, 10, false).is_none());
    }

    #[test]
    fn cerceve_silinir() {
        let mut px = vec![0u8; 400];
        for i in 0..10 {
            for p in [i, 90 + i, i * 10, i * 10 + 9] {
                px[p * 4 + 3] = 50;
            }
        }
        px[44 * 4 + 3] = 255;
        unframe(&mut px, 10, 10);
        assert_eq!(bounds(&px, 10, 10, 1), Some((4, 4, 5, 5)));
        let mut full = vec![255u8; 400];
        unframe(&mut full, 10, 10);
        assert_eq!(bounds(&full, 10, 10, 255), Some((0, 0, 10, 10)));
    }
}
