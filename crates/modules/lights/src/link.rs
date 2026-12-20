//! Bir ışıkla Bluetooth LE bağlantısı. Bütün Bluetooth işi ışığın kendi iş parçacığında; ötekiler
//! komutları kuyruğa atar. Aynı türden birden çok komut birikirse (kaydırıcı sürüklenirken, müzikte)
//! yalnızca sonuncusu gider. Işık yeni rengi işlerken gelen paket rengi siler: renkten sonra
//! `COLOR_SETTLE` beklenir, birlikte biriken parlaklık renkten önce yazılır. Bağlanmadan gelen komutlar
//! bağlanınca gider.
//!
//! Bağlanmak: önce doğrudan adrese, olmazsa o adres için tarama (Windows bir süredir görmediği ışığı
//! adresinden tanımaz). Bağlantı `GattSession::MaintainConnection` ile açık tutulur: ışık uzaklaşıp
//! dönerse Windows kendisi bağlanır.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use windows::Devices::Bluetooth::Advertisement::*;
use windows::Devices::Bluetooth::GenericAttributeProfile::*;
use windows::Devices::Bluetooth::{BluetoothCacheMode, BluetoothConnectionStatus, BluetoothLEDevice};
use windows::Foundation::TypedEventHandler;
use windows::Storage::Streams::{DataReader, DataWriter};
use windows::core::{Error, GUID, IInspectable};
use winloom_core::{log, t, win};

use crate::model::{self, Cmd, Model};

const SCAN: Duration = Duration::from_secs(10);

/// STARLIGHT rengi işlerken gelen parlaklık eski rengi geri getiriyor (kamerayla ölçüldü: 25 ms'de
/// siliyor, 30 ms'de silmiyor). Renk ardından renk sorun değil.
const COLOR_SETTLE: Duration = Duration::from_millis(60);

/// Bağlanamayınca yeniden deneme araları. Tarama Bluetooth kulaklığı hırpalayabildiği için yalnızca
/// son aralıkta bir kez daha yapılır.
const RETRY: [u64; 4] = [15, 30, 60, 180];

type Res<T> = Result<T, String>;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    #[default]
    Off,
    Searching,
    Connecting,
    Connected,
}

#[derive(Clone, Default, Serialize)]
pub struct Status {
    pub state: State,
    /// Bağlıyken ışığa ulaşılıyor mu.
    pub reachable: bool,
    pub error: Option<String>,
}

pub enum Event {
    /// Durum değişti.
    Changed,
    /// Bağlandı ya da uzaklaşıp geri geldi.
    Back,
}

pub type Notify = Arc<dyn Fn(Event) + Send + Sync>;

enum Msg {
    Connect,
    Disconnect,
    Send(Cmd),
    Quit,
}

struct Shared {
    address: u64,
    model: &'static Model,
    status: Mutex<Status>,
    quit: AtomicBool,
    notify: Notify,
}

impl Shared {
    fn set(&self, f: impl FnOnce(&mut Status)) {
        f(&mut self.status.lock().unwrap());
        (self.notify)(Event::Changed);
    }
}

pub struct Link {
    tx: Sender<Msg>,
    shared: Arc<Shared>,
    done: Mutex<Receiver<()>>,
}

impl Link {
    pub fn start(address: u64, model: &'static Model, notify: Notify) -> Link {
        let (tx, rx) = mpsc::channel();
        let (end, done) = mpsc::channel();
        let shared = Arc::new(Shared { address, model, status: Mutex::default(), quit: AtomicBool::new(false), notify });
        let s = shared.clone();
        std::thread::spawn(move || {
            win::com();
            work(&rx, &s);
            let _ = end.send(());
        });
        Link { tx, shared, done: Mutex::new(done) }
    }

    pub fn status(&self) -> Status {
        self.shared.status.lock().unwrap().clone()
    }

    pub fn connect(&self) {
        let _ = self.tx.send(Msg::Connect);
    }

    pub fn disconnect(&self) {
        let _ = self.tx.send(Msg::Disconnect);
    }

    pub fn send(&self, cmd: Cmd) {
        let _ = self.tx.send(Msg::Send(cmd));
    }
}

