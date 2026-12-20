//! Çalma iş parçacığı: dosyaları çözer, `bus` yuvalarını gerçek zamanın biraz önünde doldurur.
//! Çalan bir şey yokken komut bekler, hiç uyanmaz.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::bus::{Bus, LEAD, VOICES, Voice};
use crate::decode::{self, Decoder, Res};

/// Çalan sese yeniden basınca.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Again {
    #[default]
    Stop,
    Restart,
    /// Üst üste bir daha çalar.
    Overlap,
}

/// Çalınacak ses: dosya ve nasıl çalınacağı.
#[derive(Clone, Debug)]
pub struct Play {
    pub id: u64,
    pub path: PathBuf,
    pub gain: f32,
    /// Saniye; `end` 0 ise dosyanın sonu.
    pub start: f64,
    pub end: f64,
    pub looped: bool,
}

enum Cmd {
    Play { play: Play, again: Again, cut: bool },
    Stop(Option<u64>),
}

#[derive(Clone, Copy, Debug)]
pub struct Playing {
    pub id: u64,
    pub started: Instant,
    /// Bir turun uzunluğu, saniye; bilinmiyorsa 0.
    pub length: f64,
}

pub struct Player {
    tx: Mutex<Sender<Cmd>>,
    playing: Arc<Mutex<Vec<Playing>>>,
}

impl Player {
    /// `changed`: çalanlar değişince ya da bir ses açılamayınca (hata). `started`: yeni ses başlayınca.
    pub fn start(bus: &'static Bus, changed: impl Fn(Option<String>) + Send + 'static, started: impl Fn() + Send + 'static) -> Self {
        let (tx, rx) = channel();
        let playing = Arc::new(Mutex::new(Vec::new()));
        let list = playing.clone();
        std::thread::spawn(move || {
            decode::startup();
            run(bus, rx, &list, changed, started);
        });
        Self { tx: Mutex::new(tx), playing }
    }

    /// `cut`: önce çalan öbür sesler susar.
    pub fn play(&self, play: Play, again: Again, cut: bool) {
        let _ = self.tx.lock().unwrap().send(Cmd::Play { play, again, cut });
    }

    /// Tek sesi ya da hepsini durdurur.
    pub fn stop(&self, id: Option<u64>) {
        let _ = self.tx.lock().unwrap().send(Cmd::Stop(id));
    }

    pub fn playing(&self) -> Vec<Playing> {
        self.playing.lock().unwrap().clone()
    }
}

/// Dosyanın çalınacak parçası: kırpma, düzey ve tekrar burada uygulanır.
struct Source {
    dec: Decoder,
    play: Play,
    /// Dosyadaki yer ve parçanın sınırları (kare).
    at: u64,
    first: u64,
    last: u64,
    /// Kırpılan uçta tık sesi olmasın diye yumuşatılan kare sayısı.
    soft: u64,
}

impl Source {
    fn open(play: Play) -> Res<Source> {
        let dec = Decoder::open(&play.path)?;
        let rate = dec.rate as f64;
        let first = (play.start.max(0.0) * rate) as u64;
        let last = if play.end > 0.0 { ((play.end * rate) as u64).max(first + 1) } else { u64::MAX };
        let mut s = Source { soft: (dec.rate as u64 / 200).max(1), dec, play, at: 0, first, last };
        s.skip();
        Ok(s)
    }

    /// Parçanın başına gelir. Çözerek: dosyanın içinde atlamak mp3'te tam yerine gitmez.
    fn skip(&mut self) {
        while self.at < self.first {
            let n = self.dec.read((self.first - self.at).min(1 << 16) as usize).len();
            if n == 0 {
                return;
            }
            self.at += n as u64;
        }
    }

    fn length(&self) -> f64 {
        let end = if self.last == u64::MAX { self.dec.duration } else { self.last as f64 / self.dec.rate as f64 };
        (end - self.first as f64 / self.dec.rate as f64).max(0.0)
    }

    /// Kırpılan uçlara yaklaşınca 1'den 0'a iner.
    fn edge(&self, i: u64) -> f32 {
        let left = if self.first > 0 { i.saturating_sub(self.first) } else { self.soft };
        let right = if self.last < u64::MAX { self.last - i } else { self.soft };
        left.min(right).min(self.soft) as f32 / self.soft as f32
    }

