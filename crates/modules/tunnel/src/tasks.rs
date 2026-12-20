//! İzinsiz mod değiştirme. tunnel'ın komutları yönetici izni ister; zamanlayıcı her değişimde izin
//! penceresi açamaz. Kullanıcının bir kez verdiği izinle `\winloom` klasörüne dört görev kaydedilir:
//! her biri `Program Files`'taki (yalnızca yöneticinin yazabildiği) tunnel.exe'yi tek bir sabit
//! komutla SYSTEM olarak çalıştırır. Kullanıcı görevleri başlatabilir, değiştiremez.

use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows::Win32::Security::{GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::TaskScheduler::*;
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::System::Variant::VARIANT;
use windows::core::{BSTR, PWSTR};
use winloom_core::{t, win};

const FOLDER: &str = r"\winloom";
/// (görev, tunnel'ın komutu)
const TASKS: [(&str, &str); 4] = [("tunnel-dpi", "dpi"), ("tunnel-vpn", "on"), ("tunnel-off", "off"), ("tunnel-update", "update")];

fn service() -> windows::core::Result<ITaskService> {
    win::com();
    unsafe {
        let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        let none = VARIANT::default();
        s.Connect(&none, &none, &none, &none)?;
        Ok(s)
    }
}

fn task(name: &str) -> windows::core::Result<IRegisteredTask> {
    unsafe { service()?.GetFolder(&BSTR::from(FOLDER))?.GetTask(&BSTR::from(name)) }
}

/// İzin verilmiş mi: görevlerin hepsi kayıtlı.
pub fn granted() -> bool {
    TASKS.iter().all(|(name, _)| task(name).is_ok())
}

/// Komutun görevini başlatır ve bitmesini bekler.
pub fn run(command: &str, timeout: Duration) -> Result<(), String> {
    let name = TASKS.iter().find(|(_, c)| *c == command).map(|(n, _)| *n).ok_or("görev yok")?;
    let fail = |e: windows::core::Error| format!("{}: {}", t!("the task could not run", "görev çalıştırılamadı"), e.message());
    unsafe {
        let task = task(name).map_err(fail)?;
        let running = task.Run(&VARIANT::default()).map_err(fail)?;
        let start = Instant::now();
        loop {
            std::thread::sleep(Duration::from_millis(150));
            let _ = running.Refresh();
            let busy = matches!(task.State().map_err(fail)?, TASK_STATE_RUNNING | TASK_STATE_QUEUED);
            if !busy {
                break;
            }
            if start.elapsed() > timeout {
                return Err(t!("tunnel did not answer in time", "tunnel zamanında cevap vermedi").into());
            }
        }
        match task.LastTaskResult().map_err(fail)? {
            0 => Ok(()),
            code => Err(format!("{} ({code})", t!("tunnel refused the command", "tunnel komutu yerine getiremedi"))),
        }
    }
}

/// Bu kullanıcının güvenlik kimliği (S-1-5-21-…).
fn user_sid() -> windows::core::Result<String> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)?;
        let mut buf = [0u64; 32];
        let mut len = 0;
        let r = GetTokenInformation(token, TokenUser, Some(buf.as_mut_ptr().cast()), size_of_val(&buf) as u32, &mut len);
        let _ = CloseHandle(token);
        r?;
        let user = &*buf.as_ptr().cast::<TOKEN_USER>();
        let mut text = PWSTR::null();
        ConvertSidToStringSidW(user.User.Sid, &mut text)?;
        let sid = text.to_string().unwrap_or_default();
        let _ = LocalFree(Some(HLOCAL(text.0.cast())));
        Ok(sid)
    }
}

/// İzni ister: winloom'ın yönetici kopyası görevleri kaydeder; `install` ise önce tunnel'ı kurar.
pub fn grant(install: bool) -> Result<(), String> {
    let sid = user_sid().map_err(|e| e.message())?;
    win::elevate_self(&format!("tunnel {} {sid}", if install { "setup" } else { "grant" }))
}

