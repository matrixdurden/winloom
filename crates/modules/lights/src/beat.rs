//! Akan seste davul vuruşları ve tempo.
//!
//! 2048 örneklik pencere 512'şer kayar (~11 ms); üç bantta (bas 30–150 Hz, orta 150–4000, tiz 6–16 kHz)
//! logaritmik genliğin artışı ölçülür (SuperFlux: iki kare öncesinin frekansta komşularıyla en
//! büyüğünden fark; sürekli notalar ve vokal titreşimi sayılmasın). Bandın son 3 saniyedeki ortalamasına
//! göre tepe yapan kare vuruştur; türü en baskın bant: bas → kick, orta → trampet, tiz → zil. Ses
//! düzeyinden bağımsızdır.
//!
//! Tempo: üç bandın toplamı son 6 saniyede kendisiyle kaydırılarak karşılaştırılır (otokorelasyon,
//! 60–200 BPM, 120 civarı tercih); faz, vuruşların en çok üst üste geldiği yer. Sonraki vuruş tahmin edilir.

use std::collections::VecDeque;

use winloom_core::audio::{fft, hann};

/// Pencere ve kayma (örnek).
pub const N: usize = 2048;
pub const HOP: usize = 512;
const BANDS: [(f32, f32); 3] = [(30.0, 150.0), (150.0, 4000.0), (6000.0, 16000.0)];
/// Bantların ölçeği bu kadar geriye bakar (sn).
const SCALE_S: f32 = 3.0;
/// Tempo bu kadar geriye bakar (sn) ve bu aralıkla yeniden hesaplanır.
const TEMPO_S: f32 = 6.0;
const TEMPO_EVERY_S: f32 = 0.5;
/// Aynı banttaki iki vuruş arası en az (sn) ve iki vuruş (her tür) arası en az.
const MIN_GAP: [f64; 3] = [0.10, 0.10, 0.07];
const HIT_GAP: f64 = 0.05;
/// Vuruş, akının tepe yaptığı karenin bitişinden bu kadar önce olmuştur (sn; ölçülen).
const ONSET_LAG: f64 = 0.017;
/// Ritmi kick ve trampet taşır, zil sık ve hafif.
const TEMPO_WEIGHT: [f32; 3] = [1.0, 0.6, 0.15];
/// Bu kadar süre vuruş yoksa (sn) şarkı durmuş sayılır.
const QUIET_S: f64 = 2.5;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Kick,
    Snare,
    Hat,
}

/// Bulunan davul vuruşu: türü, gücü (bandının ortalamasına oranı) ve anı (ses saatinde, sn).
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub kind: Kind,
    pub strength: f32,
    pub at: f64,
}

/// Akan sesten davul vuruşları ve tempo. Zaman, işlenen örneklerden sayılan ses saatidir (sn).
pub struct Detector {
    fr: f32,
    window: Vec<f32>,
    bins: [(usize, usize); 3],
    /// İki ve bir kare önceki logaritmik genlik.
    prev: [Vec<f32>; 2],
    /// Bantların akı geçmişi ve son karelerde ortalamaya oranı.
    flux: [VecDeque<f32>; 3],
    norm: [VecDeque<f32>; 3],
    last_band: [f64; 3],
    last_hit: f64,
    /// Tempo için üç bandın toplamı.
    env: VecDeque<f32>,
    frames: u64,
    /// Vuruş aralığı (kare) ve sonraki vuruşun ses saati.
    period: Option<f32>,
    next_beat: Option<f64>,
    /// `next_beat`'in sıra numarası (bas vuruşunun tek mi çift mi olduğu öğrenilir).
    beat_no: u64,
    re: Vec<f32>,
    im: Vec<f32>,
}

