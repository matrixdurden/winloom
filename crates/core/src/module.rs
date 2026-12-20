//! Modül sözleşmesi. Her modül kendi crate'inde bir `pub static MODULE: Def` verir; uygulama yalnızca
//! `app/src/registry.rs`'deki listeyi bilir. Açmak `create`'i çağırır, kapatmak `Module::stop`'u.

use serde::Serialize;
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Arc;

use crate::Text;

/// Bir modülün tanımı.
pub struct Def {
    /// Kimlik: crate'in, veri klasörünün ve `ui/src/modules/<id>/`nin adı.
    pub id: &'static str,
    /// Modülü başlatır. Arka plan iş parçacığında çağrılır.
    pub create: fn(Ctx) -> Result<Arc<dyn Module>, String>,
    /// Modül ilk açıldığında atanan kısayollar: (iş, tuşlar).
    pub keys: &'static [(&'static str, &'static str)],
    /// winloom kaldırılırken: modülün sistemde bıraktığı her şeyi geri alır.
    pub uninstall: fn(&Ctx) -> Result<(), String>,
    /// Pencere açmadan çalışan komutlar (`winloom <id> <komut>`): yönetici izniyle yapılan işler burada.
    pub cli: fn(&[String]) -> Result<(), String>,
}

impl Def {
    pub const BASE: Def = Def {
        id: "",
        create: |_| Err("create yok".into()),
        keys: &[],
        uninstall: |_| Ok(()),
        cli: |_| Err("komut yok".into()),
    };
}

/// Çalışan modül.
pub trait Module: Send + Sync {
    /// Sayfanın gördüğü her şey. Değişince modül `Ctx::push` ile yenisini gönderir.
    fn state(&self) -> Value;

    /// Sayfadan gelen istek. Arka plan iş parçacığında çağrılır, bekleyebilir.
    fn call(&self, method: &str, args: Value) -> Result<Value, String>;

    /// Kapanırken: iş parçacıklarını durdurur, sistemde açık bıraktığını geri alır.
    fn stop(&self) {}

    /// Ana sayfadaki kutucukta görünen durum.
    fn summary(&self) -> Option<Summary> {
        None
    }

    /// Modülün tek dokunuşluk işleri: komut paletinde, tepside ve kısayollarda çıkar.
    fn actions(&self) -> Vec<Action> {
        Vec::new()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Tone {
    Plain,
    Good,
    Warn,
    Bad,
}

#[derive(Clone, Debug, Serialize)]
pub struct Summary {
    pub value: String,
    pub detail: String,
    pub tone: Tone,
}

impl Summary {
    pub fn new(value: impl Into<String>, detail: impl Into<String>, tone: Tone) -> Option<Summary> {
        Some(Summary { value: value.into(), detail: detail.into(), tone })
    }
}

/// `call(method, args)` ile çalışan iş.
#[derive(Clone, Debug, Serialize)]
pub struct Action {
    pub method: &'static str,
    pub args: Value,
    pub title: Text,
    /// Tepsi menüsünde de görünsün.
    pub tray: bool,
}

/// Modülün istediği ek pencere (dock çubuğu, duvar kâğıdı, ekran görüntüsü seçimi).
#[derive(Clone, Debug)]
pub struct WindowSpec {
    pub label: String,
    /// Arayüzde açılacak görünüm: `ui/src/windows/<view>.svelte`.
    pub view: &'static str,
    /// Fiziksel piksel.
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    pub topmost: bool,
    /// Tıklanınca odağı alsın mı.
    pub focusable: bool,
    /// Açılır açılmaz görünsün; değilse modül kendisi gösterir.
    pub visible: bool,
}

/// Uygulamanın modüllere verdiği hizmetler.
pub trait Host: Send + Sync {
    /// Arayüzün bütün pencerelerine olay.
    fn emit(&self, module: &str, event: &str, payload: Value);
    /// Ek pencere açar (aynı adla açıksa onu verir); HWND döner.
    fn open_window(&self, spec: WindowSpec) -> Result<isize, String>;
    fn close_window(&self, label: &str);
    fn notify(&self, title: &str, body: &str);
    /// Modülün `actions()` listesi değişti (yeni düzen, yeni ses): tepsi, palet ve kısayollar yenilensin.
    fn actions_changed(&self);
    /// Ana pencereyi öne getirir, istenirse o sayfada.
    fn show(&self, page: Option<&str>);
    /// Ana pencere görünür mü (görünmüyorken sık güncelleme göndermeye gerek yok).
    fn visible(&self) -> bool;
    /// Başka bir modüle istek (açık değilse hata).
    fn call(&self, module: &str, method: &str, args: Value) -> Result<Value, String>;
    /// Dosya yolunu arayüzün gösterebileceği adrese çevirir ve o dosyaya izin verir.
    fn asset(&self, path: &std::path::Path) -> String;
}

/// Modülün elindeki bağlam.
#[derive(Clone)]
pub struct Ctx {
    pub id: &'static str,
    /// Modülün veri klasörü (`%APPDATA%\winloom\<id>`).
    pub dir: PathBuf,
    pub host: Arc<dyn Host>,
}

impl Ctx {
    pub fn emit(&self, event: &str, payload: Value) {
        self.host.emit(self.id, event, payload);
    }

    /// Sayfanın durumunu yeniler.
    pub fn push(&self, state: Value) {
        self.host.emit(self.id, "state", state);
    }

    pub fn store<T: Serialize + serde::de::DeserializeOwned + Default + Clone>(&self, name: &str) -> crate::Store<T> {
        crate::Store::open(self.dir.join(format!("{name}.json")))
    }
}

/// Modüllerin arka plan döngüleri için durdurma işareti: `wait` süre dolunca `true`, durdurulunca
/// hemen `false` döner; `wake` beklemeyi erken bitirir.
#[derive(Default)]
pub struct Stopper {
    state: std::sync::Mutex<(bool, bool)>,
    cv: std::sync::Condvar,
}

impl Stopper {
    pub fn new() -> Arc<Stopper> {
        Arc::default()
    }

    pub fn stop(&self) {
        self.state.lock().unwrap().0 = true;
        self.cv.notify_all();
    }

    pub fn wake(&self) {
        self.state.lock().unwrap().1 = true;
        self.cv.notify_all();
    }

    pub fn stopped(&self) -> bool {
        self.state.lock().unwrap().0
    }

    pub fn wait(&self, d: std::time::Duration) -> bool {
        let (mut s, _) = self.cv.wait_timeout_while(self.state.lock().unwrap(), d, |s| !s.0 && !s.1).unwrap();
        s.1 = false;
        !s.0
    }
}
