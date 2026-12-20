//! Ses çıkaran uygulamalar: düzeyleri, adları, simgeleri ve hangi çıkıştan çaldıkları.

use serde::Serialize;
use std::collections::HashMap;
use std::sync::Mutex;

use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::*;
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::Com::CLSCTX_ALL;
use windows::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO, PrivateExtractIconsW};
use windows::core::{Interface, PWSTR, Result};
use winloom_core::{t, win};

use crate::route;

/// Windows'un kendi sesleri (bildirim, uyarı) tek oturumda toplanır.
pub const SYSTEM: &str = "system";

/// Bir uygulamanın bir çıkıştaki ses oturumu.
pub struct Session {
    pub key: String,
    path: String,
    pid: u32,
    active: bool,
    volume: ISimpleAudioVolume,
    pub meter: IAudioMeterInformation,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct App {
    /// Exe'nin küçük harfle adı: kayıtta uygulama bununla bulunur.
    pub key: String,
    pub path: String,
    pub name: String,
    pub level: f32,
    pub muted: bool,
    pub active: bool,
    /// Yönlendirildiği çıkış; yoksa varsayılan.
    pub output: Option<String>,
}

pub fn process_path(pid: u32) -> Option<String> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let r = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(p);
        r.ok().map(|_| win::from_wide(&buf))
    }
}

pub fn key_of(path: &str) -> String {
    path.rsplit('\\').next().unwrap_or(path).to_lowercase()
}

pub fn sessions<'a>(outputs: impl Iterator<Item = &'a IMMDevice>) -> Vec<Session> {
    let mut out = Vec::new();
    for d in outputs {
        let mut read = || -> Result<()> {
            unsafe {
                let all = d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)?.GetSessionEnumerator()?;
                for i in 0..all.GetCount()? {
                    let Ok(c) = all.GetSession(i).and_then(|c| c.cast::<IAudioSessionControl2>()) else { continue };
                    let state = c.GetState()?;
                    if state == AudioSessionStateExpired {
                        continue;
                    }
                    let system = c.IsSystemSoundsSession().0 == 0;
                    let pid = if system { 0 } else { c.GetProcessId().unwrap_or(0) };
                    let path = if system { String::new() } else { process_path(pid).unwrap_or_default() };
                    if !system && path.is_empty() {
                        continue;
                    }
                    out.push(Session {
                        key: if system { SYSTEM.into() } else { key_of(&path) },
                        path,
                        pid,
                        active: state == AudioSessionStateActive,
                        volume: c.cast()?,
                        meter: c.cast()?,
                    });
                }
                Ok(())
            }
        };
        let _ = read();
    }
    out
}

