//! Modül listesi: uygulamanın modüller hakkında bildiği tek şey. Sıra, kenar çubuğunun ilk sırasıdır.

use winloom_core::Def;

pub static MODULES: &[&Def] = &[
    &tunnel::MODULE,
    &screenshot::MODULE,
    &dock::MODULE,
    &wallpaper::MODULE,
    &audio::MODULE,
    &soundboard::MODULE,
    &lights::MODULE,
    &clicker::MODULE,
    &battery::MODULE,
];

pub fn find(id: &str) -> Option<&'static Def> {
    MODULES.iter().copied().find(|d| d.id == id)
}
