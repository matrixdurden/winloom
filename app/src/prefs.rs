//! Uygulamanın kendi ayarları (`app.json`).

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    System,
    En,
    Tr,
}

/// Bir modülün işine bağlanan genel kısayol.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shortcut {
    pub module: String,
    pub method: String,
    #[serde(default)]
    pub args: Value,
    pub keys: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub language: Language,
    /// Açık modüller.
    pub on: Vec<String>,
    /// Kenar çubuğundaki sıra (boşsa `registry` sırası).
    pub order: Vec<String>,
    pub autostart: bool,
    /// Yeni sürüm kendiliğinden indirilsin (kurulum yeniden başlarken).
    pub auto_update: bool,
    /// Tema: biçimini arayüz bilir (`ui/src/lib/theme.ts`).
    pub theme: Value,
    pub shortcuts: Vec<Shortcut>,
    /// Pencerenin son boyutu (mantıksal piksel).
    pub size: (f64, f64),
    /// İlk açılış ekranı görüldü mü.
    pub welcomed: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            language: Language::System,
            on: Vec::new(),
            order: Vec::new(),
            // Düzen ve kısayollar winloom açıkken çalışır; Ayarlar'dan kapatılabilir.
            autostart: true,
            auto_update: true,
            theme: Value::Null,
            shortcuts: Vec::new(),
            size: (1120.0, 740.0),
            welcomed: false,
        }
    }
}

impl Prefs {
    pub fn turkish(&self) -> bool {
        match self.language {
            Language::Tr => true,
            Language::En => false,
            Language::System => winloom_core::lang::system_turkish(),
        }
    }
}
