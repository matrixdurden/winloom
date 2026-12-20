//! Pencereler: görev çubuğunda görünecekleri bulur. Bir pencerenin uygulaması önce AppUserModelID'sidir
//! (pencerenin kendi kimliği, yoksa paketli sürecin kimliği), yoksa exe'sinin adı.

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{GUID, PWSTR};

/// PKEY_AppUserModel_ID
pub const PKEY_AUMID: PROPERTYKEY =
    PROPERTYKEY { fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid: 5 };

/// Başka uygulamaların penceresini taşıyan süreçler: bunların her penceresi ayrı bir öğedir,
/// ikonu ve adı pencerenin kendisinden gelir (Minecraft'ın penceresi javaw.exe'nindir).
const HOSTS: [&str; 5] = ["javaw.exe", "java.exe", "pythonw.exe", "python.exe", "applicationframehost.exe"];

/// Görev çubuğunun da göstermediği kabuk pencereleri: masaüstü, görev çubuğu, dock ve görev
/// görünümü (Win+Tab; ekranı kaplar ama tam ekran uygulama değildir).
const SHELL_CLASSES: [&str; 6] = [
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "XamlExplorerHostIslandWindow",
    "TopLevelWindowForOverflowXamlIsland",
];

/// Pencereler iş parçacıkları arasında sayı olarak taşınır.
pub fn h(hwnd: isize) -> HWND {
    HWND(hwnd as *mut _)
}

pub fn class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    let n = unsafe { GetClassNameW(hwnd, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

pub fn title(hwnd: HWND) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { GetWindowTextW(hwnd, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

pub fn is_shell_window(hwnd: HWND) -> bool {
    SHELL_CLASSES.contains(&class_name(hwnd).as_str())
}

/// Pencerenin ekranda görünen sınırı (gölgesiz).
pub fn frame(hwnd: HWND) -> RECT {
    let mut r = RECT::default();
    unsafe {
        if DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, size_of::<RECT>() as u32)
            .is_err()
        {
            let _ = GetWindowRect(hwnd, &mut r);
        }
    }
    r
}

/// winloom'un kendi yardımcı pencereleri (dock'un kendisi, duvar kâğıdı, seçim ekranı): boyutlandırılamayanlar.
/// Ana pencere boyutlandırılabilir, dock'ta görünür.
fn helper_window(hwnd: HWND) -> bool {
    ours(hwnd) && unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) } as u32 & WS_THICKFRAME.0 == 0
}

pub fn ours(hwnd: HWND) -> bool {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    pid == std::process::id()
}

/// Alt+Tab'da ve görev çubuğunda görünen türden bir pencere mi.
pub fn listed(hwnd: HWND) -> bool {
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() || GetWindowTextLengthW(hwnd) == 0 || helper_window(hwnd) {
            return false;
        }
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        let app = ex & WS_EX_APPWINDOW.0 != 0;
        if !app {
            if ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) != 0 {
                return false;
            }
            if GetWindow(hwnd, GW_OWNER).is_ok_and(|o| !o.is_invalid()) {
                return false;
            }
        }
        // Başka sanal masaüstündeki ya da askıdaki Store uygulamalarının pencereleri gizlidir.
        let mut cloaked = 0u32;
        if DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut _ as _, 4).is_ok() && cloaked != 0 {
            return false;
        }
    }
    !is_shell_window(hwnd)
}

pub struct Win {
    pub hwnd: isize,
    /// Süreç exe'sinin tam yolu.
    pub exe: String,
    pub aumid: Option<String>,
    /// HOSTS'tan biri: pencere kendi başına bir uygulama sayılır.
    pub host: bool,
}

impl Win {
    pub fn exe_name(&self) -> String {
        file_name(&self.exe)
    }

    /// Kimliği olmayan bir taşıyıcı sürecin penceresi: kendi başına bir öğe.
    pub fn standalone(&self) -> bool {
        self.host && self.aumid.is_none()
    }

    /// Gruplama anahtarı.
    pub fn key(&self) -> String {
        match &self.aumid {
            Some(a) => a.to_lowercase(),
            None if self.host => format!("pencere:{}", self.hwnd),
            None => self.exe_name(),
        }
    }
}

pub fn file_name(path: &str) -> String {
    path.rsplit(['\\', '/']).next().unwrap_or(path).to_lowercase()
}

/// Listelenen pencereler, üstteki önce (z sırası).
pub fn windows() -> Vec<Win> {
    unsafe extern "system" fn each(hwnd: HWND, lp: LPARAM) -> windows::core::BOOL {
        let list = unsafe { &mut *(lp.0 as *mut Vec<HWND>) };
        if listed(hwnd) {
            list.push(hwnd);
        }
        true.into()
    }
    let mut hwnds: Vec<HWND> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut hwnds as *mut _ as isize));
    }
    hwnds.into_iter().filter_map(win).collect()
}

pub fn win(hwnd: HWND) -> Option<Win> {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    let (exe, process_aumid) = process_info(pid)?;
    let host = HOSTS.contains(&file_name(&exe).as_str());
    let aumid = window_aumid(hwnd).or(process_aumid);
    Some(Win { hwnd: hwnd.0 as isize, exe, aumid, host })
}

/// Sürecin exe yolu ve (paketliyse) uygulama kimliği.
fn process_info(pid: u32) -> Option<(String, Option<String>)> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let exe = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len)
            .ok()
            .map(|_| String::from_utf16_lossy(&buf[..len as usize]));
        let mut len = buf.len() as u32;
        let aumid = (GetApplicationUserModelId(h, &mut len, Some(PWSTR(buf.as_mut_ptr()))) == ERROR_SUCCESS)
            .then(|| String::from_utf16_lossy(&buf[..(len as usize).saturating_sub(1)]));
        let _ = CloseHandle(h);
        Some((exe?, aumid))
    }
}

pub fn store_string(store: &IPropertyStore, key: &PROPERTYKEY) -> Option<String> {
    unsafe {
        let v = store.GetValue(key).ok()?;
        let p = PropVariantToStringAlloc(&v).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s.filter(|s| !s.is_empty())
    }
}

fn window_aumid(hwnd: HWND) -> Option<String> {
    let store: IPropertyStore = unsafe { SHGetPropertyStoreForWindow(hwnd) }.ok()?;
    store_string(&store, &PKEY_AUMID)
}
