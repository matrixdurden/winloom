//! Windows güç ayarları: güç modu katmanı, pildeyken kapak ve işlemci sınırı, ekranın hızı.
//! Hiçbiri yönetici izni istemez.

use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Power::*;
use windows::Win32::System::SystemServices::{GUID_LIDCLOSE_ACTION, GUID_PROCESSOR_SETTINGS_SUBGROUP, GUID_PROCESSOR_THROTTLE_MAXIMUM, GUID_SYSTEM_BUTTON_SUBGROUP};
use windows::core::{GUID, PCWSTR};

/// Windows'un güç modu (Ayarlar › Güç modu).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Overlay {
    Efficiency,
    Balanced,
    Performance,
}

impl Overlay {
    const ALL: [(Overlay, GUID); 3] = [
        (Overlay::Efficiency, GUID::from_u128(0x961cc777_2547_4f9d_8174_7d86181b8a7a)),
        (Overlay::Balanced, GUID::zeroed()),
        (Overlay::Performance, GUID::from_u128(0xded574b5_45a0_4f42_8737_46345c09c238)),
    ];
}

// windows crate'inde yok: powrprof.dll'in Windows 10/11'de sabit dışa aktarımları.
#[link(name = "powrprof")]
unsafe extern "system" {
    fn PowerSetActiveOverlayScheme(overlay: *const GUID) -> u32;
    fn PowerGetEffectiveOverlayScheme(overlay: *mut GUID) -> u32;
}

/// Şu anki güç kaynağının katmanı; Windows prizde ve pilde ayrı tutar.
pub fn overlay() -> Option<Overlay> {
    let mut g = GUID::zeroed();
    let ok = unsafe { PowerGetEffectiveOverlayScheme(&mut g) } == 0;
    Overlay::ALL.iter().find(|(_, x)| ok && *x == g).map(|(o, _)| *o)
}

pub fn set_overlay(o: Overlay) -> bool {
    let g = Overlay::ALL.iter().find(|(x, _)| *x == o).unwrap().1;
    overlay() == Some(o) || unsafe { PowerSetActiveOverlayScheme(&g) } == 0
}

fn scheme() -> Option<GUID> {
    let mut p: *mut GUID = std::ptr::null_mut();
    unsafe {
        if PowerGetActiveScheme(None, &mut p).0 != 0 || p.is_null() {
            return None;
        }
        let g = *p;
        let _ = LocalFree(Some(HLOCAL(p.cast())));
        Some(g)
    }
}

fn read_dc(sub: &GUID, setting: &GUID) -> Option<u32> {
    let s = scheme()?;
    let mut v = 0u32;
    (unsafe { PowerReadDCValueIndex(None, Some(&s), Some(sub), Some(setting), &mut v) } == 0).then_some(v)
}

fn write_dc(sub: &GUID, setting: &GUID, v: u32) -> bool {
    if read_dc(sub, setting) == Some(v) {
        return true;
    }
    let Some(s) = scheme() else { return false };
    unsafe { PowerWriteDCValueIndex(None, &s, Some(sub), Some(setting), v) == 0 && PowerSetActiveScheme(None, Some(&s)).0 == 0 }
}

/// Pildeyken kapak kapanınca: 0 hiçbir şey, 1 uyku, 2 hazırda beklet, 3 kapat.
pub fn lid() -> Option<u32> {
    read_dc(&GUID_SYSTEM_BUTTON_SUBGROUP, &GUID_LIDCLOSE_ACTION)
}

pub fn set_lid(v: u32) -> bool {
    write_dc(&GUID_SYSTEM_BUTTON_SUBGROUP, &GUID_LIDCLOSE_ACTION, v)
}

/// Pildeyken işlemcinin üst sınırı (yüzde).
pub fn cpu() -> Option<u32> {
    read_dc(&GUID_PROCESSOR_SETTINGS_SUBGROUP, &GUID_PROCESSOR_THROTTLE_MAXIMUM)
}

pub fn set_cpu(v: u32) -> bool {
    write_dc(&GUID_PROCESSOR_SETTINGS_SUBGROUP, &GUID_PROCESSOR_THROTTLE_MAXIMUM, v)
}

fn mode(which: ENUM_DISPLAY_SETTINGS_MODE) -> Option<DEVMODEW> {
    let mut dm = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
    unsafe { EnumDisplaySettingsW(PCWSTR::null(), which, &mut dm).as_bool() }.then_some(dm)
}

/// Ana ekranın hızı (Hz).
pub fn refresh() -> Option<u32> {
    mode(ENUM_CURRENT_SETTINGS).map(|m| m.dmDisplayFrequency)
}

/// Ana ekranın şimdiki çözünürlükte desteklediği hızlar.
pub fn refresh_rates() -> Vec<u32> {
    let Some(now) = mode(ENUM_CURRENT_SETTINGS) else { return Vec::new() };
    let mut v: Vec<u32> = (0..)
        .map_while(|i| mode(ENUM_DISPLAY_SETTINGS_MODE(i)))
        .filter(|m| (m.dmPelsWidth, m.dmPelsHeight, m.dmBitsPerPel) == (now.dmPelsWidth, now.dmPelsHeight, now.dmBitsPerPel))
        .map(|m| m.dmDisplayFrequency)
        .collect();
    v.sort();
    v.dedup();
    v
}

/// Yalnızca hızı değiştirir ve kalıcı yazmaz: winloom açılmasa Windows kendi ayarıyla başlar.
pub fn set_refresh(hz: u32) -> bool {
    let Some(mut dm) = mode(ENUM_CURRENT_SETTINGS) else { return false };
    if dm.dmDisplayFrequency == hz {
        return true;
    }
    dm.dmDisplayFrequency = hz;
    dm.dmFields = DM_DISPLAYFREQUENCY;
    unsafe { ChangeDisplaySettingsW(Some(&dm), CDS_TYPE(0)) == DISP_CHANGE_SUCCESSFUL }
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct Status {
    pub ac: bool,
    pub percent: u8,
    /// Makinede pil var mı.
    pub battery: bool,
}

pub fn status() -> Status {
    let mut s = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut s) }.is_err() {
        return Status { ac: true, percent: 100, battery: false };
    }
    Status { ac: s.ACLineStatus == 1, percent: s.BatteryLifePercent.min(100), battery: s.BatteryFlag & 128 == 0 }
}
