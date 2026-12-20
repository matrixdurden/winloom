//! Gömülü DLL, ses hizmetinin yaptığı gibi yüklenip çağrılır: çalınan ses mikrofon sinyaline gerçekten
//! karışıyor mu. Kurulum (yönetici izni) gerekmez; ortak bellek geçici bir klasörde açılır.

use std::ffi::c_void;

use windows::Win32::Media::Audio::Apo::*;
use windows::Win32::Media::Audio::WAVEFORMATEX;
use windows::Win32::Media::Multimedia::KSDATAFORMAT_SUBTYPE_IEEE_FLOAT;
use windows::Win32::System::Com::IClassFactory;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::core::{BOOL, GUID, HRESULT, Interface, PCWSTR, implement, s};

use crate::bus::{self, APO_CLSID};
use crate::player::{Again, Play, Player, tests::{tone, wait_playing}};
use winloom_core::win;

/// 48 kHz, tek kanal, 32 bit float: sıradan bir mikrofon.
#[implement(IAudioMediaType)]
struct Format;

impl IAudioMediaType_Impl for Format_Impl {
    fn IsCompressedFormat(&self) -> windows::core::Result<BOOL> {
        Ok(false.into())
    }
    fn IsEqual(&self, _: windows::core::Ref<IAudioMediaType>) -> windows::core::Result<u32> {
        Ok(0)
    }
    fn GetAudioFormat(&self) -> *mut WAVEFORMATEX {
        std::ptr::null_mut()
    }
    fn GetUncompressedAudioFormat(&self, out: *mut UNCOMPRESSEDAUDIOFORMAT) -> windows::core::Result<()> {
        unsafe {
            *out = UNCOMPRESSEDAUDIOFORMAT {
                guidFormatType: KSDATAFORMAT_SUBTYPE_IEEE_FLOAT,
                dwSamplesPerFrame: 1,
                dwBytesPerSampleContainer: 4,
                dwValidBitsPerSample: 32,
                fFramesPerSecond: 48_000.0,
                dwChannelMask: 4,
            }
        };
        Ok(())
    }
}

#[test]
fn ses_mikrofona_karisir() {
    let dir = std::env::temp_dir().join("winloom-apo-deneme");
    std::fs::create_dir_all(&dir).unwrap();
    unsafe { std::env::set_var("ProgramData", &dir) };
    win::com();
    let shared = bus::create().unwrap();
    shared.reset(1.0);

    const N: usize = 480;
    let mut buffer = vec![0.1f32; N];
    let peak = unsafe {
        let dll = LoadLibraryW(PCWSTR(win::wide(env!("APO_DLL")).as_ptr()));
        // Derleme WSL'de: yol Windows'ta başka görünür; o zaman gömülü baytlar yazılıp yüklenir.
        let dll = dll.unwrap_or_else(|_| {
            let path = dir.join("apo.dll");
            let _ = std::fs::write(&path, include_bytes!(env!("APO_DLL")));
            LoadLibraryW(PCWSTR(win::wide(&path).as_ptr())).unwrap()
        });
        type Get = unsafe extern "system" fn(*const GUID, *const GUID, *mut *mut c_void) -> HRESULT;
        let get: Get = std::mem::transmute(GetProcAddress(dll, s!("DllGetClassObject")).unwrap());
        let mut p = std::ptr::null_mut();
        get(&APO_CLSID, &IClassFactory::IID, &mut p).ok().unwrap();
        let apo: IAudioProcessingObject = IClassFactory::from_raw(p).CreateInstance(None).unwrap();
        let init = APOInitBaseStruct { cbSize: size_of::<APOInitBaseStruct>() as u32, clsid: APO_CLSID };
        apo.Initialize(std::slice::from_raw_parts(&raw const init as *const u8, size_of_val(&init))).unwrap();

        let format: IAudioMediaType = Format.into();
        let d = APO_CONNECTION_DESCRIPTOR {
            Type: APO_CONNECTION_BUFFER_TYPE_EXTERNAL,
            pBuffer: buffer.as_mut_ptr() as usize,
            u32MaxFrameCount: N as u32,
            pFormat: std::mem::ManuallyDrop::new(Some(format.clone())),
            u32Signature: 0,
        };
        let cfg: IAudioProcessingObjectConfiguration = apo.cast().unwrap();
        cfg.LockForProcess(&[&d], &[&d]).unwrap();

        let path = dir.join("ton.wav");
        tone(&path, 0.5, 0.4);
        let player = Player::start(shared, |_| {}, || {});
        player.play(Play { id: 2, path, gain: 1.0, start: 0.0, end: 0.0, looped: false }, Again::Stop, false);
        wait_playing(&player);

        let rt: IAudioProcessingObjectRT = apo.cast().unwrap();
        let c = APO_CONNECTION_PROPERTY { pBuffer: d.pBuffer, u32ValidFrameCount: N as u32, u32BufferFlags: BUFFER_VALID, u32Signature: 0 };
        let mut o = c;
        rt.APOProcess(1, &(&raw const c), 1, &mut (&raw mut o));
        let peak = buffer.iter().fold(0.0f32, |m, v| m.max(*v));
        cfg.UnlockForProcess().unwrap();
        peak
    };
    // Konuşma (0.1) durur, ton (0.4) üstüne eklenir; efekt çalıştığını uygulamaya bildirir.
    assert!((peak - 0.5).abs() < 0.03, "{peak}");
    assert!(shared.since_beat() < 1.0);
}
