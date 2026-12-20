//! Ses aygıtları: listesi, düzeyi, varsayılanı; değişiklikleri haber veren dinleyiciler.

use serde::{Deserialize, Serialize};
use std::sync::Arc;

use windows::Win32::Devices::FunctionDiscovery::{PKEY_Device_DeviceDesc, PKEY_Device_FriendlyName};
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::Endpoints::{
    IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl, IAudioMeterInformation,
};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::StructuredStorage::{PropVariantToStringAlloc, PropVariantToUInt32};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree, STGM_READ};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::core::{GUID, PCWSTR, Result, implement};
use winloom_core::{t, win};

/// Kayıtta duran aygıt: kimliği tutmazsa (başka USB yuvası) adından bulunur.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DeviceRef {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Device {
    pub id: String,
    /// Aygıtın kendi adı ("MATRIX PODS") ve türünün Windows'taki adı ("Kulaklıklar").
    pub name: String,
    pub role: String,
    pub kind: &'static str,
    pub default: bool,
    /// Aramalarda kullanılan aygıt.
    pub calls: bool,
    pub level: f32,
    pub muted: bool,
}

pub fn find<'a>(list: &'a [Device], want: &DeviceRef) -> Option<&'a Device> {
    list.iter().find(|d| d.id == want.id).or_else(|| list.iter().find(|d| d.name == want.name))
}

pub fn enumerator() -> Result<IMMDeviceEnumerator> {
    win::com();
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
}

/// Core Audio'nun ayırdığı metin.
pub fn take(p: windows::core::PWSTR) -> String {
    unsafe {
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0.cast()));
        s
    }
}

fn property(store: &IPropertyStore, key: &PROPERTYKEY) -> Option<String> {
    unsafe { PropVariantToStringAlloc(&store.GetValue(key).ok()?).ok().map(take) }
}

#[allow(non_upper_case_globals)] // Windows’un adları
fn kind(store: &IPropertyStore) -> &'static str {
    let form = unsafe { store.GetValue(&PKEY_AudioEndpoint_FormFactor).and_then(|v| PropVariantToUInt32(&v)) };
    match form.map(|f| EndpointFormFactor(f as i32)) {
        Ok(Headphones) => "headphones",
        Ok(Headset | Handset) => "headset",
        Ok(Microphone) => "mic",
        Ok(DigitalAudioDisplayDevice) => "screen",
        Ok(LineLevel | SPDIF | UnknownDigitalPassthrough) => "line",
        _ => "speakers",
    }
}

/// "Kulaklıklar (MATRIX PODS)" → ("MATRIX PODS", "Kulaklıklar").
fn split_name(full: &str) -> (String, String) {
    match full.split_once(" (").and_then(|(a, b)| Some((b.strip_suffix(')')?, a))) {
        Some((name, role)) => (name.into(), role.into()),
        None => (full.into(), String::new()),
    }
}

/// Bağlı aygıtlar, ada göre sıralı.
pub fn list(e: &IMMDeviceEnumerator, flow: EDataFlow) -> Result<Vec<(Device, IMMDevice)>> {
    unsafe {
        let default = |role| e.GetDefaultAudioEndpoint(flow, role).and_then(|d| d.GetId()).map(take).unwrap_or_default();
        let (main, calls) = (default(eConsole), default(eCommunications));
        let all = e.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)?;
        let mut out = Vec::new();
        for i in 0..all.GetCount()? {
            // Aygıt sayarken çekilebilir: okunamayan atlanır.
            let read = || -> Result<(Device, IMMDevice)> {
                let d = all.Item(i)?;
                let id = take(d.GetId()?);
                let store = d.OpenPropertyStore(STGM_READ)?;
                let full = property(&store, &PKEY_Device_FriendlyName).or_else(|| property(&store, &PKEY_Device_DeviceDesc)).unwrap_or_default();
                let (name, role) = split_name(&full);
                let v: IAudioEndpointVolume = d.Activate(CLSCTX_ALL, None)?;
                let device = Device {
                    default: id == main,
                    calls: id == calls,
                    id,
                    name,
                    role,
                    kind: if flow == eCapture { "mic" } else { kind(&store) },
                    level: v.GetMasterVolumeLevelScalar()?,
                    muted: v.GetMute()?.as_bool(),
                };
                Ok((device, d))
            };
            out.extend(read());
        }
        distinct(out.iter_mut().map(|(d, _)| d).collect());
        out.sort_by_key(|(d, _)| (d.name.to_lowercase(), d.id.clone()));
        Ok(out)
    }
}