    /// En çok `max` kare; parça bitince boş.
    fn read(&mut self, max: usize) -> Vec<[f32; 2]> {
        let chunk = self.part(max);
        // Tekrar: dosya baştan açılır. Boş parça sonsuza dek dönmesin.
        if chunk.is_empty()
            && self.play.looped
            && self.at > self.first
            && let Ok(dec) = Decoder::open(&self.play.path)
        {
            (self.dec, self.at) = (dec, 0);
            self.skip();
            return self.part(max);
        }
        chunk
    }

    fn part(&mut self, max: usize) -> Vec<[f32; 2]> {
        let left = self.last.saturating_sub(self.at).min(max as u64) as usize;
        let mut out = self.dec.read(left).to_vec();
        for f in &mut out {
            let g = self.play.gain * self.edge(self.at);
            *f = f.map(|v| v * g);
            self.at += 1;
        }
        out
    }
}

struct Active {
    source: Source,
    started: Instant,
    length: f64,
    /// Parça bitti: bütün okurlar sonuna varınca (bu an) yuva boşalır.
    done: Option<Instant>,
}

impl Active {
    fn finish(&mut self, v: &Voice) {
        self.length = v.written() as f64 / self.source.dec.rate as f64;
        self.done = Some(self.started + Duration::from_secs_f64(self.length + 0.25));
    }
}

/// Yuvayı `until` saniyelik ses birikene dek doldurur. Parça biterse `true`.
fn fill(v: &Voice, s: &mut Source, until: f64) -> bool {
    let target = (until * s.dec.rate as f64) as u64;
    while v.written() < target {
        let chunk = s.read((target - v.written()).min(4096) as usize);
        if chunk.is_empty() {
            v.finish();
            return true;
        }
        v.push(&chunk);
    }
    false
}

type Slots = [Option<Active>; VOICES];

/// Uyan sesleri durdurur; durdurduğu olduysa `true`.
fn silence(bus: &Bus, slots: &mut Slots, which: impl Fn(&Active) -> bool) -> bool {
    let mut any = false;
    for (slot, v) in slots.iter_mut().zip(&bus.voices) {
        if slot.take_if(|a| which(a)).is_some() {
            v.stop();
            any = true;
        }
    }
    any
}

fn begin(bus: &Bus, slots: &mut Slots, play: Play) -> Res<()> {
    let mut source = Source::open(play)?;
    // Boş yuva yoksa en eskisi susar.
    let i = slots.iter().position(Option::is_none).unwrap_or_else(|| {
        let age = |i: &usize| slots[*i].as_ref().map(|a| a.started);
        (0..VOICES).min_by_key(age).unwrap_or(0)
    });
    let v = &bus.voices[i];
    v.begin(source.dec.rate);
    let ended = fill(v, &mut source, LEAD);
    v.publish();
    let mut a = Active { length: source.length(), source, started: Instant::now(), done: None };
    if ended {
        a.finish(v);
    }
    slots[i] = Some(a);
    Ok(())
}

