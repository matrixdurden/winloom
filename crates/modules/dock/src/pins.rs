//! Dock'a sabitlenenler ve çalışan uygulamaların kimliği. Sabitlenmiş kısayolun hedefi başka bir exe olabilir
//! (Discord'un kısayolu Update.exe'yi açar), o yüzden kısayolun kimliği ve `--processStart` argümanı da okunur.

use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree, IPersistFile, STGM_READ};
use windows::Win32::System::SystemServices::{SFGAO_FOLDER, SFGAO_STREAM};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::*;
use windows::core::{Interface, PCWSTR, w};

use crate::wins::{PKEY_AUMID, Win, file_name, h, store_string, title};
use winloom_core::win::{from_wide, wide};

/// Sabitlenen bir öğe. `target`: dosya yolu (.lnk, .exe, klasör) ya da kabuk adı
/// (`shell:AppsFolder\<kimlik>`, `shell:RecycleBinFolder`).
#[derive(Clone)]
pub struct Pin {
    pub target: String,
    pub name: String,
    pub folder: bool,
    pub aumid: Option<String>,
    /// Açtığı exe'nin adı (küçük harf).
    pub exe: Option<String>,
    /// İkonun alınacağı kabuk adı.
    pub icon: String,
}

impl Pin {
    pub fn resolve(target: &str) -> Option<Pin> {
        let item = shell_item(target)?;
        let name = display_name(&item)?;
        let attrs = unsafe { item.GetAttributes(SFGAO_FOLDER | SFGAO_STREAM) }.unwrap_or_default();
        let folder = attrs & SFGAO_FOLDER == SFGAO_FOLDER && attrs & SFGAO_STREAM != SFGAO_STREAM;
        let mut pin = Pin { target: target.to_string(), name, folder, aumid: None, exe: None, icon: target.to_string() };
        let lower = target.to_lowercase();
        if let Some(id) = target.strip_prefix(r"shell:AppsFolder\") {
            pin.aumid = Some(id.to_string());
        } else if lower.ends_with(".lnk") {
            if let Some((exe, args, aumid, custom_icon)) = read_link(target) {
                // Squirrel kurulumları (Discord, ...) Update.exe'yi asıl exe'nin adıyla çağırır.
                let started = args
                    .split("--processStart")
                    .nth(1)
                    .and_then(|s| s.split_whitespace().next())
                    .map(|s| s.trim_matches('"').to_lowercase());
                pin.exe = started.or_else(|| (!exe.is_empty()).then(|| file_name(&exe)));
                // Başlat menüsündeki kaydının ikonu daha temiz: kısayolun ikonu küçükse kabuk onu
                // çerçeveli bir küçük resim olarak verir (PWA'lar).
                // Kısayola elle ikon konduysa o kullanılır. Yoksa tarayıcı uygulamasının (PWA)
                // tarayıcıda saklanan en büyük ikonu, o da yoksa Başlat menüsündeki kaydının ikonu.
                if !custom_icon {
                    if let Some(png) = pwa_icon(&exe, &args) {
                        pin.icon = png;
                    } else if let Some(a) = &aumid {
                        let apps = format!(r"shell:AppsFolder\{a}");
                        if shell_item(&apps).is_some() {
                            pin.icon = apps;
                        }
                    }
                }
                pin.aumid = aumid;
            }
        } else if lower.ends_with(".exe") {
            pin.exe = Some(file_name(target));
            if let Some(d) = file_description(target) {
                pin.name = d;
            }
        }
        Some(pin)
    }

    /// Pencere bu öğenin uygulamasına mı ait.
    pub fn owns(&self, w: &Win) -> bool {
        if self.folder {
            return false;
        }
        // Taşıyıcı süreçteki pencere (Minecraft javaw.exe'de): sabitlenen öğenin adı pencere
        // başlığında geçiyorsa onundur. Prism'in "26.1.2" kısayolu "Minecraft 26.1.2 - ..."
        // penceresini sahiplenir.
        if w.standalone() {
            let name = self.name.trim().to_lowercase();
            return name.chars().count() >= 3 && title(h(w.hwnd)).to_lowercase().contains(&name);
        }
        match (&self.aumid, &w.aumid) {
            (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
            _ => self.exe.as_deref().is_some_and(|e| e == w.exe_name()),
        }
    }
}

/// Chromium tabanlı tarayıcının (Brave, Chrome, Edge) uygulaması için sakladığı en büyük ikon:
/// `<User Data>\<profil>\Web Applications\Manifest Resources\<app-id>\Icons\<boy>.png`.
fn pwa_icon(exe: &str, args: &str) -> Option<String> {
    let arg = |name: &str| {
        args.split_whitespace().find_map(|a| a.strip_prefix(name)).map(|v| v.trim_matches('"').to_string())
    };
    let app = arg("--app-id=")?;
    let profile = arg("--profile-directory=").unwrap_or_else(|| "Default".into());
    let lower = exe.to_lowercase();
    let vendor = [
        (r"\bravesoftware\brave-browser\", r"BraveSoftware\Brave-Browser"),
        (r"\google\chrome\", r"Google\Chrome"),
        (r"\microsoft\edge\", r"Microsoft\Edge"),
    ]
    .into_iter()
    .find(|(k, _)| lower.contains(k))?
    .1;
    let base = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    let dir = base.join(vendor).join("User Data").join(profile).join(r"Web Applications\Manifest Resources").join(app).join("Icons");
    let best = std::fs::read_dir(&dir)
        .ok()?
        .flatten()
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            n.strip_suffix(".png")?.parse::<u32>().ok().map(|size| (size, e.path()))
        })
        .max_by_key(|(size, _)| *size)?;
    Some(best.1.display().to_string())
}

/// .lnk: hedef exe, argümanlar, uygulama kimliği, elle ikon konmuş mu.
fn read_link(path: &str) -> Option<(String, String, Option<String>, bool)> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let p = wide(path);
        link.cast::<IPersistFile>().ok()?.Load(PCWSTR(p.as_ptr()), STGM_READ).ok()?;
        let mut buf = [0u16; 1024];
        let _ = link.GetPath(&mut buf, std::ptr::null_mut(), 0);
        let exe = from_wide(&buf);
        let mut abuf = [0u16; 2048];
        let _ = link.GetArguments(&mut abuf);
        let args = from_wide(&abuf);
        let aumid = link.cast::<IPropertyStore>().ok().and_then(|s| store_string(&s, &PKEY_AUMID));
        let mut ibuf = [0u16; 1024];
        let mut index = 0i32;
        let _ = link.GetIconLocation(&mut ibuf, &mut index);
        let icon = from_wide(&ibuf);
        let custom = !icon.is_empty() && !icon.eq_ignore_ascii_case(&exe) && std::path::Path::new(&icon).exists();
        Some((exe, args, aumid, custom))
    }
}

