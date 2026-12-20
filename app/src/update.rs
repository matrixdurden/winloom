//! Kendini güncelleme. GitHub'daki son yayına bakar; yeni sürümü indirir, SHA-256 ile doğrular ve
//! `<veri>\update\`'e koyar. Kurulum bir sonraki açılışta, hiçbir modül çalışmazken yapılır: çalışan exe
//! ve DLL yeniden adlandırılabilir, yenileri yerlerine kopyalanır, yeni exe başlatılır. Bir adım olmazsa
//! eski dosyalar geri konur.

use serde::Serialize;
use serde_json::Value;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use winloom_core::{Host, http, log, module::Stopper, t, win};

use crate::hub::Hub;

const REPO: &str = "matrixdurden/winloom";
/// Yayındaki paket ve özet listesi; `make release` böyle adlandırır.
pub const ASSET: &str = "winloom-windows-x64.zip";
pub const SUMS: &str = "SHA256SUMS";
/// Paketten alınan dosyalar.
const FILES: [&str; 2] = ["winloom.exe", "WebView2Loader.dll"];
const EVERY: Duration = Duration::from_secs(6 * 3600);

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// Henüz bakılmadı.
    #[default]
    Idle,
    Checking,
    /// Bu sürüm en yenisi.
    Latest,
    /// Yeni sürüm var, indirilmedi (kendiliğinden indirme kapalı).
    Available,
    Downloading,
    /// İndirildi; yeniden başlayınca kurulur.
    Ready,
    Error,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Status {
    pub phase: Phase,
    /// Bulunan sürüm (`1.2.0`).
    pub latest: Option<String>,
    /// Yayının notları (Markdown).
    pub notes: Option<String>,
    pub url: Option<String>,
    pub error: Option<String>,
    /// Son bakış, Unix saniyesi.
    pub checked: Option<u64>,
    /// Kendini güncelleyebilir mi (yalnızca kurulu kopya).
    pub enabled: bool,
}

static STATUS: Mutex<Status> = Mutex::new(Status { phase: Phase::Idle, latest: None, notes: None, url: None, error: None, checked: None, enabled: false });
static WAKE: Mutex<Option<Arc<Stopper>>> = Mutex::new(None);
/// Aynı anda yalnızca bir bakış.
static BUSY: Mutex<()> = Mutex::new(());

pub fn status() -> Status {
    STATUS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn set(hub: &Hub, f: impl FnOnce(&mut Status)) {
    f(&mut STATUS.lock().unwrap_or_else(|e| e.into_inner()));
    hub.changed();
}

/// Kurulu kopya ya da deneme için `WINLOOM_UPDATE=1` verilmiş bir kopya.
pub fn enabled() -> bool {
    crate::setup::installed_copy() || std::env::var_os("WINLOOM_UPDATE").is_some()
}

fn exe_dir() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_default()
}

fn staged(data: &Path) -> PathBuf {
    data.join("update")
}

/// `1.2.3` → (1, 2, 3); başındaki `v` ve sonundaki `-…` yok sayılır.
fn parse(v: &str) -> Option<(u64, u64, u64)> {
    let v = v.trim().trim_start_matches('v');
    let v = v.split(['-', '+']).next()?;
    let mut n = v.split('.').map(|p| p.parse::<u64>().ok());
    Some((n.next()??, n.next().flatten().unwrap_or(0), n.next().flatten().unwrap_or(0)))
}

pub fn newer(candidate: &str, current: &str) -> bool {
    matches!((parse(candidate), parse(current)), (Some(a), Some(b)) if a > b)
}

/// Arka planda: açılıştan kısa süre sonra ve altı saatte bir bakar.
pub fn start(hub: &Arc<Hub>) {
    let on = enabled();
    STATUS.lock().unwrap_or_else(|e| e.into_inner()).enabled = on;
    if !on {
        return;
    }
    let stop = Stopper::new();
    *WAKE.lock().unwrap_or_else(|e| e.into_inner()) = Some(stop.clone());
    let hub = hub.clone();
    std::thread::spawn(move || {
        // Açılışı ağır yapmasın, oturum açılırken ağ da hazır olsun.
        if !stop.wait(Duration::from_secs(25)) {
            return;
        }
        loop {
            let auto = hub.prefs.with(|p| p.auto_update);
            if let Err(e) = check(&hub, auto) {
                log!("güncelleme: {e}");
            }
            if !stop.wait(EVERY) {
                return;
            }
        }
    });
}

/// Sayfadaki "Şimdi bak" / "İndir".
pub fn check_now(hub: &Arc<Hub>, download: bool) -> Result<(), String> {
    if !enabled() {
        return Err(t!("only the installed winloom updates itself", "yalnızca kurulu winloom kendini günceller").into());
    }
    check(hub, download)
}