/// Oturumları uygulama uygulama toplar: aynı uygulama birkaç süreçten, birkaç çıkıştan çalabilir.
pub fn list(sessions: &[Session]) -> Vec<App> {
    let mut apps: Vec<App> = Vec::new();
    for s in sessions {
        let (level, muted) = unsafe { (s.volume.GetMasterVolume().unwrap_or(1.0), s.volume.GetMute().is_ok_and(|m| m.as_bool())) };
        match apps.iter_mut().find(|a| a.key == s.key) {
            // Çalan oturumun düzeyi görünür: arkada kalmış eski oturumlar farklı olabilir.
            Some(a) => {
                if s.active && !a.active {
                    (a.level, a.muted, a.active) = (level, muted, true);
                }
            }
            None => apps.push(App {
                key: s.key.clone(),
                name: if s.key == SYSTEM { t!("Windows sounds", "Windows sesleri").into() } else { name(&s.path) },
                path: s.path.clone(),
                level,
                muted,
                active: s.active,
                output: if s.pid == 0 { None } else { route::get(s.pid) },
            }),
        }
    }
    // Yazı girişi gibi Windows parçaları bir oturum açıp hiç ses çıkarmaz.
    apps.retain(|a| a.active || !a.path.to_lowercase().contains(r"\windows\systemapps\"));
    // Windows sesleri sonda, çalanlar önde değil: sıra oynamasın.
    apps.sort_by_key(|a| (a.key == SYSTEM, a.name.to_lowercase()));
    apps
}

fn each<'a>(sessions: &'a [Session], key: &'a str) -> impl Iterator<Item = &'a Session> {
    sessions.iter().filter(move |s| s.key == key)
}

/// Uygulamanın bütün oturumlarına uygular; hiç oturumu yoksa `false`.
pub fn set(sessions: &[Session], key: &str, level: Option<f32>, muted: Option<bool>) -> bool {
    let mut any = false;
    for s in each(sessions, key) {
        any = true;
        unsafe {
            if let Some(v) = level {
                let _ = s.volume.SetMasterVolume(v.clamp(0.0, 1.0), std::ptr::null());
            }
            if let Some(m) = muted {
                let _ = s.volume.SetMute(m, std::ptr::null());
            }
        }
    }
    any
}

/// Uygulamayı verilen çıkışa yönlendirir; `None` varsayılana döndürür.
pub fn send_to(sessions: &[Session], key: &str, output: Option<&str>) -> std::result::Result<(), String> {
    let mut pids: Vec<u32> = each(sessions, key).map(|s| s.pid).filter(|p| *p != 0).collect();
    pids.sort();
    pids.dedup();
    pids.iter().try_for_each(|p| route::set(*p, output))
}

// --- Ad ve simge ---

fn name(path: &str) -> String {
    static NAMES: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
    let mut names = NAMES.lock().unwrap();
    let names = names.get_or_insert_default();
    names.entry(path.into()).or_insert_with(|| described(path).unwrap_or_else(|| stem(path))).clone()
}

fn stem(path: &str) -> String {
    let file = path.rsplit('\\').next().unwrap_or(path);
    file.rsplit_once('.').map_or(file, |(a, _)| a).into()
}

/// Exe'nin sürüm bilgisindeki açıklama ("Google Chrome").
fn described(path: &str) -> Option<String> {
    let file = win::wide(path);
    let file = windows::core::PCWSTR(file.as_ptr());
    unsafe {
        let size = GetFileVersionInfoSizeW(file, None);
        let mut data = vec![0u8; size as usize];
        GetFileVersionInfoW(file, None, size, data.as_mut_ptr().cast()).ok()?;
        let query = |q: &str| -> Option<(*mut std::ffi::c_void, u32)> {
            let q = win::wide(q);
            let (mut p, mut len) = (std::ptr::null_mut(), 0u32);
            (VerQueryValueW(data.as_ptr().cast(), windows::core::PCWSTR(q.as_ptr()), &mut p, &mut len).as_bool() && len > 0).then_some((p, len))
        };
        let (p, _) = query(r"\VarFileInfo\Translation")?;
        let (lang, page) = *p.cast::<(u16, u16)>();
        let (p, len) = query(&format!(r"\StringFileInfo\{lang:04x}{page:04x}\FileDescription"))?;
        let text = win::from_wide(std::slice::from_raw_parts(p.cast::<u16>(), len as usize));
        let text = text.trim();
        (!text.is_empty() && text.len() < 60).then(|| text.into())
    }
}

/// Exe'nin simgesi, `data:` adresi olarak.
pub fn icon(path: &str) -> Option<String> {
    const SIZE: i32 = 48;
    if path.encode_utf16().count() >= 260 {
        return None;
    }
    let mut file = [0u16; 260];
    for (a, b) in file.iter_mut().zip(path.encode_utf16()) {
        *a = b;
    }
    unsafe {
        let mut icons = [HICON::default()];
        if PrivateExtractIconsW(&file, 0, SIZE, SIZE, Some(&mut icons), None, 0) == 0 || icons[0].is_invalid() {
            return None;
        }
        let mut info = ICONINFO::default();
        let got = GetIconInfo(icons[0], &mut info);
        let _ = DestroyIcon(icons[0]);
        got.ok()?;
        let mut head = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: SIZE,
                biHeight: SIZE,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut pixels = vec![0u8; (SIZE * SIZE * 4) as usize];
        let dc = GetDC(None);
        let lines = GetDIBits(dc, info.hbmColor, 0, SIZE as u32, Some(pixels.as_mut_ptr().cast()), &mut head, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        let _ = DeleteObject(info.hbmColor.into());
        let _ = DeleteObject(info.hbmMask.into());
        // Saydamlığı maskede duran çok eski simgeler atlanır.
        if lines != SIZE || pixels.chunks_exact(4).all(|p| p[3] == 0) {
            return None;
        }
        use base64::Engine;
        Some(format!("data:image/bmp;base64,{}", base64::engine::general_purpose::STANDARD.encode(bmp(SIZE, &pixels))))
    }
}

/// Saydamlıklı BMP (V4 başlığı, BGRA): tarayıcı doğrudan gösterir, kodlayıcı gerekmez.
fn bmp(size: i32, pixels: &[u8]) -> Vec<u8> {
    const HEAD: u32 = 14 + 108;
    let mut out = Vec::with_capacity(HEAD as usize + pixels.len());
    out.extend(b"BM");
    for v in [HEAD + pixels.len() as u32, 0, HEAD, 108, size as u32, size as u32, 1 | 32 << 16, 3, pixels.len() as u32, 0, 0, 0, 0] {
        out.extend(v.to_le_bytes());
    }
    for mask in [0x00ff_0000u32, 0xff00, 0xff, 0xff00_0000] {
        out.extend(mask.to_le_bytes());
    }
    out.extend(b"BGRs");
    out.resize(HEAD as usize, 0);
    out.extend(pixels);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adlar_ve_simge() {
        assert_eq!(key_of(r"C:\Program Files\Discord\Discord.exe"), "discord.exe");
        assert_eq!(stem(r"C:\a\b.c.exe"), "b.c");
        let explorer = r"C:\Windows\explorer.exe";
        assert!(described(explorer).is_some());
        assert!(icon(explorer).unwrap().starts_with("data:image/bmp;base64,Qk"));
    }

    #[test]
    fn oturumlar_okunur() {
        let e = crate::devices::enumerator().unwrap();
        let out: Vec<_> = crate::devices::list(&e, eRender).unwrap().into_iter().map(|(_, d)| d).collect();
        for a in list(&sessions(out.iter())) {
            println!("{a:?}");
            assert!(!a.name.is_empty());
        }
    }
}