/// Aynı kartın hoparlörü ve kulaklığı aynı adı taşır: öyleyse türleri öne geçer.
fn distinct(mut list: Vec<&mut Device>) {
    let names: Vec<String> = list.iter().map(|d| d.name.clone()).collect();
    for d in list.iter_mut().filter(|d| !d.role.is_empty() && names.iter().filter(|n| **n == d.name).count() > 1) {
        let d = &mut **d;
        std::mem::swap(&mut d.name, &mut d.role);
    }
}

fn open(id: &str) -> Result<IMMDevice> {
    let id = win::wide(id);
    unsafe { enumerator()?.GetDevice(PCWSTR(id.as_ptr())) }
}

/// Aygıt bağlı ve çalışır mı (kopmuş Bluetooth, çekilmiş USB değil).
pub fn active(id: &str) -> bool {
    open(id).and_then(|d| unsafe { d.GetState() }).is_ok_and(|s| s == DEVICE_STATE_ACTIVE)
}

pub fn volume(id: &str) -> std::result::Result<IAudioEndpointVolume, String> {
    open(id).and_then(|d| unsafe { d.Activate(CLSCTX_ALL, None) }).map_err(|_| t!("this device is no longer connected", "bu aygıt artık bağlı değil").into())
}

pub fn set_level(id: &str, level: f32) -> std::result::Result<(), String> {
    unsafe { volume(id)?.SetMasterVolumeLevelScalar(level.clamp(0.0, 1.0), std::ptr::null()) }.map_err(|e| e.message())
}

pub fn set_mute(id: &str, mute: bool) -> std::result::Result<(), String> {
    unsafe { volume(id)?.SetMute(mute, std::ptr::null()) }.map_err(|e| e.message())
}

pub fn meter(d: &IMMDevice) -> Option<IAudioMeterInformation> {
    unsafe { d.Activate(CLSCTX_ALL, None).ok() }
}

/// Windows'un Ses ayarlarının varsayılan aygıtı değiştirdiği, belgelenmemiş arayüz. Yalnızca
/// `SetDefaultEndpoint` çağrılır; öncekiler sıra tutsun diye var.
#[allow(non_snake_case)]
mod policy {
    use windows::Win32::Media::Audio::ERole;
    use windows_core::{HRESULT, IUnknown, IUnknown_Vtbl, PCWSTR, interface};

    #[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
    pub unsafe trait IPolicyConfig: IUnknown {
        fn GetMixFormat(&self) -> HRESULT;
        fn GetDeviceFormat(&self) -> HRESULT;
        fn ResetDeviceFormat(&self) -> HRESULT;
        fn SetDeviceFormat(&self) -> HRESULT;
        fn GetProcessingPeriod(&self) -> HRESULT;
        fn SetProcessingPeriod(&self) -> HRESULT;
        fn GetShareMode(&self) -> HRESULT;
        fn SetShareMode(&self) -> HRESULT;
        fn GetPropertyValue(&self) -> HRESULT;
        fn SetPropertyValue(&self) -> HRESULT;
        pub fn SetDefaultEndpoint(&self, id: PCWSTR, role: ERole) -> HRESULT;
    }
}

const POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

/// Hangi rollerin varsayılanı değişsin.
#[derive(Clone, Copy, PartialEq)]
pub enum Use {
    All,
    /// Aramalar dışında her şey.
    Media,
    Calls,
}

pub fn set_default(id: &str, what: Use) -> std::result::Result<(), String> {
    win::com();
    let roles: &[ERole] = match what {
        Use::All => &[eConsole, eMultimedia, eCommunications],
        Use::Media => &[eConsole, eMultimedia],
        Use::Calls => &[eCommunications],
    };
    let id = win::wide(id);
    let go = || -> Result<()> {
        unsafe {
            let p: policy::IPolicyConfig = CoCreateInstance(&POLICY_CONFIG, None, CLSCTX_ALL)?;
            roles.iter().try_for_each(|r| p.SetDefaultEndpoint(PCWSTR(id.as_ptr()), *r).ok())
        }
    };
    go().map_err(|e| format!("{}: {}", t!("the default device could not be changed", "varsayılan aygıt değiştirilemedi"), e.message()))
}