impl Drop for Link {
    /// Kuyruktakiler (eski hâline dönüş) gitsin diye beklenir, ama ulaşılamayan ışık kapanışı bekletmez.
    fn drop(&mut self) {
        let _ = self.tx.send(Msg::Quit);
        self.shared.quit.store(true, Ordering::Relaxed);
        let _ = self.done.lock().unwrap().recv_timeout(Duration::from_secs(2));
    }
}

fn work(rx: &Receiver<Msg>, s: &Arc<Shared>) {
    let mut conn: Option<Conn> = None;
    // Komut toplarken gelen başka tür mesaj sonraki turda işlenir.
    let mut next: Option<Msg> = None;
    let mut pending: Vec<Cmd> = Vec::new();
    let mut color_at: Option<Instant> = None;
    // Bağlı kalınsın mı; kaç kez denendi.
    let (mut want, mut tries) = (false, 0usize);
    loop {
        let msg = match next.take() {
            Some(m) => m,
            None if want && conn.is_none() => match rx.recv_timeout(Duration::from_secs(RETRY[tries.clamp(1, RETRY.len()) - 1])) {
                Ok(m) => m,
                Err(RecvTimeoutError::Timeout) => Msg::Connect,
                Err(_) => return,
            },
            None => match rx.recv() {
                Ok(m) => m,
                Err(_) => return,
            },
        };
        match msg {
            Msg::Quit => return,
            Msg::Disconnect => {
                (want, tries) = (false, 0);
                conn = None;
                pending.clear();
                s.set(|s| *s = Status::default());
            }
            Msg::Connect => {
                if conn.is_some() {
                    continue;
                }
                want = true;
                match connect(s, tries == 0 || tries == RETRY.len()) {
                    Ok(c) => {
                        tries = 0;
                        conn = Some(c);
                        log!("ışıklar: bağlandı ({:012X})", s.address);
                        s.set(|s| *s = Status { state: State::Connected, reachable: true, error: None });
                        (s.notify)(Event::Back);
                    }
                    Err(e) => {
                        tries += 1;
                        log!("ışıklar: bağlanılamadı · {e}");
                        s.set(|s| *s = Status { state: State::Off, reachable: false, error: Some(e) });
                    }
                }
            }
            Msg::Send(cmd) => queue(&mut pending, cmd),
        }
        drain(rx, &mut pending, &mut next);
        let Some(c) = conn.as_mut() else { continue };
        if pending.is_empty() {
            continue;
        }
        // Işık son rengi işliyorsa beklenir; bu arada gelenler de birleşir.
        let settle = color_at.map_or(Duration::ZERO, |t| COLOR_SETTLE.saturating_sub(t.elapsed()));
        if !settle.is_zero() && next.is_none() && pending.iter().any(|x| !matches!(x, Cmd::Color(_))) {
            std::thread::sleep(settle);
            drain(rx, &mut pending, &mut next);
        }
        if let Err(e) = write_all(c, &mut pending, &mut color_at) {
            log!("ışıklar: yazılamadı · {e}");
            s.set(|s| s.error = Some(e));
        } else if s.status.lock().unwrap().error.is_some() {
            s.set(|s| s.error = None);
        }
    }
}

/// Aynı türden bekleyenin yerini alır; renk ile efekt de birbirinin yerine geçer.
fn queue(pending: &mut Vec<Cmd>, cmd: Cmd) {
    let kind = |c: &Cmd| match c {
        Cmd::Effect(_) => std::mem::discriminant(&Cmd::Color([0; 3])),
        c => std::mem::discriminant(c),
    };
    pending.retain(|x| kind(x) != kind(&cmd));
    pending.push(cmd);
}

fn drain(rx: &Receiver<Msg>, pending: &mut Vec<Cmd>, next: &mut Option<Msg>) {
    while next.is_none()
        && let Ok(m) = rx.try_recv()
    {
        match m {
            Msg::Send(c) => queue(pending, c),
            other => *next = Some(other),
        }
    }
}