impl Detector {
    pub fn new(rate: f32) -> Self {
        let window = hann(N);
        let bin = |f: f32| ((f * N as f32 / rate).ceil() as usize).min(N / 2);
        let bins = BANDS.map(|(lo, hi)| (bin(lo), bin(hi).max(bin(lo) + 1)));
        Detector {
            fr: rate / HOP as f32,
            window,
            bins,
            prev: [Vec::new(), Vec::new()],
            flux: Default::default(),
            norm: Default::default(),
            last_band: [f64::MIN; 3],
            last_hit: f64::MIN,
            env: VecDeque::new(),
            frames: 0,
            period: None,
            next_beat: None,
            beat_no: 0,
            re: vec![0.0; N],
            im: vec![0.0; N],
        }
    }

    pub fn bpm(&self) -> f32 {
        self.period.map_or(0.0, |p| 60.0 * self.fr / p)
    }

    /// Şarkı çalıyor mu (son birkaç saniyede vuruş oldu mu).
    pub fn playing(&self, now: f64) -> bool {
        now - self.last_hit < QUIET_S
    }

    /// Sonraki ritim vuruşu (ses saati).
    pub fn next_beat(&self) -> Option<f64> {
        self.next_beat
    }

    /// Tahmin edilen vuruş geçildi: sıradakine.
    pub fn advance_beat(&mut self) {
        if let (Some(b), Some(p)) = (self.next_beat.as_mut(), self.period) {
            *b += (p / self.fr) as f64;
            self.beat_no += 1;
        }
    }

    /// Sıradaki ritim vuruşunun sıra numarası.
    pub fn beat_no(&self) -> u64 {
        self.beat_no
    }

    /// `at` ızgaranın bir vuruşundaysa o vuruşun sıra numarası.
    pub fn on_beat(&self, at: f64) -> Option<u64> {
        let (b, p) = (self.next_beat?, (self.period? / self.fr) as f64);
        let k = ((at - b) / p).round();
        ((at - b - k * p).abs() < 0.06).then(|| (self.beat_no as i64 + k as i64).max(0) as u64)
    }

    /// `at` vuruş ızgarasının 16'lık bir yerine yakın mı (tempo yoksa her yer yakın).
    pub fn on_grid(&self, at: f64) -> bool {
        self.near(at, 4.0, 0.045).unwrap_or(true)
    }

    /// `at`, vuruşun `div`'de birlik bölümlerinden birine `tol` saniye yakın mı.
    fn near(&self, at: f64, div: f32, tol: f64) -> Option<bool> {
        let (b, p) = (self.next_beat?, self.period?);
        let step = (p / self.fr / div) as f64;
        let off = (at - b).rem_euclid(step);
        Some(off.min(step - off) < tol)
    }

    /// Yeni pencere (`x`, `N` örnek; son örneği `now` anında). Bir kare önce vuruş varsa onu
    /// döndürür; `threshold`: vuruş sayılması için gereken en az güç.
    pub fn frame(&mut self, x: &[f32], now: f64, threshold: f32) -> Option<Hit> {
        for ((re, &x), &w) in self.re.iter_mut().zip(&x[..N]).zip(&self.window) {
            *re = x * w;
        }
        self.im.fill(0.0);
        fft(&mut self.re, &mut self.im);
        let scale = 1000.0 / (N as f32 / 2.0);
        let level: Vec<f32> = (0..=N / 2).map(|k| (1.0 + scale * (self.re[k] * self.re[k] + self.im[k] * self.im[k]).sqrt()).ln()).collect();
        if self.prev[0].is_empty() {
            self.prev = [level.clone(), level];
            return None;
        }
        let old = &self.prev[0];
        let keep = (self.fr * SCALE_S) as usize;
        let mut env = 0.0;
        for (b, &(lo, hi)) in self.bins.iter().enumerate() {
            let mut sum = 0.0;
            for k in lo..hi {
                let near = old[k].max(old[k.saturating_sub(1)]).max(old[(k + 1).min(N / 2)]);
                sum += (level[k] - near).max(0.0);
            }
            let f = sum / (hi - lo) as f32;
            let h = &mut self.flux[b];
            h.push_back(f);
            if h.len() > keep {
                h.pop_front();
            }
            let mean = h.iter().sum::<f32>() / h.len() as f32 + 1e-6;
            let n = &mut self.norm[b];
            n.push_back(f / mean);
            if n.len() > 3 {
                n.pop_front();
            }
            env += f / mean * TEMPO_WEIGHT[b];
        }
        self.prev = [std::mem::take(&mut self.prev[1]), level];
        self.env.push_back(env);
        if self.env.len() > (self.fr * TEMPO_S) as usize {
            self.env.pop_front();
        }
        self.frames += 1;
        if self.frames.is_multiple_of((self.fr * TEMPO_EVERY_S) as u64) {
            self.tempo(now - ONSET_LAG);
        }
        self.pick(now - 1.0 / self.fr as f64 - ONSET_LAG, threshold)
    }

