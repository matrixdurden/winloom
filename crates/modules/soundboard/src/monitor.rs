//! Kulaklık: çalan sesleri sana da çalar (varsayılan ya da seçtiğin çıkışta). Bir ses başlayınca
//! açılır, 2 saniye sessizlikten sonra kapanır; böylece boştayken ses motorunu tutmaz ve
//! varsayılan cihaz değişirse bir sonraki seste yenisine geçer. Oturum sürerken gelen
//! uyandırma olayda bekler; oturum kapanınca yenisi hemen açılır.

use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::Multimedia::WAVE_FORMAT_IEEE_FLOAT;
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree, STGM_READ};
use windows::Win32::System::Threading::{
    AvRevertMmThreadCharacteristics, AvSetMmThreadCharacteristicsW, CreateEventW, INFINITE, SetEvent,
    WaitForSingleObject,
};
use windows::core::{PCWSTR, w};

use crate::bus::{Bus, Mixer};
use winloom_core::{log, win};

const IDLE_CLOSE: Duration = Duration::from_secs(2);

pub struct Monitor {
    shared: Arc<Shared>,
}

struct Shared {
    /// Otomatik sıfırlanan olay (HANDLE).
    wake: usize,
    gain: AtomicU32,
    /// Seçilen çıkış; boşsa varsayılan.
    device: Mutex<String>,
    closing: AtomicBool,
}

impl Shared {
    fn wake(&self) {
        let _ = unsafe { SetEvent(HANDLE(self.wake as *mut _)) };
    }
}

impl Monitor {
    pub fn start(bus: &'static Bus) -> Self {
        let wake = unsafe { CreateEventW(None, false, false, None) }.map_or(0, |h| h.0 as usize);
        let shared = Arc::new(Shared { wake, gain: AtomicU32::new(0), device: Mutex::default(), closing: AtomicBool::new(false) });
        let s = shared.clone();
        std::thread::spawn(move || unsafe {
            win::com();
            loop {
                WaitForSingleObject(HANDLE(s.wake as *mut _), INFINITE);
                if s.closing.load(Relaxed) {
                    let _ = CloseHandle(HANDLE(s.wake as *mut _));
                    return;
                }
                if f32::from_bits(s.gain.load(Relaxed)) > 0.0
                    && let Err(e) = session(bus, &s)
                {
                    log!("ses paneli: kulaklık: {}", e.message());
                    std::thread::sleep(Duration::from_millis(500));
                }
            }
        });
        Self { shared }
    }

    pub fn set(&self, gain: f32, device: &str) {
        self.shared.gain.store(gain.to_bits(), Relaxed);
        *self.shared.device.lock().unwrap() = device.into();
    }

    /// Yeni ses başlayınca çağrılacak uyandırıcı.
    pub fn waker(&self) -> impl Fn() + Send + 'static {
        let s = self.shared.clone();
        move || s.wake()
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        self.shared.closing.store(true, Relaxed);
        self.shared.wake();
    }
}

/// Takılı çıkışlar: (kimlik, ad).
pub fn outputs() -> Vec<(String, String)> {
    win::com();
    let list = || unsafe {
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let all = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        let text = |p: windows::core::PWSTR| {
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as *const _));
            s
        };
        let one = |i| {
            let d = all.Item(i)?;
            let name = d.OpenPropertyStore(STGM_READ)?.GetValue(&PKEY_Device_FriendlyName)?;
            windows::core::Result::Ok((text(d.GetId()?), text(PropVariantToStringAlloc(&name)?)))
        };
        windows::core::Result::Ok((0..all.GetCount()?).filter_map(|i| one(i).ok()).collect())
    };
    list().unwrap_or_default()
}

/// Seçilen aygıt; seçilmemişse ya da takılı değilse varsayılan.
unsafe fn output(wanted: &str) -> windows::core::Result<IMMDevice> {
    unsafe {
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let id = win::wide(wanted);
        match e.GetDevice(PCWSTR(id.as_ptr())) {
            Ok(d) if !wanted.is_empty() && d.GetState()? == DEVICE_STATE_ACTIVE => Ok(d),
            _ => e.GetDefaultAudioEndpoint(eRender, eConsole),
        }
    }
}

/// Çıkışa bir akış açar, uzun sessizliğe dek çalar.
unsafe fn session(bus: &Bus, s: &Shared) -> windows::core::Result<()> {
    unsafe {
        let wanted = s.device.lock().unwrap().clone();
        let client: IAudioClient = output(&wanted)?.Activate(CLSCTX_ALL, None)?;
        let mix = client.GetMixFormat()?;
        let rate = (*mix).nSamplesPerSec;
        CoTaskMemFree(Some(mix as *const _));
        // Kendi biçimimiz (stereo float); gerekirse ses motoru dönüştürür.
        let fmt = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_IEEE_FLOAT as u16,
            nChannels: 2,
            nSamplesPerSec: rate,
            nAvgBytesPerSec: rate * 8,
            nBlockAlign: 8,
            wBitsPerSample: 32,
            cbSize: 0,
        };
        let flags = AUDCLNT_STREAMFLAGS_EVENTCALLBACK
            | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
            | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 200_000, 0, &fmt, None)?;
        let event = CreateEventW(None, false, false, None)?;
        let result = (|| -> windows::core::Result<()> {
            client.SetEventHandle(event)?;
            let size = client.GetBufferSize()?;
            let render: IAudioRenderClient = client.GetService()?;
            let mut task = 0u32;
            let mmcss = AvSetMmThreadCharacteristicsW(w!("Pro Audio"), &mut task).ok();
            let mut mixer = Mixer::default();
            let mut quiet_since = Instant::now();
            client.Start()?;
            while quiet_since.elapsed() < IDLE_CLOSE && !s.closing.load(Relaxed) {
                if WaitForSingleObject(event, 200) != WAIT_OBJECT_0 {
                    continue;
                }
                let free = size - client.GetCurrentPadding()?;
                if free == 0 {
                    continue;
                }
                let data = render.GetBuffer(free)?;
                let buf = std::slice::from_raw_parts_mut(data as *mut f32, free as usize * 2);
                buf.fill(0.0);
                if mixer.mix(bus, buf, 2, rate as f32, f32::from_bits(s.gain.load(Relaxed))) {
                    quiet_since = Instant::now();
                }
                render.ReleaseBuffer(free, 0)?;
            }
            let _ = client.Stop();
            if let Some(h) = mmcss {
                let _ = AvRevertMmThreadCharacteristics(h);
            }
            Ok(())
        })();
        let _ = CloseHandle(event);
        result
    }
}