/// Önce açma, sonra parlaklık (renkten sonra gelen parlaklık rengi siler), en son kapatma. Hata olursa
/// kalanlar bırakılır.
fn write_all(c: &mut Conn, pending: &mut Vec<Cmd>, color_at: &mut Option<Instant>) -> Res<()> {
    pending.sort_by_key(|cmd| match cmd {
        Cmd::Power(on) => if *on { 0 } else { 3 },
        Cmd::Brightness(_) => 1,
        _ => 2,
    });
    for cmd in pending.drain(..) {
        let Some(data) = (c.model.encode)(cmd) else { continue };
        c.write(&data)?;
        if matches!(cmd, Cmd::Color(_)) {
            *color_at = Some(Instant::now());
        }
    }
    Ok(())
}

// --- Bağlanmak ---

fn connect(s: &Arc<Shared>, look: bool) -> Res<Conn> {
    s.set(|s| *s = Status { state: State::Connecting, ..Default::default() });
    let first = match Conn::open(s) {
        Ok(c) => return Ok(c),
        Err(e) if !look => return Err(e),
        Err(e) => e,
    };
    log!("ışıklar: {:012X} adresine doğrudan bağlanılamadı ({first}), taranıyor", s.address);
    s.set(|s| s.state = State::Searching);
    let mut seen = false;
    scan(SCAN, &s.quit, |a, _| {
        seen = a == s.address;
        !seen
    })?;
    if !seen {
        return Err(t!(
            "The light was not found. Is it on and nearby? If its phone app is connected, close it.",
            "Işık bulunamadı. Açık ve yakında mı? Telefon uygulaması bağlıysa kapat."
        )
        .into());
    }
    s.set(|s| s.state = State::Connecting);
    Conn::open(s)
}

/// Yakındaki desteklenen ışıklar: (adres, ad, model). İlkinden sonra kısa bir süre daha ötekilere bakılır.
pub fn discover(stop: &AtomicBool) -> Res<Vec<(u64, String, &'static Model)>> {
    let mut found: Vec<(u64, String, &'static Model)> = Vec::new();
    let mut until: Option<Instant> = None;
    scan(SCAN, stop, |a, name| {
        if let Some(m) = model::for_name(name)
            && !found.iter().any(|f| f.0 == a)
        {
            found.push((a, name.to_string(), m));
            until = Some(Instant::now() + Duration::from_secs(3));
        }
        until.is_none_or(|u| Instant::now() < u)
    })?;
    Ok(found)
}

/// Reklam dinler; `seen` her adlı reklamda çağrılır, `false` dönünce durur.
fn scan(timeout: Duration, stop: &AtomicBool, mut seen: impl FnMut(u64, &str) -> bool) -> Res<()> {
    win::com();
    let watcher = BluetoothLEAdvertisementWatcher::new().map_err(bt)?;
    // Etkin tarama: ad bazı ışıklarda yalnızca tarama cevabında gelir.
    watcher.SetScanningMode(BluetoothLEScanningMode::Active).map_err(bt)?;
    let (tx, rx) = mpsc::channel::<(u64, String)>();
    let handler = TypedEventHandler::<BluetoothLEAdvertisementWatcher, BluetoothLEAdvertisementReceivedEventArgs>::new(move |_, args| {
        if let Some(a) = args.as_ref() {
            let name = a.Advertisement()?.LocalName()?.to_string();
            if !name.is_empty() {
                let _ = tx.send((a.BluetoothAddress()?, name));
            }
        }
        Ok(())
    });
    let token = watcher.Received(&handler).map_err(bt)?;
    let off = || t!("Bluetooth is off or missing", "Bluetooth kapalı ya da yok").to_string();
    watcher.Start().map_err(|_| off())?;
    let end = Instant::now() + timeout;
    let mut r = Ok(());
    while Instant::now() < end && !stop.load(Ordering::Relaxed) {
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok((a, name)) if !seen(a, &name) => break,
            Ok(_) => {}
            Err(_) if watcher.Status() == Ok(BluetoothLEAdvertisementWatcherStatus::Aborted) => {
                r = Err(off());
                break;
            }
            Err(_) => {}
        }
    }
    let _ = watcher.Stop();
    let _ = watcher.RemoveReceived(token);
    r
}