pub fn shell_item(target: &str) -> Option<IShellItem> {
    let t = wide(target);
    unsafe { SHCreateItemFromParsingName(PCWSTR(t.as_ptr()), None) }.ok()
}

pub fn display_name(item: &IShellItem) -> Option<String> {
    unsafe {
        let p = item.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

/// Kısayolun hedef exe'si.
pub fn link_target(path: &str) -> Option<String> {
    read_link(path).map(|l| l.0).filter(|e| !e.is_empty())
}

/// Exe'nin "Dosya açıklaması" (Brave Browser, Visual Studio Code).
fn file_description(path: &str) -> Option<String> {
    let p = wide(path);
    unsafe {
        let size = GetFileVersionInfoSizeW(PCWSTR(p.as_ptr()), None);
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        GetFileVersionInfoW(PCWSTR(p.as_ptr()), None, size, data.as_mut_ptr().cast()).ok()?;
        let (mut ptr, mut len) = (std::ptr::null_mut(), 0u32);
        if !VerQueryValueW(data.as_ptr().cast(), w!(r"\VarFileInfo\Translation"), &mut ptr, &mut len).as_bool()
            || len < 4
        {
            return None;
        }
        let pair = std::slice::from_raw_parts(ptr as *const u16, 2);
        let key = wide(&format!(r"\StringFileInfo\{:04x}{:04x}\FileDescription", pair[0], pair[1]));
        if !VerQueryValueW(data.as_ptr().cast(), PCWSTR(key.as_ptr()), &mut ptr, &mut len).as_bool() || len < 2 {
            return None;
        }
        let s = std::slice::from_raw_parts(ptr as *const u16, len as usize - 1);
        Some(String::from_utf16_lossy(s).trim().to_string()).filter(|s| !s.is_empty())
    }
}

/// Çalışan ama sabitlenmemiş bir uygulama: adı, ikonun kaynağı, sabitlenirse yazılacak hedef.
#[derive(Clone)]
pub struct Running {
    pub name: String,
    pub icon: IconSource,
    pub pin: Option<String>,
}

#[derive(Clone, PartialEq)]
pub enum IconSource {
    Shell(String),
    Window(isize),
}

impl IconSource {
    pub fn id(&self) -> String {
        match self {
            IconSource::Shell(s) => s.to_lowercase(),
            IconSource::Window(h) => format!("pencere:{h}"),
        }
    }
}

pub fn running(w: &Win) -> Running {
    if w.standalone() {
        let mut name = title(h(w.hwnd));
        if name.chars().count() > 40 {
            name = name.chars().take(39).collect::<String>() + "…";
        }
        return Running { name, icon: IconSource::Window(w.hwnd), pin: None };
    }
    // Başlat menüsünde kimliğiyle kayıtlı uygulamalar (Store, Discord, Brave, ...).
    if let Some(a) = &w.aumid {
        let target = format!(r"shell:AppsFolder\{a}");
        if let Some(name) = shell_item(&target).and_then(|i| display_name(&i)) {
            return Running { name, icon: IconSource::Shell(target.clone()), pin: Some(target) };
        }
    }
    let name = file_description(&w.exe).unwrap_or_else(|| {
        let n = file_name(&w.exe);
        n.strip_suffix(".exe").unwrap_or(&n).to_string()
    });
    Running { name, icon: IconSource::Shell(w.exe.clone()), pin: Some(w.exe.clone()) }
}

/// Başlat menüsündeki uygulamalar: (ad, hedef).
pub fn installed() -> Vec<(String, String)> {
    let list = || unsafe {
        let all: IEnumShellItems = shell_item("shell:AppsFolder")?.BindToHandler(None, &BHID_EnumItems).ok()?;
        let mut out = Vec::new();
        loop {
            let mut one = [None];
            let _ = all.Next(&mut one, None);
            let Some(item) = one[0].take() else { return Some(out) };
            let Ok(p) = item.GetDisplayName(SIGDN_PARENTRELATIVEPARSING) else { continue };
            let id = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as *const _));
            if let Some(name) = display_name(&item) {
                out.push((name, format!(r"shell:AppsFolder\{id}")));
            }
        }
    };
    let mut v = list().unwrap_or_default();
    v.sort_by_key(|(n, _)| n.to_lowercase());
    v
}
