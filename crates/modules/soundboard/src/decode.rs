//! Ses dosyasını Windows'un kendi çözücüsüyle (Media Foundation) stereo f32'ye açar.
//! mp3, wav, m4a/aac, wma, flac: ek kütüphane yok. Örnekleme hızı olduğu gibi kalır;
//! hız dönüşümünü her okur kendi cihazına göre yapar.

use std::path::Path;

use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::StructuredStorage::PropVariantToUInt64;
use windows::core::PCWSTR;

use winloom_core::{log, t, win};

pub type Res<T> = Result<T, String>;

pub const EXTENSIONS: &[&str] = &["mp3", "wav", "m4a", "aac", "wma", "flac"];

const STREAM: u32 = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;

pub struct Decoder {
    reader: IMFSourceReader,
    pub rate: u32,
    channels: usize,
    /// Saniye; bilinmiyorsa 0.
    pub duration: f64,
    buf: Vec<[f32; 2]>,
    pos: usize,
    eof: bool,
}

/// COM ve Media Foundation: çözecek her iş parçacığında bir kez.
pub fn startup() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    win::com();
    ONCE.call_once(|| {
        if let Err(e) = unsafe { MFStartup(MF_VERSION, MFSTARTUP_LITE) } {
            log!("ses paneli: Media Foundation başlatılamadı: {}", e.message());
        }
    });
}

impl Decoder {
    pub fn open(path: &Path) -> Res<Self> {
        let name = || path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        Self::reader(path).map_err(|e| {
            log!("ses paneli: {}: {}", path.display(), e.message());
            format!("{}: {}", t!("this file could not be opened as a sound", "bu dosya ses olarak açılamadı"), name())
        })
    }

    fn reader(path: &Path) -> windows::core::Result<Self> {
        unsafe {
            let url = win::wide(path);
            let reader = MFCreateSourceReaderFromURL(PCWSTR(url.as_ptr()), None)?;
            reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
            reader.SetStreamSelection(STREAM, true)?;
            let want = MFCreateMediaType()?;
            want.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
            want.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_Float)?;
            reader.SetCurrentMediaType(STREAM, None, &want)?;
            let got = reader.GetCurrentMediaType(STREAM)?;
            let rate = got.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)?;
            let channels = got.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS)? as usize;
            if rate == 0 || channels == 0 {
                return Err(windows::core::Error::from(MF_E_INVALIDMEDIATYPE));
            }
            let duration = reader
                .GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION)
                .ok()
                .and_then(|v| PropVariantToUInt64(&v).ok())
                .map_or(0.0, |t| t as f64 / 1e7);
            Ok(Self { reader, rate, channels, duration, buf: Vec::new(), pos: 0, eof: false })
        }
    }

    /// En fazla `max` kare. Dosya bitince boş döner.
    pub fn read(&mut self, max: usize) -> &[[f32; 2]] {
        while self.pos >= self.buf.len() && !self.eof {
            if let Err(e) = self.refill() {
                log!("ses paneli: çözme hatası: {e}");
                self.eof = true;
            }
        }
        let n = max.min(self.buf.len() - self.pos);
        self.pos += n;
        &self.buf[self.pos - n..self.pos]
    }

    fn refill(&mut self) -> windows::core::Result<()> {
        self.buf.clear();
        self.pos = 0;
        unsafe {
            let mut flags = 0u32;
            let mut sample = None;
            self.reader.ReadSample(STREAM, 0, None, Some(&mut flags), None, Some(&mut sample))?;
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                self.eof = true;
            }
            let Some(sample) = sample else { return Ok(()) };
            let buffer = sample.ConvertToContiguousBuffer()?;
            let (mut data, mut len) = (std::ptr::null_mut(), 0u32);
            buffer.Lock(&mut data, None, Some(&mut len))?;
            let samples = std::slice::from_raw_parts(data as *const f32, len as usize / 4);
            let ch = self.channels;
            self.buf.extend(samples.chunks_exact(ch).map(|f| if ch == 1 { [f[0], f[0]] } else { [f[0], f[1]] }));
            buffer.Unlock()?;
        }
        Ok(())
    }
}

/// Dosyanın bütünü hakkında bir kez çıkarılan bilgi.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Shape {
    /// Saniye.
    pub duration: f32,
    /// Sesi ortak bir yüksekliğe getiren çarpan.
    pub even: f32,
    /// Dalga çizimi: eşit aralıklı tepe değerleri, 0–1.
    pub peaks: Vec<f32>,
}

const POINTS: usize = 400;
/// Eşitlenen yükseklik (RMS) ve sessizlik sayılan sınır.
const LOUD: f32 = 0.14;
const QUIET: f32 = 0.003;

pub fn shape(path: &Path) -> Res<Shape> {
    startup();
    let mut d = Decoder::open(path)?;
    // 2 ms’lik dilimler: (tepe, kare toplamı).
    let slice = (d.rate / 500).max(1) as usize;
    let mut slices: Vec<(f32, f32)> = Vec::new();
    let mut frames = 0usize;
    loop {
        let chunk = d.read(4096);
        if chunk.is_empty() {
            break;
        }
        for f in chunk {
            if frames % slice == 0 {
                slices.push((0.0, 0.0));
            }
            let (peak, sum) = slices.last_mut().unwrap();
            *peak = peak.max(f[0].abs()).max(f[1].abs());
            *sum += (f[0] * f[0] + f[1] * f[1]) / 2.0;
            frames += 1;
        }
    }
    Ok(Shape { duration: frames as f32 / d.rate as f32, even: even(&slices, slice), peaks: peaks(&slices) })
}

fn even(slices: &[(f32, f32)], len: usize) -> f32 {
    let top = slices.iter().fold(0.0f32, |m, s| m.max(s.0));
    // Baştaki ve aradaki sessizlik ortalamayı düşürmesin.
    let heard: Vec<f32> = slices.iter().filter(|s| s.0 > QUIET.max(top * 0.05)).map(|s| s.1 / len as f32).collect();
    if heard.is_empty() {
        return 1.0;
    }
    let rms = (heard.iter().sum::<f32>() / heard.len() as f32).sqrt();
    // Tepe kırpılmadan yükseltilebildiği kadar.
    (LOUD / rms.max(1e-4)).min(1.0 / top.max(1e-4)).clamp(0.1, 4.0)
}

fn peaks(slices: &[(f32, f32)]) -> Vec<f32> {
    let n = POINTS.min(slices.len());
    (0..n)
        .map(|i| slices[i * slices.len() / n..((i + 1) * slices.len() / n).max(i * slices.len() / n + 1)].iter().fold(0.0f32, |m, s| m.max(s.0)).min(1.0))
        .map(|v| (v * 1000.0).round() / 1000.0)
        .collect()
}
