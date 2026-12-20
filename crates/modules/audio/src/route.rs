//! Bir uygulamayı başka çıkışa yönlendirme: Windows'un "uygulama ses tercihleri" sayfasının
//! kullandığı, belgelenmemiş arayüz. Windows tercihi uygulamanın exe'siyle saklar, kalıcıdır.
//! Arayüz yoksa (Windows 10) yönlendirme sayfada görünmez.

use windows::Win32::Media::Audio::{eConsole, eMultimedia, eRender};
use windows::Win32::System::WinRT::RoGetActivationFactory;
use windows_core::HSTRING;
use winloom_core::{t, win};

/// Yalnızca son ikisi çağrılır; öncekiler sıra tutsun diye var.
#[allow(non_snake_case)]
mod com {
    use std::ffi::c_void;
    use windows::Win32::Media::Audio::{EDataFlow, ERole};
    use windows_core::{HRESULT, HSTRING, IUnknown, IUnknown_Vtbl, interface};

    #[interface("ab3d4648-e242-459f-b02f-541c70306324")]
    pub unsafe trait IAudioPolicyConfig: IUnknown {
        // IInspectable'ın üçü.
        fn GetIids(&self) -> HRESULT;
        fn GetRuntimeClassName(&self) -> HRESULT;
        fn GetTrustLevel(&self) -> HRESULT;
        fn add_CtxVolumeChange(&self) -> HRESULT;
        fn remove_CtxVolumeChange(&self) -> HRESULT;
        fn add_RingerVibrateStateChanged(&self) -> HRESULT;
        fn remove_RingerVibrateStateChanged(&self) -> HRESULT;
        fn SetVolumeGroupGainForId(&self) -> HRESULT;
        fn GetVolumeGroupGainForId(&self) -> HRESULT;
        fn GetActiveVolumeGroupForEndpointId(&self) -> HRESULT;
        fn GetVolumeGroupsForEndpoint(&self) -> HRESULT;
        fn GetCurrentVolumeContext(&self) -> HRESULT;
        fn SetVolumeGroupMuteForId(&self) -> HRESULT;
        fn GetVolumeGroupMuteForId(&self) -> HRESULT;
        fn SetRingerVibrateState(&self) -> HRESULT;
        fn GetRingerVibrateState(&self) -> HRESULT;
        fn SetPreferredChatApplication(&self) -> HRESULT;
        fn ResetPreferredChatApplication(&self) -> HRESULT;
        fn GetPreferredChatApplication(&self) -> HRESULT;
        fn GetCurrentChatApplications(&self) -> HRESULT;
        fn add_ChatContextChanged(&self) -> HRESULT;
        fn remove_ChatContextChanged(&self) -> HRESULT;
        pub fn SetPersistedDefaultAudioEndpoint(&self, pid: u32, flow: EDataFlow, role: ERole, id: *mut c_void) -> HRESULT;
        pub fn GetPersistedDefaultAudioEndpoint(&self, pid: u32, flow: EDataFlow, role: ERole, id: *mut HSTRING) -> HRESULT;
    }
}

/// Aygıt kimliği burada aygıt arayüzü yolu olarak yazılır.
const HEAD: &str = r"\\?\SWD#MMDEVAPI#";
const TAIL: &str = "#{e6327cad-dcec-4949-ae8a-991e976a79d2}";

fn factory() -> windows_core::Result<com::IAudioPolicyConfig> {
    win::com();
    unsafe { RoGetActivationFactory(&HSTRING::from("Windows.Media.Internal.AudioPolicyConfig")) }
}

pub fn supported() -> bool {
    factory().is_ok()
}

pub fn get(pid: u32) -> Option<String> {
    let mut id = HSTRING::new();
    unsafe { factory().ok()?.GetPersistedDefaultAudioEndpoint(pid, eRender, eMultimedia, &mut id).ok().ok()? };
    unwrap(&id.to_string_lossy())
}

fn unwrap(path: &str) -> Option<String> {
    Some(path.strip_prefix(HEAD)?.strip_suffix(TAIL)?.into())
}

pub fn set(pid: u32, output: Option<&str>) -> Result<(), String> {
    let id = output.map(|o| HSTRING::from(format!("{HEAD}{o}{TAIL}"))).unwrap_or_default();
    let go = || -> windows_core::Result<()> {
        let f = factory()?;
        for role in [eMultimedia, eConsole] {
            unsafe { f.SetPersistedDefaultAudioEndpoint(pid, eRender, role, std::mem::transmute_copy(&id)).ok()? };
        }
        Ok(())
    };
    go().map_err(|e| format!("{}: {}", t!("the app could not be moved to that output", "uygulama o çıkışa geçirilemedi"), e.message()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn kimlik_acilir() {
        let id = "{0.0.0.00000000}.{aa}";
        assert_eq!(super::unwrap(&format!("{}{id}{}", super::HEAD, super::TAIL)).as_deref(), Some(id));
        assert_eq!(super::unwrap(""), None);
    }
}
