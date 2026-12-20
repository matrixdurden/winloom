//! tunnel programının kendisi (github.com/matrixdurden/tunnel): durumu, sayaçları, bağlantısı ve
//! komutları. Durum yönetici izni olmadan okunur: hizmet yöneticisi ve `%ProgramData%\tunnel`.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::Serialize;
use std::path::PathBuf;
use std::time::Duration;

use windows::Win32::System::Services::*;
use windows::core::PCWSTR;
use winloom_core::{t, win};

use crate::schedule::Mode;

pub const INSTALLER: &str = "https://raw.githubusercontent.com/matrixdurden/tunnel/main/install.ps1";
const LATEST: &str = "https://api.github.com/repos/matrixdurden/tunnel/releases/latest";

pub fn exe() -> PathBuf {
    win::program_files().join("tunnel").join("tunnel.exe")
}

fn data(name: &str) -> PathBuf {
    win::program_data().join("tunnel").join(name)
}

fn read(name: &str) -> Option<String> {
    std::fs::read_to_string(data(name)).ok()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Off,
    /// Hizmet çalışıyor ama trafik henüz tünelde değil.
    Starting,
    On,
    Stopping,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Status {
    pub installed: bool,
    pub phase: Phase,
    pub mode: Mode,
    /// Tünelin açıldığı an (Unix, saniye).
    pub since: Option<u64>,
    /// Kayıtlı bağlantının sunucusu (`adres:port`); anahtarı ve belirteci hiçbir yere gitmez.
    pub server: Option<String>,
    /// Bu bilgisayar sunucu olarak da çalışıyor mu.
    pub serving: bool,
}

fn service(name: &str) -> Option<SERVICE_STATUS_CURRENT_STATE> {
    let n = win::wide(name);
    unsafe {
        let m = OpenSCManagerW(None, None, SC_MANAGER_CONNECT).ok()?;
        let state = OpenServiceW(m, PCWSTR(n.as_ptr()), SERVICE_QUERY_STATUS).ok().and_then(|s| {
            let mut st = SERVICE_STATUS::default();
            let ok = QueryServiceStatus(s, &mut st).is_ok();
            let _ = CloseServiceHandle(s);
            ok.then_some(st.dwCurrentState)
        });
        let _ = CloseServiceHandle(m);
        state
    }
}

pub fn status() -> Status {
    let ready = std::fs::metadata(data("client.ready")).ok();
    let phase = match service("tunnel-client") {
        Some(SERVICE_RUNNING) if ready.is_some() => Phase::On,
        Some(SERVICE_RUNNING | SERVICE_START_PENDING) => Phase::Starting,
        Some(SERVICE_STOP_PENDING) => Phase::Stopping,
        _ => Phase::Off,
    };
    let saved = match read("mode").as_deref().map(str::trim) {
        Some("on") => Mode::Vpn,
        _ => Mode::Dpi,
    };
    Status {
        installed: exe().is_file(),
        phase,
        mode: if phase == Phase::Off { Mode::Off } else { saved },
        since: ready.filter(|_| phase == Phase::On).and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()),
        server: read("link").and_then(|l| place(&l)),
        serving: service("tunnel-server") == Some(SERVICE_RUNNING),
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Counts {
    pub down: u64,
    pub up: u64,
    /// Şu an açık bağlantı.
    pub open: u64,
}

pub fn counts() -> Option<Counts> {
    read("tunnel-client.stats").map(|t| parse_counts(&t))
}

fn parse_counts(text: &str) -> Counts {
    let value = |name: &str| {
        text.lines().filter_map(|l| l.split_once('=')).find(|(k, _)| k.trim() == name).and_then(|(_, v)| v.trim().parse().ok()).unwrap_or(0)
    };
    Counts { down: value("down"), up: value("up"), open: value("open") }
}

/// Bağlantının sunucusu. Biçim tunnel'ın README'sinde ve `link.rs`'inde: `tunnel:<base64>`
/// (sürüm, belirteç, ad, port…), ilk sürümlerde `tunnel://belirteç@ad:port?…`.
pub fn place(link: &str) -> Option<String> {
    let link = link.trim().trim_matches(|c| "'\"<>`".contains(c));
    if let Some(rest) = link.strip_prefix("tunnel://") {
        return Some(rest.split_once('@')?.1.split_once('?')?.0.to_string());
    }
    let b = URL_SAFE_NO_PAD.decode(link.strip_prefix("tunnel:")?).ok()?;
    let token = 2 + *b.get(1)? as usize;
    let host = b.get(token + 1..token + 1 + *b.get(token)? as usize)?;
    let after = token + 1 + host.len();
    let port = u16::from_be_bytes(b.get(after..after + 2)?.try_into().ok()?);
    let host = std::str::from_utf8(host).ok().filter(|h| !h.is_empty())?;
    Some(if host.contains(':') { format!("[{host}]:{port}") } else { format!("{host}:{port}") })
}

/// tunnel.exe'yi çalıştırır. İzin isteyen komutlar Windows'un sorusunu kendileri açar, yönetici
/// olarak çalışan kopyanın cevabı bu kopyanın çıktısına gelir.
pub fn run(args: &[&str]) -> Result<String, String> {
    let out = win::command(exe()).args(args).output().map_err(|e| format!("tunnel.exe: {e}"))?;
    let text = |b: &[u8]| String::from_utf8_lossy(b).trim().to_string();
    if out.status.success() {
        Ok(text(&out.stdout))
    } else {
        let said = text(&out.stderr);
        Err(clean(if said.is_empty() { text(&out.stdout) } else { said }))
    }
}

fn clean(said: String) -> String {
    let s = said.trim_start_matches("tunnel: ").to_string();
    if s.is_empty() { t!("tunnel gave no reason", "tunnel bir neden bildirmedi").into() } else { s }
}

pub fn version() -> Option<String> {
    run(&["version"]).ok().filter(|v| !v.is_empty())
}

/// Yayımlanmış son sürüm.
pub fn latest() -> Result<String, String> {
    let v = winloom_core::http::json(LATEST)?;
    v["tag_name"].as_str().map(|s| s.trim_start_matches('v').to_string()).ok_or_else(|| t!("no release found", "yayın bulunamadı").into())
}

pub fn newer(latest: &str, installed: &str) -> bool {
    let parts = |v: &str| v.split('.').map(|p| p.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>();
    parts(latest) > parts(installed)
}

pub fn log_tail(n: usize) -> Vec<String> {
    let bytes = std::fs::read(data("logs").join("tunnel-client.log")).unwrap_or_default();
    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(n)..].iter().map(|l| l.to_string()).collect()
}

/// `ad:port`taki TLS sunucusunun cevap süresi. Yalnızca bağlanmak yetmez: tünel açıkken bağlantıyı bu bilgisayarda
/// tünelin kendisi kabul eder, karşı tarafın yaşadığını ancak el sıkışma gösterir. Sertifikaya bakılmaz; tünel kendi bakar.
pub fn dial(place: &str, timeout: Duration) -> Result<Duration, String> {
    use std::net::{TcpStream, ToSocketAddrs};
    let no = |e: std::io::Error| e.to_string();
    let host = place.rsplit_once(':').map_or(place, |p| p.0);
    let addr = place.to_socket_addrs().map_err(no)?.next().ok_or_else(|| t!("no address", "adres yok").to_string())?;
    let tls = native_tls::TlsConnector::builder().danger_accept_invalid_certs(true).danger_accept_invalid_hostnames(true).build().map_err(|e| e.to_string())?;
    let s = TcpStream::connect_timeout(&addr, timeout).map_err(no)?;
    s.set_read_timeout(Some(timeout)).map_err(no)?;
    s.set_write_timeout(Some(timeout)).map_err(no)?;
    let start = std::time::Instant::now();
    tls.connect(host, s).map_err(|e| match e {
        native_tls::HandshakeError::Failure(e) => e.to_string(),
        native_tls::HandshakeError::WouldBlock(_) => t!("no answer", "cevap yok").to_string(),
    })?;
    Ok(start.elapsed())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bağlantıyı kabul edip hiçbir şey söylemeyen yer, cevap veren sunucu sayılmaz.
    #[test]
    fn silent_place_is_not_a_server() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = l.local_addr().unwrap().to_string();
        assert!(dial(&at, Duration::from_millis(300)).is_err());
    }

    fn link(host: &str) -> String {
        let mut b = vec![1u8, 3];
        b.extend(b"abc");
        b.push(host.len() as u8);
        b.extend(host.as_bytes());
        b.extend(443u16.to_be_bytes());
        b.extend([7; 32]);
        b.push(5);
        b.extend(b"a.com");
        format!("tunnel:{}", URL_SAFE_NO_PAD.encode(b))
    }

    #[test]
    fn baglantinin_sunucusu() {
        assert_eq!(place(&link("vpn.example.com")).as_deref(), Some("vpn.example.com:443"));
        assert_eq!(place(&format!(" \"{}\" ", link("2001:db8::1"))).as_deref(), Some("[2001:db8::1]:443"));
        assert_eq!(place("tunnel://t@1.2.3.4:443?pin=x&sni=y").as_deref(), Some("1.2.3.4:443"));
        assert_eq!(place("vless://x"), None);
        assert_eq!(place("tunnel:AQ"), None);
    }

    #[test]
    fn sayaclar_ve_surumler() {
        assert_eq!(parse_counts("down = 5\nup = 7\nopen = 2\nall = 9\n"), Counts { down: 5, up: 7, open: 2 });
        assert!(newer("0.1.13", "0.1.12") && newer("0.2.0", "0.1.12") && !newer("0.1.12", "0.1.12"));
    }
}