fn run(bus: &Bus, rx: Receiver<Cmd>, list: &Mutex<Vec<Playing>>, changed: impl Fn(Option<String>), started: impl Fn()) {
    let mut slots: Slots = Default::default();
    loop {
        let busy = slots.iter().any(Option::is_some);
        let first = if busy { rx.recv_timeout(Duration::from_millis(20)) } else { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) };
        if matches!(first, Err(RecvTimeoutError::Disconnected)) {
            silence(bus, &mut slots, |_| true);
            return;
        }
        let (mut dirty, mut error) = (false, None);
        for cmd in first.ok().into_iter().chain(rx.try_iter()) {
            dirty = true;
            match cmd {
                Cmd::Stop(id) => {
                    silence(bus, &mut slots, |a| id.is_none_or(|id| a.source.play.id == id));
                }
                Cmd::Play { play, again, cut } => {
                    let id = play.id;
                    let was = again != Again::Overlap && silence(bus, &mut slots, |a| a.source.play.id == id);
                    if was && again == Again::Stop {
                        continue;
                    }
                    if cut {
                        silence(bus, &mut slots, |_| true);
                    }
                    match begin(bus, &mut slots, play) {
                        Ok(()) => started(),
                        Err(e) => error = Some(e),
                    }
                }
            }
        }

        for (slot, v) in slots.iter_mut().zip(&bus.voices) {
            let Some(a) = slot else { continue };
            match a.done {
                Some(t) if Instant::now() >= t => {
                    v.stop();
                    *slot = None;
                    dirty = true;
                }
                Some(_) => {}
                None if fill(v, &mut a.source, a.started.elapsed().as_secs_f64() + LEAD) => {
                    a.finish(v);
                    dirty = true;
                }
                None => {}
            }
        }

        if dirty {
            *list.lock().unwrap() = slots.iter().flatten().map(|a| Playing { id: a.source.play.id, started: a.started, length: a.length }).collect();
            changed(error);
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::path::Path;

    /// 440 Hz sinüs: 48 kHz, 16 bit.
    pub fn tone(path: &Path, seconds: f32, level: f32) {
        let frames: Vec<[f32; 2]> =
            (0..(48_000.0 * seconds) as usize).map(|i| (i as f32 * 440.0 * std::f32::consts::TAU / 48_000.0).sin() * level).map(|s| [s, s]).collect();
        std::fs::write(path, crate::clip::wav(&frames, 48_000)).unwrap();
    }

    /// Çözücünün ilk açılışı yavaş olabilir.
    pub fn wait_playing(p: &Player) {
        for _ in 0..200 {
            std::thread::sleep(Duration::from_millis(20));
            if !p.playing().is_empty() {
                // Okunacak ses biriksin.
                return std::thread::sleep(Duration::from_millis(20));
            }
        }
        panic!("ses başlamadı");
    }

    fn all(play: Play) -> Vec<[f32; 2]> {
        let mut s = Source::open(play).unwrap();
        let mut out = Vec::new();
        while out.len() < 200_000 {
            let c = s.read(4096);
            if c.is_empty() {
                break;
            }
            out.extend(c);
        }
        out
    }

    #[test]
    fn kirpma_duzey_ve_tekrar() {
        decode::startup();
        let path = std::env::temp_dir().join("winloom-ses-kirpma.wav");
        tone(&path, 1.0, 0.5);
        let play = Play { id: 1, path: path.clone(), gain: 0.5, start: 0.0, end: 0.0, looped: false };
        let whole = all(play.clone());
        assert_eq!(whole.len(), 48_000);
        let peak = whole.iter().fold(0.0f32, |m, f| m.max(f[0]));
        assert!((peak - 0.25).abs() < 0.01, "{peak}");

        let part = all(Play { start: 0.25, end: 0.75, ..play.clone() });
        assert_eq!(part.len(), 24_000);
        // Kesilen uçlar yumuşar.
        assert!(part[0][0].abs() < 0.001 && part[23_999][0].abs() < 0.01);

        assert!(all(Play { start: 0.9, looped: true, ..play }).len() >= 200_000);
        let _ = std::fs::remove_file(path);
    }

    /// Ortak belleğin okuru, yazılan sesi doğru düzeyde geri alır.
    #[test]
    fn calan_ses_okunur() {
        let path = std::env::temp_dir().join("winloom-ses-calma.wav");
        tone(&path, 0.6, 0.5);
        let bus = crate::engine::private_bus();
        bus.reset(1.0);
        let player = Player::start(bus, |_| {}, || {});
        let play = Play { id: 7, path: path.clone(), gain: 1.0, start: 0.0, end: 0.0, looped: false };
        player.play(play.clone(), Again::Stop, false);
        wait_playing(&player);
        let (mut mixer, mut out) = (crate::bus::Mixer::default(), vec![0.0f32; 4800]);
        assert!(mixer.mix(bus, &mut out, 2, 48_000.0, 1.0));
        let peak = out.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        assert!((peak - 0.5).abs() < 0.05, "{peak}");
        // Yeniden basınca durur.
        player.play(play, Again::Stop, false);
        std::thread::sleep(Duration::from_millis(150));
        assert!(player.playing().is_empty());
        let _ = std::fs::remove_file(path);
    }
}
