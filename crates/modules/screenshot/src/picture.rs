//! Seçilen parça: ekrandan kırpılır, üstüne çizimler serilir, panoya BGRA olarak, dosyaya PNG olarak gider.

use std::path::Path;
use std::sync::OnceLock;

use crate::grab::{Area, Frame};
use winloom_core::t;

pub struct Picture {
    pub size: (usize, usize),
    /// Üstten alta BGRA, saydamsız.
    pub bgra: Vec<u8>,
    png: OnceLock<Vec<u8>>,
}

impl Picture {
    fn new(size: (usize, usize), bgra: Vec<u8>) -> Picture {
        Picture { size, bgra, png: OnceLock::new() }
    }

    pub fn crop(f: &Frame, area: Area) -> Result<Picture, String> {
        cut(f.bytes(), f.size, area)
    }

    pub fn read(path: &Path) -> Result<Picture, String> {
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        let (size, n, mut px) = decode(&bytes)?;
        for p in px.chunks_exact_mut(n) {
            p.swap(0, 2);
        }
        if n == 3 {
            px = px.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect();
        }
        let p = Picture::new(size, px);
        let _ = p.png.set(bytes);
        Ok(p)
    }

    /// Aynı boyda, saydam PNG'yi üstüne serer.
    pub fn lay(&mut self, png: &[u8]) -> Result<(), String> {
        let (size, n, px) = decode(png)?;
        if size != self.size || n != 4 {
            return Err(format!("çizim? {size:?} {n}"));
        }
        for (to, from) in self.bgra.chunks_exact_mut(4).zip(px.chunks_exact(4)) {
            let a = from[3] as u32;
            for (i, j) in [(0, 2), (1, 1), (2, 0)] {
                to[i] = ((from[j] as u32 * a + to[i] as u32 * (255 - a) + 127) / 255) as u8;
            }
        }
        Ok(())
    }

    pub fn png(&self) -> &[u8] {
        self.png.get_or_init(|| {
            let mut rgb = Vec::with_capacity(self.size.0 * self.size.1 * 3);
            for p in self.bgra.chunks_exact(4) {
                rgb.extend([p[2], p[1], p[0]]);
            }
            let mut out = Vec::new();
            let mut e = png::Encoder::new(&mut out, self.size.0 as u32, self.size.1 as u32);
            e.set_color(png::ColorType::Rgb);
            e.set_compression(png::Compression::Fast);
            // Belleğe yazmak ve doğru uzunlukta veri başarısız olmaz.
            e.write_header().and_then(|mut w| w.write_image_data(&rgb)).expect("png");
            out
        })
    }
}

fn decode(png: &[u8]) -> Result<((usize, usize), usize, Vec<u8>), String> {
    let e = |e: png::DecodingError| e.to_string();
    let mut r = png::Decoder::new(std::io::Cursor::new(png)).read_info().map_err(e)?;
    let mut buf = vec![0; r.output_buffer_size().ok_or("png")?];
    let info = r.next_frame(&mut buf).map_err(e)?;
    let n = info.color_type.samples();
    if n < 3 || info.bit_depth != png::BitDepth::Eight {
        return Err("png".into());
    }
    buf.truncate(info.buffer_size());
    Ok(((info.width as usize, info.height as usize), n, buf))
}

fn cut(px: &[u8], (w, h): (i32, i32), [x, y, cw, ch]: Area) -> Result<Picture, String> {
    let (x0, y0) = (x.clamp(0, w), y.clamp(0, h));
    let (x1, y1) = ((x + cw).clamp(x0, w), (y + ch).clamp(y0, h));
    let (cw, ch) = ((x1 - x0) as usize, (y1 - y0) as usize);
    if cw == 0 || ch == 0 {
        return Err(t!("That area is off the screen now", "O alan artık ekranın dışında").into());
    }
    let mut out = Vec::with_capacity(cw * ch * 4);
    for row in y0 as usize..y1 as usize {
        let start = (row * w as usize + x0 as usize) * 4;
        out.extend_from_slice(&px[start..start + cw * 4]);
    }
    Ok(Picture::new((cw, ch), out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kirpma_ve_cizim() {
        // 3x2 görüntü; üst satırın ikinci pikseli (1, 2, 3).
        let mut px = vec![255u8; 24];
        px[4..7].copy_from_slice(&[1, 2, 3]);
        let mut p = cut(&px, (3, 2), [1, 0, 5, 1]).unwrap();
        assert_eq!((p.size, &p.bgra[..3]), ((2, 1), &[1u8, 2, 3][..]));
        assert!(cut(&px, (3, 2), [9, 9, 4, 4]).is_err());

        let mut png = Vec::new();
        let mut e = png::Encoder::new(&mut png, 2, 1);
        e.set_color(png::ColorType::Rgba);
        // İlki saydam, ikincisi tam kırmızı.
        e.write_header().unwrap().write_image_data(&[9, 9, 9, 0, 255, 0, 0, 255]).unwrap();
        p.lay(&png).unwrap();
        assert_eq!(p.bgra, [1, 2, 3, 255, 0, 0, 255, 255]);
        let (size, n, back) = decode(p.png()).unwrap();
        assert_eq!((size, n, back), ((2, 1), 3, vec![3, 2, 1, 255, 0, 0]));
    }
}
