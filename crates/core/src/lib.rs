//! winloom'ın çekirdeği: modüllerin uygulamayla konuştuğu sözleşme (`module`) ve birden çok modülün
//! ihtiyaç duyduğu parçalar. Çekirdek Tauri'yi bilmez; pencere, olay ve bildirim işleri `module::Host`
//! üzerinden uygulamaya sorulur.

pub mod audio;
pub mod hotkey;
pub mod http;
pub mod lang;
pub mod log;
pub mod module;
pub mod osd;
pub mod pick;
pub mod place;
pub mod store;
pub mod time;
pub mod win;

pub use lang::Text;
pub use module::{Action, Ctx, Def, Host, Module, Summary, Tone, WindowSpec};
pub use store::Store;

/// Modüllerin `call`'unda: argümanı türüne çevirir, uymazsa anlaşılır bir hata verir.
pub fn arg<T: serde::de::DeserializeOwned>(v: serde_json::Value) -> Result<T, String> {
    serde_json::from_value(v).map_err(|e| format!("{}: {e}", t!("bad argument", "geçersiz değer")))
}

pub fn json<T: serde::Serialize>(v: &T) -> serde_json::Value {
    serde_json::to_value(v).unwrap_or(serde_json::Value::Null)
}