    /// Bir kare önceki tepe: hangi bantlarda vuruş var, en baskını hangisi.
    fn pick(&mut self, at: f64, threshold: f32) -> Option<Hit> {
        let mut any = false;
        let mut strength = [0f32; 3];
        for b in 0..3 {
            let h = &self.flux[b];
            let len = h.len();
            if len < 14 {
                return None;
            }
            let v = h[len - 2];
            let before = h.range(len - 6..len - 2).fold(0f32, |a, &x| a.max(x));
            let avg = h.range(len - 14..len - 2).sum::<f32>() / 12.0;
            let mean = h.iter().sum::<f32>() / len as f32;
            // Güç: tepe karesi ve komşularının en büyüğü (bantlar bir kare kayabilir).
            strength[b] = self.norm[b].iter().fold(0f32, |a, &x| a.max(x));
            if v >= before && v > h[len - 1] && v > avg + 2.0 * mean && at - self.last_band[b] > MIN_GAP[b] {
                self.last_band[b] = at;
                any = true;
            }
        }
        if !any {
            return None;
        }
        let (b, s) = strength.iter().copied().enumerate().fold((0, 0f32), |a, (i, s)| if s > a.1 { (i, s) } else { a });
        if s < threshold || at - self.last_hit < HIT_GAP {
            return None;
        }
        self.last_hit = at;
        Some(Hit { kind: [Kind::Kick, Kind::Snare, Kind::Hat][b], strength: s, at })
    }

