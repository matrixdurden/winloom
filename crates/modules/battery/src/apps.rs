//! Çalışan uygulamalar: en çok işlemci harcayanlar ve hangi ekran kartında açılacakları.

use std::collections::HashMap;
use std::time::Instant;

use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::Threading::*;
use winloom_core::win;

fn open<R>(pid: u32, f: impl FnOnce(HANDLE) -> Option<R>) -> Option<R> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let r = f(h);
        let _ = CloseHandle(h);
        r
    }
}

pub fn path(pid: u32) -> Option<String> {
    open(pid, |h| {
        let mut buf = vec![0u16; 1024];
        let mut n = buf.len() as u32;
        unsafe { QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut n) }.ok()?;
        Some(String::from_utf16_lossy(&buf[..n as usize]))
    })
}

/// Sürecin şimdiye dek kullandığı işlemci süresi (saniye).
fn cpu_time(pid: u32) -> Option<f64> {
    open(pid, |h| {
        let [mut a, mut b, mut kernel, mut user] = [FILETIME::default(); 4];
        unsafe { GetProcessTimes(h, &mut a, &mut b, &mut kernel, &mut user) }.ok()?;
        let s = |t: FILETIME| ((t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64) as f64 / 1e7;
        Some(s(kernel) + s(user))
    })
}

/// İki bakış arasında kimin ne kadar işlemci harcadığı.
#[derive(Default)]
pub struct Meter {
    last: Option<(Instant, HashMap<u32, f64>)>,
}

impl Meter {
    /// En çok harcayan uygulamalar: (ad, bütün işlemcinin yüzdesi). İlk bakışta boş.
    pub fn top(&mut self, count: usize) -> Vec<(String, f64)> {
        let now = Instant::now();
        let list = win::processes();
        let times: HashMap<u32, f64> = list.iter().filter_map(|(pid, _)| Some((*pid, cpu_time(*pid)?))).collect();
        let before = self.last.replace((now, times.clone()));
        let Some((then, old)) = before else { return Vec::new() };
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
        let wall = now.duration_since(then).as_secs_f64() * cores;
        let mut sum: HashMap<&str, f64> = HashMap::new();
        for (pid, name) in &list {
            if let (Some(a), Some(b)) = (old.get(pid), times.get(pid)) {
                *sum.entry(name.trim_end_matches(".exe")).or_default() += (b - a).max(0.0) / wall * 100.0;
            }
        }
        let mut v: Vec<(String, f64)> = sum.into_iter().filter(|x| x.1 >= 0.1).map(|(n, p)| (n.to_string(), p)).collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        v.truncate(count);
        v
    }
}

/// Windows'un uygulama başına ekran kartı tercihi (Ayarlar › Ekran › Grafik).
const GPU: &str = r"Software\Microsoft\DirectX\UserGpuPreferences";
const INTEGRATED: &str = "GpuPreference=1;";

/// Uygulamayı tümleşik ekran kartına alır; önceki tercihi döner.
pub fn use_integrated(exe: &str) -> Result<Option<String>, String> {
    let old = win::reg_string(HKEY_CURRENT_USER, GPU, exe);
    win::reg_set_string(HKEY_CURRENT_USER, GPU, exe, INTEGRATED)?;
    Ok(old)
}

/// Önceki tercihi geri koyar; kullanıcı bu arada kendisi değiştirdiyse dokunmaz.
pub fn restore_gpu(exe: &str, old: Option<&str>) {
    if win::reg_string(HKEY_CURRENT_USER, GPU, exe).as_deref() != Some(INTEGRATED) {
        return;
    }
    match old {
        Some(v) => drop(win::reg_set_string(HKEY_CURRENT_USER, GPU, exe, v)),
        None => win::reg_delete_value(HKEY_CURRENT_USER, GPU, exe),
    }
}
