//! Bilgisayarda çalan sesi dinlemek (WASAPI loopback): bir çıkış aygıtının ya da tek bir uygulamanın sesi,
//! kanalların ortalaması olarak. Işıklar ve duvar kâğıdı müziğe bununla tepki verir.

use std::f32::consts::PI;
use std::sync::mpsc;
use std::time::Duration;

use windows::Win32::Foundation::{CloseHandle, E_FAIL, HANDLE};
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::KernelStreaming::WAVE_FORMAT_EXTENSIBLE;
use windows::Win32::Media::Multimedia::{KSDATAFORMAT_SUBTYPE_IEEE_FLOAT, WAVE_FORMAT_IEEE_FLOAT};
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0};
use windows::Win32::System::Com::{BLOB, CLSCTX_ALL, CoCreateInstance, CoTaskMemFree, IAgileObject, IAgileObject_Impl};
use windows::Win32::System::Threading::CreateEventW;
use windows::Win32::System::Variant::VT_BLOB;
use windows::core::{Error, HRESULT, Interface, Ref, Result, implement};

/// Uygulama dinlerken istenen biçim: 48 kHz, 16 bit, stereo (Windows dönüştürür).
const APP_RATE: u32 = 48_000;
const APP_CHANNELS: u16 = 2;

pub fn devices() -> Result<IMMDeviceEnumerator> {
    crate::win::com();
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
}

pub fn id_of(d: &IMMDevice) -> Result<String> {
    unsafe {
        let p = d.GetId()?;
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0.cast()));
        Ok(s)
    }
}

pub fn default_output(en: &IMMDeviceEnumerator) -> Result<IMMDevice> {
    unsafe { en.GetDefaultAudioEndpoint(eRender, eConsole) }
}

/// Etkin bütün çıkış aygıtları.
pub fn outputs(en: &IMMDeviceEnumerator) -> Result<Vec<IMMDevice>> {
    unsafe {
        let list = en.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        (0..list.GetCount()?).map(|i| list.Item(i)).collect()
    }
}

struct Event(HANDLE);

impl Drop for Event {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

pub struct Loopback {
    client: IAudioClient,
    capture: IAudioCaptureClient,
    channels: usize,
    float: bool,
    pub rate: f32,
    _event: Option<Event>,
}

impl Loopback {
    pub fn device(d: &IMMDevice) -> Result<Loopback> {
        unsafe {
            let client: IAudioClient = d.Activate(CLSCTX_ALL, None)?;
            let format = client.GetMixFormat()?;
            let fmt = *format;
            let (bits, tag) = (fmt.wBitsPerSample, fmt.wFormatTag as u32);
            // Paylaşımlı karışım neredeyse her zaman 32 bit kayan noktadır; 16 bit tamsayı da okunur.
            let float = bits == 32
                && (tag == WAVE_FORMAT_IEEE_FLOAT
                    || tag == WAVE_FORMAT_EXTENSIBLE
                        && std::ptr::addr_of!((*format.cast::<WAVEFORMATEXTENSIBLE>()).SubFormat).read_unaligned() == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT);
            let init = client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 200_000, 0, format, None);
            CoTaskMemFree(Some(format.cast()));
            init?;
            if !float && bits != 16 {
                return Err(Error::new(E_FAIL, format!("{bits} bit")));
            }
            Loopback::begin(client, fmt.nChannels.max(1) as usize, float, fmt.nSamplesPerSec as f32, None)
        }
    }