fn bt(e: Error) -> String {
    format!("Bluetooth: {}", e.message())
}

fn gatt_error(s: GattCommunicationStatus) -> String {
    match s {
        GattCommunicationStatus::Unreachable => t!("the light is unreachable", "ışığa ulaşılamıyor").into(),
        GattCommunicationStatus::AccessDenied => t!("the light is used by another program", "ışığı başka bir program kullanıyor").into(),
        GattCommunicationStatus::ProtocolError => t!("the light refused", "ışık reddetti").into(),
        s => format!("GATT {}", s.0),
    }
}

/// Açık bağlantı.
struct Conn {
    model: &'static Model,
    device: BluetoothLEDevice,
    session: Option<GattSession>,
    service: GattDeviceService,
    ch: GattCharacteristic,
    /// Cevaplı yazma (yalnızca cevapsız desteklenmiyorsa).
    with_response: bool,
    status_token: i64,
    notify: Option<(GattCharacteristic, i64)>,
}

impl Conn {
    fn open(s: &Arc<Shared>) -> Res<Conn> {
        let device = BluetoothLEDevice::FromBluetoothAddressAsync(s.address)
            .and_then(|op| op.join())
            .map_err(|_| gatt_error(GattCommunicationStatus::Unreachable))?;
        // Her komutta yeniden bağlanmasın, ışık dönünce kendiliğinden bağlansın.
        let session = device
            .BluetoothDeviceId()
            .and_then(|id| GattSession::FromDeviceIdAsync(&id))
            .and_then(|op| op.join())
            .and_then(|s| s.SetMaintainConnection(true).map(|_| s))
            .map_err(|e| log!("ışıklar: oturum açılamadı · {}", e.message()))
            .ok();
        let found = find(&device, s.model.write);
        let (service, ch) = match found {
            Ok(Some(f)) => f,
            other => {
                // Yarım kalan oturum ışığı meşgul tutar (tek bağlantı kabul eder).
                if let Some(s) = &session {
                    let _ = s.Close();
                }
                let _ = device.Close();
                return Err(other.err().unwrap_or_else(|| t!("the light's control channel was not found", "ışığın komut kanalı bulunamadı").into()));
            }
        };
        let props = ch.CharacteristicProperties().map_err(bt)?;
        let mut c = Conn {
            model: s.model,
            status_token: watch(&device, s).unwrap_or(0),
            notify: s.model.notify.and_then(|u| subscribe(&service, u)),
            device,
            session,
            service,
            ch,
            // Cevaplı her komut ~180 ms sürüyor, müzikte ışık geride kalıyordu (cevapsız ~1 ms).
            with_response: !props.contains(GattCharacteristicProperties::WriteWithoutResponse),
        };
        if !s.model.hello.is_empty() {
            c.write(s.model.hello)?;
        }
        Ok(c)
    }

    fn write(&mut self, data: &[u8]) -> Res<()> {
        let w = DataWriter::new().map_err(bt)?;
        w.WriteBytes(data).map_err(bt)?;
        let buf = w.DetachBuffer().map_err(bt)?;
        let how = if self.with_response { GattWriteOption::WriteWithResponse } else { GattWriteOption::WriteWithoutResponse };
        match self.ch.WriteValueWithOptionAsync(&buf, how).and_then(|op| op.join()).map_err(bt)? {
            GattCommunicationStatus::Success => Ok(()),
            s => Err(gatt_error(s)),
        }
    }
}

impl Drop for Conn {
    fn drop(&mut self) {
        if let Some((ch, token)) = self.notify.take() {
            let _ = ch.RemoveValueChanged(token);
        }
        let _ = self.device.RemoveConnectionStatusChanged(self.status_token);
        let _ = self.service.Close();
        if let Some(s) = self.session.take() {
            let _ = s.Close();
        }
        let _ = self.device.Close();
        log!("ışıklar: bağlantı kapandı");
    }
}

