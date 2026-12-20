//! `iAudio`: çalan sesin Shadertoy düzeninde tayfı (512 değer, −100…−30 dB → 0…255) ve dalga biçimi (128
//! değer, 128 = sessizlik). Yalnızca ekrandaki duvar kâğıdı müziği dinliyorsa çalışır.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use winloom_core::audio::{self, Loopback};
use winloom_core::log;

const N: usize = 1024;
const EVERY: Duration = Duration::from_millis(33);

pub struct Sound(Arc<AtomicBool>);

impl Sound {
    pub fn start(send: impl Fn(Value) + Send + 'static) -> Sound {
        let stop = Arc::new(AtomicBool::new(false));
        let s = stop.clone();
        std::thread::spawn(move || {
            while !s.load(Ordering::Relaxed) {
                if let Err(e) = listen(&s, &send) {
                    log!("duvar kâğıdı: ses dinlenemedi · {}", e.message());
                    std::thread::sleep(Duration::from_secs(3));
                }
            }
        });
        Sound(stop)
    }
}

impl Drop for Sound {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// Varsayılan çıkışı dinler; o değişince döner.
fn listen(stop: &AtomicBool, send: &impl Fn(Value)) -> windows::core::Result<()> {
    let en = audio::devices()?;
    let device = audio::default_output(&en)?;
    let id = audio::id_of(&device)?;
    let mut source = Loopback::device(&device)?;
    let window = audio::hann(N);
    let (mut buf, mut smooth) = (vec![0f32; N], vec![0f32; N / 2]);
    let (mut checked, mut heard, mut quiet) = (Instant::now(), Instant::now(), false);
    while !stop.load(Ordering::Relaxed) {
        std::thread::sleep(EVERY);
        if checked.elapsed() > Duration::from_secs(2) {
            checked = Instant::now();
            if audio::id_of(&audio::default_output(&en)?)? != id {
                return Ok(());
            }
        }
        // Hiçbir şey çalmıyorken paket gelmez: sessizlik sayılır.
        if source.read(&mut buf)? {
            heard = Instant::now();
        } else if heard.elapsed() > Duration::from_millis(100) {
            buf.resize(buf.len() + N / 2, 0.0);
        }
        buf.drain(..buf.len() - N);
        let mut re: Vec<f32> = buf.iter().zip(&window).map(|(a, w)| a * w).collect();
        let mut im = vec![0f32; N];
        audio::fft(&mut re, &mut im);
        let mut top = 0;
        let freq: Vec<u8> = smooth
            .iter_mut()
            .enumerate()
            .map(|(i, s)| {
                *s = *s * 0.8 + (re[i] * re[i] + im[i] * im[i]).sqrt() / N as f32 * 0.2;
                let v = ((20.0 * s.max(1e-9).log10() + 100.0) / 70.0 * 255.0).clamp(0.0, 255.0) as u8;
                top = top.max(v);
                v
            })
            .collect();
        // Sessizlik bir kez bildirilir, sonra susulur.
        if top > 0 || !quiet {
            let wave: Vec<u8> = buf.iter().step_by(N / 128).map(|v| (128.0 + v * 127.0).clamp(0.0, 255.0) as u8).collect();
            send(json!({ "freq": freq, "wave": wave }));
        }
        quiet = top == 0;
    }
    Ok(())
}