    /// Tempo ve faz: otokorelasyonun en iyi aralığı (120 BPM civarı tercih), o aralıkta
    /// vuruşların en çok üst üste geldiği faz. Tahmin yumuşakça düzeltilir.
    fn tempo(&mut self, now: f64) {
        let n = self.env.len();
        if n < (self.fr * 4.0) as usize {
            return;
        }
        let mean = self.env.iter().sum::<f32>() / n as f32;
        let e: Vec<f32> = self.env.iter().map(|v| v - mean).collect();
        let (lo, hi) = ((self.fr * 60.0 / 200.0) as usize, (self.fr * 60.0 / 60.0) as usize);
        let r: Vec<f32> = (lo..=hi).map(|l| e[..n - l].iter().zip(&e[l..]).map(|(a, b)| a * b).sum::<f32>() / (n - l) as f32).collect();
        let fr = self.fr;
        let score = |i: usize| {
            let bpm = 60.0 * fr / (lo + i) as f32;
            r[i] * (-0.5 * (bpm / 120.0).log2().powi(2)).exp()
        };
        let Some(k) = (0..r.len()).max_by(|&a, &b| score(a).total_cmp(&score(b))) else { return };
        if r[k] <= 0.0 {
            return;
        }
        let mut lag = (lo + k) as f32;
        if k > 0 && k + 1 < r.len() {
            let (a, b, c) = (r[k - 1], r[k], r[k + 1]);
            let den = a - 2.0 * b + c;
            if den != 0.0 {
                lag += 0.5 * (a - c) / den;
            }
        }
        // Faz: son 4 saniyede her aralıkta bir kare toplanır; en büyük toplamın kayması.
        let count = (self.fr * 4.0 / lag) as usize;
        let best = (0..lag.ceil() as usize)
            .map(|ph| {
                let s: f32 = (0..count)
                    .filter_map(|j| {
                        let t = n as f32 - 1.0 - ph as f32 - j as f32 * lag;
                        (t >= 0.0).then(|| e[t.round() as usize])
                    })
                    .sum();
                (ph, s)
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(0, |b| b.0);
        let per = (lag / self.fr) as f64;
        let mut cand = now - best as f64 / self.fr as f64 + per;
        while cand < now {
            cand += per;
        }
        match (self.period, self.next_beat) {
            (Some(p), Some(next)) if (lag - p).abs() / p <= 0.08 => {
                let p = 0.8 * p + 0.2 * lag;
                self.period = Some(p);
                let per = (p / self.fr) as f64;
                let err = (cand - next + per / 2.0).rem_euclid(per) - per / 2.0;
                self.next_beat = Some(next + 0.5 * err);
            }
            _ => {
                self.period = Some(lag);
                self.next_beat = Some(cand);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    /// Bir sesi baştan sona bulucudan geçirir: (vuruşlar, ızgara vuruşları, son BPM).
    fn run(rate: f32, x: &[f32], threshold: f32) -> (Vec<Hit>, Vec<f64>, f32) {
        let mut det = Detector::new(rate);
        let (mut hits, mut beats) = (Vec::new(), Vec::new());
        let mut i = 0;
        while i + N <= x.len() {
            let now = (i + N) as f64 / rate as f64;
            if let Some(h) = det.frame(&x[i..i + N], now, threshold) {
                hits.push(h);
            }
            while let Some(b) = det.next_beat().filter(|b| *b <= now) {
                beats.push(b);
                det.advance_beat();
            }
            i += HOP;
        }
        (hits, beats, det.bpm())
    }

    /// Yapay davul: 120 BPM'de her vuruşta kick (80 Hz, kısa), aralarında zil (gürültü, tiz).
    /// Kick'ler ve ziller doğru türde bulunur, tempo ~120 çıkar, ızgara kick'lerin üstündedir.
    #[test]
    fn davul_ve_tempo() {
        let rate = 48_000.0;
        let beat = 0.5;
        let mut seed = 1u32;
        let mut noise = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0
        };
        let len = (20.0 * rate) as usize;
        let x: Vec<f32> = (0..len)
            .map(|i| {
                let t = i as f32 / rate;
                let since = t % beat;
                let kick = if since < 0.12 { (2.0 * PI * 80.0 * since).sin() * (-since * 30.0).exp() * 0.8 } else { 0.0 };
                let hs = (t + beat / 2.0) % beat;
                let n = noise();
                let hat = if hs < 0.03 { n * (-hs * 150.0).exp() * 0.3 } else { 0.0 };
                kick + hat + 0.002 * n
            })
            .collect();
        let (hits, beats, bpm) = run(rate, &x, 3.0);
        let late = |h: &&Hit| h.at > 5.0;
        let kicks: Vec<_> = hits.iter().filter(late).filter(|h| h.kind == Kind::Kick).collect();
        let hats: Vec<_> = hits.iter().filter(late).filter(|h| h.kind == Kind::Hat).collect();
        assert!((bpm - 120.0).abs() < 4.0, "{bpm} BPM");
        // 5..20 sn: 30 kick, 30 zil.
        assert!(kicks.len() >= 27 && kicks.len() <= 31, "{} kick", kicks.len());
        assert!(hats.len() >= 24, "{} zil", hats.len());
        for k in &kicks {
            let off = k.at % 0.5;
            assert!(off.min(0.5 - off) < 0.04, "kick vuruştan uzak: {}", k.at);
        }
        let on = beats.iter().filter(|b| **b > 8.0).filter(|b| {
            let off = *b % 0.5;
            off.min(0.5 - off) < 0.05
        });
        let total = beats.iter().filter(|b| **b > 8.0).count();
        assert!(total > 0 && on.count() * 10 >= total * 9, "ızgara kick'lere oturmuyor");
    }
}