/// Mikrofonu dinlemeye başlar (kaydetmeden): ölçer yalnızca biri dinlerken oynar.
pub fn listen(id: &str) -> Result<IAudioClient> {
    unsafe {
        let client: IAudioClient = open(id)?.Activate(CLSCTX_ALL, None)?;
        let format = client.GetMixFormat()?;
        let r = client.Initialize(AUDCLNT_SHAREMODE_SHARED, 0, 1_000_000, 0, format, None);
        CoTaskMemFree(Some(format as *const _));
        r?;
        client.Start()?;
        Ok(client)
    }
}

// --- Olaylar ---

pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// Olay iş parçacığında Core Audio çağırmak yasak: yalnızca döngüyü uyandırır.
#[implement(IMMNotificationClient)]
struct DeviceEvents(Wake);

impl IMMNotificationClient_Impl for DeviceEvents_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> {
        (self.0)();
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
        (self.0)();
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> {
        (self.0)();
        Ok(())
    }
    fn OnDefaultDeviceChanged(&self, _: EDataFlow, _: ERole, _: &PCWSTR) -> Result<()> {
        (self.0)();
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}

#[implement(IAudioEndpointVolumeCallback)]
struct VolumeEvents(Wake);

impl IAudioEndpointVolumeCallback_Impl for VolumeEvents_Impl {
    fn OnNotify(&self, _: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        (self.0)();
        Ok(())
    }
}

/// Aygıt takılıp çıkınca, varsayılan değişince haber verir.
pub struct DeviceWatch(IMMDeviceEnumerator, IMMNotificationClient);

impl DeviceWatch {
    pub fn new(e: &IMMDeviceEnumerator, wake: Wake) -> Result<DeviceWatch> {
        let client: IMMNotificationClient = DeviceEvents(wake).into();
        unsafe { e.RegisterEndpointNotificationCallback(&client)? };
        Ok(DeviceWatch(e.clone(), client))
    }
}

impl Drop for DeviceWatch {
    fn drop(&mut self) {
        let _ = unsafe { self.0.UnregisterEndpointNotificationCallback(&self.1) };
    }
}

/// Varsayılan mikrofon başka yerden (dizüstünün mikrofon tuşu, Windows) susturulunca haber verir.
pub struct MicWatch {
    pub id: String,
    volume: IAudioEndpointVolume,
    client: IAudioEndpointVolumeCallback,
}

impl MicWatch {
    pub fn new(id: &str, wake: Wake) -> Option<MicWatch> {
        let volume = volume(id).ok()?;
        let client: IAudioEndpointVolumeCallback = VolumeEvents(wake).into();
        unsafe { volume.RegisterControlChangeNotify(&client).ok()? };
        Some(MicWatch { id: id.into(), volume, client })
    }
}

impl Drop for MicWatch {
    fn drop(&mut self) {
        let _ = unsafe { self.volume.UnregisterControlChangeNotify(&self.client) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ad_ayrilir() {
        assert_eq!(split_name("Kulaklıklar (MATRIX PODS)"), ("MATRIX PODS".into(), "Kulaklıklar".into()));
        assert_eq!(split_name("Hoparlör (Realtek(R) Audio)"), ("Realtek(R) Audio".into(), "Hoparlör".into()));
        assert_eq!(split_name("Cable"), ("Cable".into(), String::new()));
    }

    #[test]
    fn ayni_adlar_ayrilir() {
        let d = |name: &str, role: &str| Device { id: role.into(), name: name.into(), role: role.into(), kind: "line", default: false, calls: false, level: 1.0, muted: false };
        let mut l = [d("Realtek", "Hoparlör"), d("Realtek", "Kulaklık"), d("PODS", "Kulaklık")];
        distinct(l.iter_mut().collect());
        assert_eq!(l.map(|d| (d.name, d.role)), [("Hoparlör", "Realtek"), ("Kulaklık", "Realtek"), ("PODS", "Kulaklık")].map(|(a, b)| (a.into(), b.into())));
    }

    /// Bu bilgisayarın aygıtları okunabiliyor (hiçbir şey değişmez).
    #[test]
    fn aygitlar_okunur() {
        let e = enumerator().unwrap();
        for flow in [eRender, eCapture] {
            let all = list(&e, flow).unwrap();
            assert!(all.iter().filter(|(d, _)| d.default).count() <= 1);
            assert!(all.iter().all(|(d, _)| !d.name.is_empty() && (0.0..=1.0).contains(&d.level)));
        }
    }
}
