//! HKLM'deki anahtarlar: ses aygıtlarının `FxProperties`'i yöneticiye de kapalıdır, yedekleme / geri
//! yükleme ayrıcalığıyla açılır (`privileges`, sonra `Key::open(…, true)`).

use windows::Win32::Foundation::{CloseHandle, ERROR_FILE_NOT_FOUND, HANDLE, LUID, WIN32_ERROR};
use windows::Win32::Security::{AdjustTokenPrivileges, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY};
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::{PCWSTR, w};
use winloom_core::win;

pub type Res<T> = Result<T, Box<dyn std::error::Error>>;

fn check(e: WIN32_ERROR, what: &str) -> Res<()> {
    if e.is_ok() {
        Ok(())
    } else {
        Err(format!("{what}: {}", windows::core::Error::from(e.to_hresult()).message()).into())
    }
}

/// Yükseltilmiş süreçte bir kez.
pub fn privileges() -> Res<()> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut token)?;
        for name in [w!("SeBackupPrivilege"), w!("SeRestorePrivilege")] {
            let mut luid = LUID::default();
            LookupPrivilegeValueW(None, name, &mut luid)?;
            let tp = TOKEN_PRIVILEGES {
                PrivilegeCount: 1,
                Privileges: [LUID_AND_ATTRIBUTES { Luid: luid, Attributes: SE_PRIVILEGE_ENABLED }],
            };
            AdjustTokenPrivileges(token, false, Some(&tp), 0, None, None)?;
        }
        let _ = CloseHandle(token);
        Ok(())
    }
}

pub struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

impl Key {
    pub fn open(path: &str, backup: bool) -> Res<Self> {
        let p = win::wide(path);
        let mut h = HKEY::default();
        let opts = if backup { REG_OPTION_BACKUP_RESTORE } else { REG_OPTION_NON_VOLATILE };
        let e = unsafe {
            RegCreateKeyExW(
                HKEY_LOCAL_MACHINE,
                PCWSTR(p.as_ptr()),
                None,
                PCWSTR::null(),
                opts,
                KEY_ALL_ACCESS,
                None,
                &mut h,
                None,
            )
        };
        check(e, path)?;
        Ok(Self(h))
    }

    pub fn read(path: &str) -> Res<Self> {
        let p = win::wide(path);
        let mut h = HKEY::default();
        check(unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, PCWSTR(p.as_ptr()), None, KEY_READ, &mut h) }, path)?;
        Ok(Self(h))
    }

    pub fn get(&self, name: &str) -> Option<String> {
        let n = win::wide(name);
        let mut buf = [0u16; 512];
        let mut len = (buf.len() * 2) as u32;
        let e = unsafe {
            RegGetValueW(
                self.0,
                None,
                PCWSTR(n.as_ptr()),
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr().cast()),
                Some(&mut len),
            )
        };
        e.is_ok().then(|| String::from_utf16_lossy(&buf[..(len as usize / 2).saturating_sub(1)]))
    }

    pub fn multi(&self, name: &str) -> Option<Vec<String>> {
        let n = win::wide(name);
        let mut buf = [0u16; 2048];
        let mut len = (buf.len() * 2) as u32;
        let e = unsafe {
            RegGetValueW(
                self.0,
                None,
                PCWSTR(n.as_ptr()),
                RRF_RT_REG_MULTI_SZ,
                None,
                Some(buf.as_mut_ptr().cast()),
                Some(&mut len),
            )
        };
        e.is_ok().then(|| {
            String::from_utf16_lossy(&buf[..len as usize / 2])
                .split('\0')
                .filter(|s| !s.is_empty())
                .map(String::from)
                .collect()
        })
    }

    pub fn set_multi(&self, name: &str, items: &[String]) -> Res<()> {
        let mut v: Vec<u16> = Vec::new();
        for s in items {
            v.extend(s.encode_utf16());
            v.push(0);
        }
        v.push(0);
        self.set_raw(name, REG_MULTI_SZ, &v.iter().flat_map(|c| c.to_le_bytes()).collect::<Vec<u8>>())
    }

    pub fn dword(&self, name: &str) -> Option<u32> {
        let n = win::wide(name);
        let (mut v, mut len) = (0u32, 4u32);
        let e = unsafe {
            RegGetValueW(
                self.0,
                None,
                PCWSTR(n.as_ptr()),
                RRF_RT_REG_DWORD,
                None,
                Some((&mut v as *mut u32).cast()),
                Some(&mut len),
            )
        };
        e.is_ok().then_some(v)
    }

    pub fn exists(&self, name: &str) -> bool {
        let n = win::wide(name);
        unsafe { RegGetValueW(self.0, None, PCWSTR(n.as_ptr()), RRF_RT_ANY, None, None, None).is_ok() }
    }

    pub fn set_raw(&self, name: &str, kind: REG_VALUE_TYPE, data: &[u8]) -> Res<()> {
        let n = win::wide(name);
        check(unsafe { RegSetValueExW(self.0, PCWSTR(n.as_ptr()), None, kind, Some(data)) }, name)
    }

    pub fn set(&self, name: &str, value: &str) -> Res<()> {
        let v = win::wide(value);
        self.set_raw(name, REG_SZ, unsafe { std::slice::from_raw_parts(v.as_ptr().cast(), v.len() * 2) })
    }

    pub fn set_dword(&self, name: &str, value: u32) -> Res<()> {
        self.set_raw(name, REG_DWORD, &value.to_le_bytes())
    }

    pub fn delete(&self, name: &str) {
        let n = win::wide(name);
        unsafe {
            let _ = RegDeleteValueW(self.0, PCWSTR(n.as_ptr()));
        }
    }
}

/// Anahtarı altındakilerle siler; zaten yoksa sorun değil.
pub fn delete_tree(path: &str) -> Res<()> {
    let p = win::wide(path);
    match unsafe { RegDeleteTreeW(HKEY_LOCAL_MACHINE, PCWSTR(p.as_ptr())) } {
        ERROR_FILE_NOT_FOUND => Ok(()),
        e => check(e, path),
    }
}
