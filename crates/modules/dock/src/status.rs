//! Dock'un ucundaki durum: ağ, ses, pil. Hiçbiri yoklanmaz: ağ arayüz bildirimiyle, ses Core Audio
//! bildirimiyle, pil güç bildirimiyle değişince okunur. Bildirimler başka iş parçacıklarından gelir, dock'un
//! iş parçacığına mesaj olarak iletilir. (Saati arayüz kendisi yazar.)

use std::ffi::c_void;

use windows::Win32::Foundation::*;
use windows::Win32::Media::Audio::Endpoints::{
    IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl,
};
use windows::Win32::Media::Audio::*;
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Networking::WinSock::AF_UNSPEC;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::Win32::System::Power::{
    GetSystemPowerStatus, HPOWERNOTIFY, RegisterPowerSettingNotification, SYSTEM_POWER_STATUS,
    UnregisterPowerSettingNotification,
};
use windows::Win32::System::SystemServices::{GUID_ACDC_POWER_SOURCE, GUID_BATTERY_PERCENTAGE_REMAINING};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, implement};

use crate::shell;
use serde::Serialize;

/// Durum değişti: `shell::STATUS` mesajının wParam'ı.
pub const NET: usize = 1;
pub const VOLUME: usize = 2;
pub const DEVICE: usize = 3;
pub const POWER: usize = 4;

#[implement(IAudioEndpointVolumeCallback)]
struct VolumeClient;

impl IAudioEndpointVolumeCallback_Impl for VolumeClient_Impl {
    fn OnNotify(&self, _: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> windows::core::Result<()> {
        shell::post(shell::STATUS, VOLUME, 0);
        Ok(())
    }
}

#[implement(IMMNotificationClient)]
struct DeviceClient;

impl IMMNotificationClient_Impl for DeviceClient_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, role: ERole, _: &PCWSTR) -> windows::core::Result<()> {
        if flow == eRender && role == eConsole {
            shell::post(shell::STATUS, DEVICE, 0);
        }
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> windows::core::Result<()> {
        Ok(())
    }
}

unsafe extern "system" fn on_interface(_: *const c_void, _: *const MIB_IPINTERFACE_ROW, _: MIB_NOTIFICATION_TYPE) {
    shell::post(shell::STATUS, NET, 0);
}

#[derive(Clone, Copy, PartialEq, Default, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Net {
    #[default]
    None,
    Wifi,
    Ethernet,
    Other,
}

/// Arayüze giden hali.
#[derive(Clone, PartialEq, Default, Serialize)]
pub struct View {
    pub net: Net,
    /// 0..1; ses aygıtı yoksa boş.
    pub volume: Option<f32>,
    pub muted: bool,
    /// Yüzde; pil yoksa boş.
    pub battery: Option<u8>,
    pub plugged: bool,
}

/// Bildirim kayıtları. Dock'un iş parçacığında yaşar.
pub struct Status {
    pub view: View,
    enumerator: Option<IMMDeviceEnumerator>,
    devices: Option<IMMNotificationClient>,
    endpoint: Option<(IAudioEndpointVolume, IAudioEndpointVolumeCallback)>,
    power: Vec<HPOWERNOTIFY>,
    ip: HANDLE,
}