/// Görevleri kaldırır (yönetici kopyada).
pub fn revoke() -> Result<(), String> {
    if TASKS.iter().all(|(name, _)| task(name).is_err()) { Ok(()) } else { win::elevate_self("tunnel revoke") }
}

fn xml(command: &str) -> String {
    let exe = crate::engine::exe();
    let limit = if command == "update" { "PT10M" } else { "PT3M" };
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Author>winloom</Author><Description>tunnel {command}</Description></RegistrationInfo>
  <Principals><Principal id="Author"><UserId>S-1-5-18</UserId><RunLevel>HighestAvailable</RunLevel></Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>Queue</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowStartOnDemand>true</AllowStartOnDemand>
    <Hidden>true</Hidden>
    <ExecutionTimeLimit>{limit}</ExecutionTimeLimit>
    <Priority>4</Priority>
  </Settings>
  <Actions Context="Author"><Exec><Command>{}</Command><Arguments>{command}</Arguments></Exec></Actions>
</Task>"#,
        exe.display()
    )
}

/// Kimlik yalnızca `S-1-…` biçiminde olabilir: güvenlik tanımına başka bir şey giremesin.
fn valid_sid(sid: &str) -> bool {
    sid.starts_with("S-1-") && sid.len() < 190 && sid[4..].chars().all(|c| c.is_ascii_digit() || c == '-')
}

/// Yönetici kopyada çalışır (`winloom tunnel …`).
pub fn cli(args: &[String]) -> Result<(), String> {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["grant", sid] => register(sid),
        ["setup", sid] => {
            install()?;
            register(sid)
        }
        ["revoke"] => unregister().map_err(|e| e.message()),
        _ => Err("komut yok".into()),
    }
}

/// tunnel'ın kendi kurulumu: son yayını indirir, özetini doğrular, `Program Files`'a koyar.
fn install() -> Result<(), String> {
    let script = format!("$ErrorActionPreference='Stop'; irm '{}' | iex", crate::engine::INSTALLER);
    let out = win::command("powershell.exe").args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &script]).output().map_err(|e| e.to_string())?;
    winloom_core::log!("tunnel kurulumu: {} {}", String::from_utf8_lossy(&out.stdout).trim(), String::from_utf8_lossy(&out.stderr).trim());
    if out.status.success() && crate::engine::exe().is_file() { Ok(()) } else { Err(t!("tunnel could not be installed", "tunnel kurulamadı").into()) }
}

fn register(sid: &str) -> Result<(), String> {
    if !valid_sid(sid) {
        return Err("kimlik geçersiz".into());
    }
    let go = || -> windows::core::Result<()> {
        unsafe {
            let root = service()?.GetFolder(&BSTR::from(r"\"))?;
            let folder = match root.GetFolder(&BSTR::from("winloom")) {
                Ok(f) => f,
                Err(_) => root.CreateFolder(&BSTR::from("winloom"), &VARIANT::default())?,
            };
            let access = VARIANT::from(BSTR::from(format!("D:P(A;;FA;;;BA)(A;;FA;;;SY)(A;;GRGX;;;{sid})")));
            for (name, command) in TASKS {
                let none = VARIANT::default();
                folder.RegisterTask(&BSTR::from(name), &BSTR::from(xml(command)), TASK_CREATE_OR_UPDATE.0, &none, &none, TASK_LOGON_SERVICE_ACCOUNT, &access)?;
            }
            Ok(())
        }
    };
    go().map_err(|e| e.message())
}

fn unregister() -> windows::core::Result<()> {
    unsafe {
        let root = service()?.GetFolder(&BSTR::from(r"\"))?;
        let Ok(folder) = root.GetFolder(&BSTR::from("winloom")) else { return Ok(()) };
        for (name, _) in TASKS {
            let _ = folder.DeleteTask(&BSTR::from(name), 0);
        }
        let _ = root.DeleteFolder(&BSTR::from("winloom"), 0);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn kimlik_denetimi() {
        assert!(super::valid_sid("S-1-5-21-1-2-3-1001"));
        assert!(!super::valid_sid("S-1-5-21)(A;;FA;;;WD"));
        assert!(super::valid_sid(&super::user_sid().unwrap()));
    }
}