    /// Yalnızca bu sürecin ve alt süreçlerinin sesi (Windows 10 2004 ve sonrası).
    pub fn process(pid: u32) -> Result<Loopback> {
        unsafe {
            let mut params = AUDIOCLIENT_ACTIVATION_PARAMS {
                ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
                Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
                    ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                        TargetProcessId: pid,
                        ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
                    },
                },
            };
            // Blob `params`'ın belleğini gösterir: PROPVARIANT onu bırakmaya kalkmasın.
            let prop = std::mem::ManuallyDrop::new(PROPVARIANT {
                Anonymous: PROPVARIANT_0 {
                    Anonymous: std::mem::ManuallyDrop::new(PROPVARIANT_0_0 {
                        vt: VT_BLOB,
                        wReserved1: 0,
                        wReserved2: 0,
                        wReserved3: 0,
                        Anonymous: PROPVARIANT_0_0_0 {
                            blob: BLOB { cbSize: size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32, pBlobData: (&raw mut params).cast() },
                        },
                    }),
                },
            });
            let (tx, rx) = mpsc::channel();
            let done: IActivateAudioInterfaceCompletionHandler = Done(tx).into();
            let op = ActivateAudioInterfaceAsync(VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, &IAudioClient::IID, Some(&*prop as *const PROPVARIANT), &done)?;
            rx.recv_timeout(Duration::from_secs(5)).map_err(|_| Error::new(E_FAIL, "zaman aşımı"))?;
            let (mut hr, mut unk) = (HRESULT(0), None);
            op.GetActivateResult(&mut hr, &mut unk)?;
            hr.ok()?;
            let client: IAudioClient = unk.ok_or_else(Error::empty)?.cast()?;
            let block = APP_CHANNELS * 2;
            let fmt = WAVEFORMATEX {
                wFormatTag: WAVE_FORMAT_PCM as u16,
                nChannels: APP_CHANNELS,
                nSamplesPerSec: APP_RATE,
                nAvgBytesPerSec: APP_RATE * block as u32,
                nBlockAlign: block,
                wBitsPerSample: 16,
                cbSize: 0,
            };
            // Bu yakalama olay tutamacı olmadan başlamıyor; olay beklenmez, paketler yine yoklanır.
            let flags = AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_EVENTCALLBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM;
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 200_000, 0, &fmt, None)?;
            let event = Event(CreateEventW(None, false, false, None)?);
            client.SetEventHandle(event.0)?;
            Loopback::begin(client, APP_CHANNELS as usize, false, APP_RATE as f32, Some(event))
        }
    }

    unsafe fn begin(client: IAudioClient, channels: usize, float: bool, rate: f32, event: Option<Event>) -> Result<Loopback> {
        unsafe {
            let capture = client.GetService()?;
            client.Start()?;
            Ok(Loopback { client, capture, channels, float, rate, _event: event })
        }
    }

    /// Bekleyen örnekleri ekler; paket geldiyse `true`. Hiçbir şey çalmıyorken Windows paket göndermez.
    pub fn read(&mut self, out: &mut Vec<f32>) -> Result<bool> {
        let mut got = false;
        unsafe {
            while self.capture.GetNextPacketSize()? > 0 {
                let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0u32, 0u32);
                self.capture.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
                let (n, ch) = (frames as usize, self.channels);
                if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 {
                    out.resize(out.len() + n, 0.0);
                } else if self.float {
                    let s = std::slice::from_raw_parts(data as *const f32, n * ch);
                    out.extend(s.chunks_exact(ch).map(|f| f.iter().sum::<f32>() / ch as f32));
                } else {
                    let s = std::slice::from_raw_parts(data as *const i16, n * ch);
                    out.extend(s.chunks_exact(ch).map(|f| f.iter().map(|v| *v as f32 / 32768.0).sum::<f32>() / ch as f32));
                }
                self.capture.ReleaseBuffer(frames)?;
                got = true;
            }
        }
        Ok(got)
    }
}

impl Drop for Loopback {
    fn drop(&mut self) {
        let _ = unsafe { self.client.Stop() };
    }
}

/// Etkinleştirme bitince haber verir (Windows başka iş parçacığından çağırır).
#[implement(IActivateAudioInterfaceCompletionHandler, IAgileObject)]
struct Done(mpsc::Sender<()>);

impl IActivateAudioInterfaceCompletionHandler_Impl for Done_Impl {
    fn ActivateCompleted(&self, _: Ref<IActivateAudioInterfaceAsyncOperation>) -> Result<()> {
        let _ = self.0.send(());
        Ok(())
    }
}

impl IAgileObject_Impl for Done_Impl {}

/// Yerinde radix-2 FFT; uzunluk 2'nin kuvveti olmalı.
pub fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let (wi, wr) = (-2.0 * PI / len as f32).sin_cos();
        for start in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0f32, 0.0f32);
            for a in start..start + len / 2 {
                let b = a + len / 2;
                let (tr, ti) = (re[b] * cr - im[b] * ci, re[b] * ci + im[b] * cr);
                (re[b], im[b]) = (re[a] - tr, im[a] - ti);
                re[a] += tr;
                im[a] += ti;
                (cr, ci) = (cr * wr - ci * wi, cr * wi + ci * wr);
            }
        }
        len <<= 1;
    }
}

pub fn hann(n: usize) -> Vec<f32> {
    (0..n).map(|i| 0.5 - 0.5 * (2.0 * PI * i as f32 / n as f32).cos()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fft_tek_ton() {
        let mut re: Vec<f32> = (0..256).map(|i| (2.0 * PI * 16.0 * i as f32 / 256.0).cos()).collect();
        let mut im = vec![0.0; 256];
        fft(&mut re, &mut im);
        let peak = (0..128).max_by(|a, b| (re[*a].hypot(im[*a])).total_cmp(&re[*b].hypot(im[*b]))).unwrap();
        assert_eq!(peak, 16);
        assert!((re[16] - 128.0).abs() < 0.1 && re[20].abs() < 0.1);
    }
}