fn check(hub: &Hub, download: bool) -> Result<(), String> {
    let Ok(_one) = BUSY.try_lock() else { return Ok(()) };
    if status().phase == Phase::Ready {
        return Ok(());
    }
    set(hub, |s| {
        s.phase = Phase::Checking;
        s.error = None;
    });
    let r = find().and_then(|found| {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let Some(rel) = found.filter(|r| newer(&r.version, env!("CARGO_PKG_VERSION"))) else {
            set(hub, |s| {
                s.phase = Phase::Latest;
                s.checked = Some(now);
            });
            return Ok(());
        };
        set(hub, |s| {
            s.latest = Some(rel.version.clone());
            s.notes = Some(rel.notes.clone());
            s.url = Some(rel.page.clone());
            s.checked = Some(now);
            s.phase = if download { Phase::Downloading } else { Phase::Available };
        });
        if download {
            fetch(&hub.dir, &rel)?;
            log!("güncelleme: {} indirildi", rel.version);
            set(hub, |s| s.phase = Phase::Ready);
            hub.notify(
                &format!("winloom {}", rel.version),
                t!("Ready: it installs the next time winloom starts, or now from Settings.", "Hazır: winloom bir sonraki açılışta kurar; Ayarlar'dan hemen de kurulabilir."),
            );
        }
        Ok(())
    });
    if let Err(e) = &r {
        set(hub, |s| {
            s.phase = Phase::Error;
            s.error = Some(e.clone());
        });
    }
    r
}

struct Release {
    version: String,
    notes: String,
    page: String,
    asset: String,
    sums: String,
}

fn find() -> Result<Option<Release>, String> {
    let v = http::json(&format!("https://api.github.com/repos/{REPO}/releases/latest"))
        .map_err(|e| format!("{}: {e}", t!("GitHub did not answer", "GitHub cevap vermedi")))?;
    let tag = v["tag_name"].as_str().unwrap_or_default();
    let asset = |name: &str| -> Option<String> {
        v["assets"].as_array()?.iter().find(|a| a["name"] == name).and_then(|a| a["browser_download_url"].as_str()).map(str::to_string)
    };
    // Eski düzendeki yayınlarda paket yok: onlar bu sürümden yeni sayılmaz.
    let (Some(asset), Some(sums)) = (asset(ASSET), asset(SUMS)) else { return Ok(None) };
    // Yalnızca bu reponun yayın dosyaları indirilir.
    let prefix = format!("https://github.com/{REPO}/releases/download/");
    if !asset.starts_with(&prefix) || !sums.starts_with(&prefix) {
        return Err("beklenmeyen indirme adresi".into());
    }
    Ok(Some(Release {
        version: tag.trim_start_matches('v').to_string(),
        notes: v["body"].as_str().unwrap_or_default().to_string(),
        page: v["html_url"].as_str().unwrap_or_default().to_string(),
        asset,
        sums,
    }))
}

/// İndirir, doğrular, açar. Hazır klasöründe `version` dosyası en son yazılır: yarım iş kurulmaz.
fn fetch(data: &Path, rel: &Release) -> Result<(), String> {
    let fail = |e: String| format!("{}: {e}", t!("the download failed", "indirme olmadı"));
    let zip = http::get(&rel.asset, 200 << 20).map_err(fail)?;
    let sums = http::text(&rel.sums).map_err(fail)?;
    let want = http::checksum_of(&sums, ASSET).ok_or_else(|| fail("SHA256SUMS".into()))?;
    if !http::sha256(&zip).eq_ignore_ascii_case(want) {
        return Err(t!("the download could not be verified", "indirilen dosya doğrulanamadı").into());
    }
    let dir = staged(data);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(zip)).map_err(|e| e.to_string())?;
    for name in FILES {
        let mut f = archive.by_name(name).map_err(|_| format!("{}: {name}", t!("missing from the package", "pakette yok")))?;
        let mut bytes = Vec::new();
        f.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
        std::fs::write(dir.join(name), bytes).map_err(|e| e.to_string())?;
    }
    std::fs::write(dir.join("version"), &rel.version).map_err(|e| e.to_string())
}

/// Açılışta, Tauri'den önce: hazır güncelleme varsa kurar ve yeni exe'yi başlatır (`true`: bu süreç bitsin).
pub fn apply(data: &Path, args: &[String]) -> bool {
    cleanup();
    if !enabled() {
        return false;
    }
    let dir = staged(data);
    let Ok(version) = std::fs::read_to_string(dir.join("version")) else { return false };
    let version = version.trim().to_string();
    if !newer(&version, env!("CARGO_PKG_VERSION")) || FILES.iter().any(|f| !dir.join(f).is_file()) {
        let _ = std::fs::remove_dir_all(&dir);
        return false;
    }
    // Deneme kopyası (WINLOOM_DATA) kurulu winloom'un yanında çalışır; o kendi klasörüne kurar.
    if std::env::var_os("WINLOOM_DATA").is_none() && another_running() {
        return false;
    }
    let here = exe_dir();
    if let Err(e) = swap(&here, &dir) {
        log!("güncelleme kurulamadı: {e}");
        let _ = std::fs::remove_dir_all(&dir);
        return false;
    }
    let _ = std::fs::remove_dir_all(&dir);
    log!("güncelleme: {} → {version}", env!("CARGO_PKG_VERSION"));
    // Yeni sürüm bu süreç bitince açılır: eski dosyaları o zaman silebilir.
    let mut next: Vec<String> = Vec::new();
    let mut rest = args.iter();
    while let Some(a) = rest.next() {
        match a.as_str() {
            "--updated" => {}
            "--wait-pid" => {
                rest.next();
            }
            _ => next.push(a.clone()),
        }
    }
    next.extend(["--updated".into(), "--wait-pid".into(), std::process::id().to_string()]);
    match std::process::Command::new(here.join("winloom.exe")).args(&next).spawn() {
        Ok(_) => true,
        Err(e) => {
            log!("yeni sürüm başlatılamadı: {e}");
            false
        }
    }
}