impl Status {
    pub fn new(hwnd: HWND) -> Self {
        let mut s = Status { view: View::default(), enumerator: None, devices: None, endpoint: None, power: Vec::new(), ip: HANDLE::default() };
        unsafe {
            if let Ok(e) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) {
                let c: IMMNotificationClient = DeviceClient.into();
                if e.RegisterEndpointNotificationCallback(&c).is_ok() {
                    s.devices = Some(c);
                }
                s.enumerator = Some(e);
            }
            for guid in [&GUID_ACDC_POWER_SOURCE, &GUID_BATTERY_PERCENTAGE_REMAINING] {
                s.power.extend(RegisterPowerSettingNotification(HANDLE(hwnd.0), guid, DEVICE_NOTIFY_WINDOW_HANDLE));
            }
            let _ = NotifyIpInterfaceChange(AF_UNSPEC, Some(on_interface), None, false, &mut s.ip);
        }
        for what in [NET, DEVICE, POWER] {
            s.read(what);
        }
        s
    }

    pub fn read(&mut self, what: usize) {
        match what {
            NET => self.view.net = net(),
            VOLUME => self.read_volume(),
            DEVICE => self.attach_volume(),
            _ => {
                let b = battery();
                self.view.battery = b.map(|b| b.0);
                self.view.plugged = b.is_some_and(|b| b.1);
            }
        }
    }

    /// Varsayılan çıkışa bağlanır (değişince yeniden).
    fn attach_volume(&mut self) {
        if let Some((v, c)) = self.endpoint.take() {
            let _ = unsafe { v.UnregisterControlChangeNotify(&c) };
        }
        self.endpoint = self.enumerator.as_ref().and_then(|e| unsafe {
            let v = e.GetDefaultAudioEndpoint(eRender, eConsole).ok()?.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).ok()?;
            let c: IAudioEndpointVolumeCallback = VolumeClient.into();
            let _ = v.RegisterControlChangeNotify(&c);
            Some((v, c))
        });
        self.read_volume();
    }

    fn read_volume(&mut self) {
        let now = self.endpoint.as_ref().and_then(|(v, _)| unsafe { Some((v.GetMasterVolumeLevelScalar().ok()?, v.GetMute().ok()?.as_bool())) });
        self.view.volume = now.map(|n| n.0);
        self.view.muted = now.is_some_and(|n| n.1);
    }

    /// Tekerlek: ses düzeyini yüzde `step` kadar değiştirir; 0: sessize alır ya da açar.
    pub fn change_volume(&mut self, step: i32) {
        let (Some((v, _)), Some(now)) = (&self.endpoint, self.view.volume) else { return };
        unsafe {
            if step == 0 {
                let _ = v.SetMute(!self.view.muted, std::ptr::null());
            } else {
                let _ = v.SetMasterVolumeLevelScalar((now + step as f32 / 100.0).clamp(0.0, 1.0), std::ptr::null());
            }
        }
    }
}

impl Drop for Status {
    fn drop(&mut self) {
        unsafe {
            if let Some((v, c)) = self.endpoint.take() {
                let _ = v.UnregisterControlChangeNotify(&c);
            }
            if let (Some(e), Some(c)) = (&self.enumerator, &self.devices) {
                let _ = e.UnregisterEndpointNotificationCallback(c);
            }
            for p in self.power.drain(..) {
                let _ = UnregisterPowerSettingNotification(p);
            }
            if !self.ip.is_invalid() {
                let _ = CancelMibChangeNotify2(self.ip);
            }
        }
    }
}

/// Bağlı mı, neyle: ağ geçidi olan, açık bir Wi-Fi ya da Ethernet bağdaştırıcısı aranır.
fn net() -> Net {
    let mut size = 16 * 1024u32;
    let mut buf: Vec<u64> = vec![0; size as usize / 8];
    let flags = GAA_FLAG_INCLUDE_GATEWAYS | GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    unsafe {
        let mut r = GetAdaptersAddresses(AF_UNSPEC.0 as u32, flags, None, Some(buf.as_mut_ptr().cast()), &mut size);
        if r == ERROR_BUFFER_OVERFLOW.0 {
            buf = vec![0; size as usize / 8 + 1];
            r = GetAdaptersAddresses(AF_UNSPEC.0 as u32, flags, None, Some(buf.as_mut_ptr().cast()), &mut size);
        }
        let mut best = Net::None;
        let mut a = if r == 0 { buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH } else { std::ptr::null() };
        while !a.is_null() {
            let ad = &*a;
            if ad.OperStatus == IfOperStatusUp && !ad.FirstGatewayAddress.is_null() {
                match (ad.IfType, best) {
                    (71, _) => return Net::Wifi,
                    (6, _) => best = Net::Ethernet,
                    (24, _) | (_, Net::Ethernet) => {}
                    _ => best = Net::Other,
                }
            }
            a = ad.Next;
        }
        best
    }
}

/// Pil yüzdesi ve prizde mi; pil yoksa `None`.
fn battery() -> Option<(u8, bool)> {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s) }
        .ok()
        .filter(|_| s.BatteryFlag & 128 == 0 && s.BatteryFlag != 255)
        .map(|_| (s.BatteryLifePercent.min(100), s.ACLineStatus == 1))
}