/// Komut özelliğini önce önbellekte (hızlı), bulunamazsa ışığın kendisinde arar.
fn find(device: &BluetoothLEDevice, uuid: GUID) -> Res<Option<(GattDeviceService, GattCharacteristic)>> {
    for mode in [BluetoothCacheMode::Cached, BluetoothCacheMode::Uncached] {
        let r = device.GetGattServicesWithCacheModeAsync(mode).and_then(|op| op.join()).map_err(bt)?;
        let st = r.Status().map_err(bt)?;
        if st != GattCommunicationStatus::Success {
            if mode == BluetoothCacheMode::Uncached {
                return Err(gatt_error(st));
            }
            continue;
        }
        for s in r.Services().map_err(bt)? {
            let Ok(cr) = s.GetCharacteristicsForUuidWithCacheModeAsync(uuid, mode).and_then(|op| op.join()) else { continue };
            if cr.Status() == Ok(GattCommunicationStatus::Success)
                && let Ok(ch) = cr.Characteristics().and_then(|l| l.GetAt(0))
            {
                return Ok(Some((s, ch)));
            }
        }
    }
    Ok(None)
}

/// Işık uzaklaşınca ve dönünce durumdaki `reachable` değişir.
fn watch(device: &BluetoothLEDevice, s: &Arc<Shared>) -> Option<i64> {
    let s = s.clone();
    let handler = TypedEventHandler::<BluetoothLEDevice, IInspectable>::new(move |dev, _| {
        if let Some(d) = dev.as_ref() {
            let up = d.ConnectionStatus()? == BluetoothConnectionStatus::Connected;
            let changed = {
                let mut st = s.status.lock().unwrap();
                let changed = st.state == State::Connected && st.reachable != up;
                st.reachable = up || !changed && st.reachable;
                changed
            };
            if changed {
                log!("ışıklar: {}", if up { "ışık geri geldi" } else { "ışığa ulaşılamıyor" });
                (s.notify)(if up { Event::Back } else { Event::Changed });
            }
        }
        Ok(())
    });
    device.ConnectionStatusChanged(&handler).ok()
}

/// Işığın cevapları günlüğe yazılır (protokolü anlamak için).
fn subscribe(service: &GattDeviceService, uuid: GUID) -> Option<(GattCharacteristic, i64)> {
    let ch = service.GetCharacteristicsForUuidAsync(uuid).ok()?.join().ok()?.Characteristics().ok()?.GetAt(0).ok()?;
    let handler = TypedEventHandler::<GattCharacteristic, GattValueChangedEventArgs>::new(|_, args| {
        if let Some(a) = args.as_ref() {
            let buf = a.CharacteristicValue()?;
            let mut v = vec![0u8; buf.Length()? as usize];
            DataReader::FromBuffer(&buf)?.ReadBytes(&mut v)?;
            log!("ışıklar: cevap {}", v.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" "));
        }
        Ok(())
    });
    let token = ch.ValueChanged(&handler).ok()?;
    let how = GattClientCharacteristicConfigurationDescriptorValue::Notify;
    let ok = ch.WriteClientCharacteristicConfigurationDescriptorAsync(how).and_then(|op| op.join()) == Ok(GattCommunicationStatus::Success);
    if !ok {
        let _ = ch.RemoveValueChanged(token);
        return None;
    }
    Some((ch, token))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kuyruk_birlestirir() {
        let mut p = Vec::new();
        for c in [Cmd::Color([1, 0, 0]), Cmd::Brightness(0.1), Cmd::Color([2, 0, 0]), Cmd::Brightness(0.2)] {
            queue(&mut p, c);
        }
        assert_eq!(p, [Cmd::Color([2, 0, 0]), Cmd::Brightness(0.2)]);
    }

    /// Gerçek ışık: bulur ve bağlanır; ışığın hâlini değiştirmez (eski hâli okunamıyor).
    /// `cargo test -p lights gercek -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn gercek_isik() {
        let found = discover(&AtomicBool::new(false)).unwrap();
        println!("bulunan: {:?}", found.iter().map(|f| (format!("{:012X}", f.0), &f.1)).collect::<Vec<_>>());
        let Some((a, _, m)) = found.first() else { return };
        let link = Link::start(*a, m, Arc::new(|_| {}));
        link.connect();
        std::thread::sleep(Duration::from_secs(8));
        let s = link.status();
        println!("{:?} {:?}", s.state, s.error);
    }
}
