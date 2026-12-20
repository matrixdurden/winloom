//! Görüntünün gittiği yerler: pano, dosya, "farklı kaydet" penceresi.

use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::*;
use windows::core::{PCWSTR, w};
use winloom_core::{t, win};

const CF_DIB: u32 = 8;

/// Resimler klasörü (OneDrive'a taşınmışsa orası).
pub fn pictures() -> PathBuf {
    unsafe {
        SHGetKnownFolderPath(&FOLDERID_Pictures, KF_FLAG_DEFAULT, None)
            .ok()
            .and_then(|p| {
                let s = p.to_string().ok();
                CoTaskMemFree(Some(p.0.cast()));
                s
            })
            .map(PathBuf::from)
            .unwrap_or_default()
    }
}

/// PNG'yi panoya iki biçimde koyar: "PNG" (tarayıcı, Discord) ve DIB (Paint, Word).
pub fn copy(png: &[u8]) -> Result<(), String> {
    let dib = to_dib(png)?;
    let e = |e: windows::core::Error| format!("{}: {}", t!("the clipboard is busy", "pano meşgul"), e.message());
    unsafe {
        // Başka bir uygulama panoyu kısa süre tutuyor olabilir.
        let mut tries = 0;
        while let Err(x) = OpenClipboard(None) {
            tries += 1;
            if tries == 10 {
                return Err(e(x));
            }
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        let put = || -> windows::core::Result<()> {
            EmptyClipboard()?;
            SetClipboardData(CF_DIB, Some(global(&dib)?))?;
            SetClipboardData(RegisterClipboardFormatW(w!("PNG")), Some(global(png)?))?;
            Ok(())
        };
        let r = put().map_err(e);
        let _ = CloseClipboard();
        r
    }
}

unsafe fn global(bytes: &[u8]) -> windows::core::Result<HANDLE> {
    unsafe {
        let h = GlobalAlloc(GMEM_MOVEABLE, bytes.len())?;
        let p = GlobalLock(h);
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), p.cast(), bytes.len());
        let _ = GlobalUnlock(h);
        Ok(HANDLE(h.0))
    }
}

fn to_dib(png: &[u8]) -> Result<Vec<u8>, String> {
    let e = |e: png::DecodingError| e.to_string();
    let mut r = png::Decoder::new(std::io::Cursor::new(png)).read_info().map_err(e)?;
    let mut buf = vec![0; r.output_buffer_size().ok_or("png")?];
    let info = r.next_frame(&mut buf).map_err(e)?;
    let n = info.color_type.samples();
    if n < 3 || info.bit_depth != png::BitDepth::Eight {
        return Err("png".into());
    }
    let (w, h) = (info.width as usize, info.height as usize);
    let head = crate::grab::header(w as i32, h as i32, 32);
    let mut out = Vec::with_capacity(40 + w * h * 4);
    out.extend(unsafe { std::slice::from_raw_parts((&raw const head).cast::<u8>(), 40) });
    for row in buf[..w * h * n].chunks_exact(w * n).rev() {
        for p in row.chunks_exact(n) {
            out.extend([p[2], p[1], p[0], 255]);
        }
    }
    Ok(out)
}

/// `2026-12-20 22.11.40.png`; aynı saniyede ikincisi `(2)` alır.
pub fn file_in(dir: &Path) -> PathBuf {
    let base = winloom_core::time::Local::now().stamp().replace(':', ".");
    (1..).map(|i| dir.join(if i == 1 { format!("{base}.png") } else { format!("{base} ({i}).png") })).find(|p| !p.exists()).unwrap()
}

pub fn save(path: &Path, png: &[u8]) -> Result<(), String> {
    if let Some(d) = path.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    std::fs::write(path, png).map_err(|e| format!("{}: {e}", path.display()))
}

/// Windows'un "Farklı kaydet" penceresi; vazgeçilirse `None`.
pub fn ask_file(owner: isize, dir: &Path) -> Option<PathBuf> {
    win::com();
    let suggested = file_in(dir);
    unsafe {
        let d: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("PNG"), pszSpec: w!("*.png") }]).ok()?;
        d.SetDefaultExtension(w!("png")).ok()?;
        let name = win::wide(suggested.file_name()?);
        d.SetFileName(PCWSTR(name.as_ptr())).ok()?;
        show(&d, owner, dir)
    }
}

/// Klasör seçme penceresi.
pub fn ask_folder(owner: isize, dir: &Path) -> Option<PathBuf> {
    win::com();
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        d.SetOptions(d.GetOptions().ok()? | FOS_PICKFOLDERS).ok()?;
        show(&d, owner, dir)
    }
}

unsafe fn show(d: &IFileDialog, owner: isize, dir: &Path) -> Option<PathBuf> {
    let _ = std::fs::create_dir_all(dir);
    unsafe {
        if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(PCWSTR(win::wide(dir).as_ptr()), None) {
            let _ = d.SetDefaultFolder(&item);
        }
        d.Show(Some(HWND(owner as *mut _))).ok()?;
        let p = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0.cast()));
        s.map(PathBuf::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_dibe_cevrilir() {
        let mut png = Vec::new();
        let mut e = png::Encoder::new(&mut png, 2, 2);
        e.set_color(png::ColorType::Rgba);
        // İlk satır kırmızı, ikinci mavi.
        e.write_header().unwrap().write_image_data(&[255, 0, 0, 255, 255, 0, 0, 255, 0, 0, 255, 255, 0, 0, 255, 255]).unwrap();
        let d = to_dib(&png).unwrap();
        assert_eq!(d.len(), 40 + 16);
        // DIB alttan başlar: önce mavi satır, BGR sırasıyla.
        assert_eq!(&d[40..44], [255, 0, 0, 255]);
        assert_eq!(&d[48..52], [0, 0, 255, 255]);
    }
}