/// Açık bir winloom var mı: tek kopya eklentisinin kilidi (`<kimlik>-sim`) birinde.
fn another_running() -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};
    let name = win::wide("io.github.matrixdurden.winloom-sim");
    unsafe {
        match OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, windows::core::PCWSTR(name.as_ptr())) {
            Ok(h) => {
                let _ = CloseHandle(h);
                true
            }
            Err(_) => false,
        }
    }
}

fn old(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((stem, ext)) => format!("{stem}.old.{ext}"),
        None => format!("{name}.old"),
    }
}

/// Çalışan dosyalar silinemez ama yeniden adlandırılabilir.
fn swap(here: &Path, from: &Path) -> std::io::Result<()> {
    let mut done: Vec<&str> = Vec::new();
    let undo = |done: &[&str]| {
        for f in done {
            let _ = std::fs::remove_file(here.join(f));
            let _ = std::fs::rename(here.join(old(f)), here.join(f));
        }
    };
    for f in FILES {
        let (cur, prev) = (here.join(f), here.join(old(f)));
        let _ = std::fs::remove_file(&prev);
        let step = (|| {
            if cur.exists() {
                std::fs::rename(&cur, &prev)?;
            }
            std::fs::copy(from.join(f), &cur).map(|_| ())
        })();
        if let Err(e) = step {
            let _ = std::fs::rename(&prev, &cur);
            undo(&done);
            return Err(e);
        }
        done.push(f);
    }
    Ok(())
}

/// Önceki sürümün dosyaları; eski süreç hâlâ kapanıyorsa sonraki açılışa kalır.
fn cleanup() {
    let here = exe_dir();
    for f in FILES {
        let _ = std::fs::remove_file(here.join(old(f)));
    }
}

/// "Yeniden başlat ve kur": yeni süreç bu süreç kapanınca hazır güncellemeyi kurar.
pub fn restart(hub: &Hub) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    win::command(&exe).args(["--wait-pid", &std::process::id().to_string()]).spawn().map_err(|e| e.to_string())?;
    hub.app.exit(0);
    Ok(())
}

/// `--wait-pid <n>`: önceki süreç bitene dek (en çok 30 sn) bekler.
pub fn wait_for(args: &[String]) {
    let Some(pid) = args.iter().position(|a| a == "--wait-pid").and_then(|i| args.get(i + 1)).and_then(|p| p.parse::<u32>().ok()) else { return };
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            let _ = WaitForSingleObject(h, 30_000);
            let _ = CloseHandle(h);
        }
    }
}

pub fn json() -> Value {
    serde_json::to_value(status()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surum_karsilastirma() {
        assert!(newer("v1.0.1", "1.0.0"));
        assert!(newer("1.10.0", "1.9.9"));
        assert!(newer("2", "1.9.9"));
        assert!(!newer("1.0.0", "1.0.0"));
        assert!(!newer("0.5.0", "1.0.0"));
        assert!(!newer("1.0.0-beta", "1.0.0"));
        assert!(!newer("bozuk", "1.0.0"));
    }

    #[test]
    fn eski_adlar() {
        assert_eq!(old("winloom.exe"), "winloom.old.exe");
        assert_eq!(old("WebView2Loader.dll"), "WebView2Loader.old.dll");
    }

    #[test]
    fn degistirme_ve_geri_alma() {
        let root = std::env::temp_dir().join(format!("winloom-guncelleme-{}", std::process::id()));
        let (here, from) = (root.join("kurulu"), root.join("yeni"));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&here).unwrap();
        std::fs::create_dir_all(&from).unwrap();
        for f in FILES {
            std::fs::write(here.join(f), "eski").unwrap();
            std::fs::write(from.join(f), "yeni").unwrap();
        }
        swap(&here, &from).unwrap();
        for f in FILES {
            assert_eq!(std::fs::read_to_string(here.join(f)).unwrap(), "yeni");
            assert_eq!(std::fs::read_to_string(here.join(old(f))).unwrap(), "eski");
        }
        // İkinci dosya eksikse ilki de geri alınır.
        std::fs::remove_file(from.join(FILES[1])).unwrap();
        std::fs::write(from.join(FILES[0]), "daha yeni").unwrap();
        assert!(swap(&here, &from).is_err());
        for f in FILES {
            assert_eq!(std::fs::read_to_string(here.join(f)).unwrap(), "yeni");
        }
        let _ = std::fs::remove_dir_all(&root);
    }
}
