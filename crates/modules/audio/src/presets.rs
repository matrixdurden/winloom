//! Kayıtlı düzenler: "Oyun" gibi bir adla varsayılan aygıtlar ve uygulama düzeyleri.

use serde::{Deserialize, Serialize};

use crate::apps::App;
use crate::devices::{Device, DeviceRef, find};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AppLevel {
    pub key: String,
    pub name: String,
    pub level: f32,
    #[serde(default)]
    pub muted: bool,
    /// Yönlendirildiği çıkış; yoksa varsayılan.
    #[serde(default)]
    pub output: Option<DeviceRef>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preset {
    pub id: u64,
    pub name: String,
    /// Boş olanlar değiştirilmez.
    pub output: Option<DeviceRef>,
    pub output_level: Option<f32>,
    pub input: Option<DeviceRef>,
    pub apps: Vec<AppLevel>,
    /// Bu aygıt takılınca kendiliğinden uygulanır.
    pub plugged: Option<DeviceRef>,
}

fn named(d: &Device) -> DeviceRef {
    DeviceRef { id: d.id.clone(), name: d.name.clone() }
}

/// Şu anki ses düzenini alanlara yazar; ad ve "takılınca" kuralı olduğu gibi kalır.
pub fn capture(p: &mut Preset, outputs: &[Device], inputs: &[Device], apps: &[App]) {
    let out = outputs.iter().find(|d| d.default);
    p.output = out.map(named);
    p.output_level = out.map(|d| d.level);
    p.input = inputs.iter().find(|d| d.default).map(named);
    p.apps = apps
        .iter()
        .map(|a| AppLevel {
            key: a.key.clone(),
            name: a.name.clone(),
            level: a.level,
            muted: a.muted,
            output: a.output.as_ref().and_then(|id| outputs.iter().find(|d| d.id == *id)).map(named),
        })
        .collect();
}

/// Düzen şu an geçerli mi. Açık olmayan uygulamalara bakılmaz.
pub fn matches(p: &Preset, outputs: &[Device], inputs: &[Device], apps: &[App]) -> bool {
    let device = |want: &Option<DeviceRef>, list: &[Device]| want.as_ref().is_none_or(|w| find(list, w).is_some_and(|d| d.default));
    let near = |a: f32, b: f32| (a - b).abs() < 0.015;
    let main = outputs.iter().find(|d| d.default);
    device(&p.output, outputs)
        && device(&p.input, inputs)
        && p.output_level.is_none_or(|l| main.is_some_and(|d| near(d.level, l)))
        && p.apps.iter().all(|want| {
            apps.iter().find(|a| a.key == want.key).is_none_or(|a| {
                let output = want.output.as_ref().and_then(|w| find(outputs, w)).map(|d| &d.id);
                near(a.level, want.level) && a.muted == want.muted && a.output.as_ref() == output
            })
        })
}

/// Yeni takılan aygıtların başlattığı düzen.
pub fn triggered<'a>(presets: &'a [Preset], before: &[Device], now: &[Device]) -> Option<&'a Preset> {
    let new: Vec<Device> = now.iter().filter(|d| before.iter().all(|b| b.id != d.id)).cloned().collect();
    presets.iter().find(|p| p.plugged.as_ref().is_some_and(|w| find(&new, w).is_some()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(id: &str, name: &str, default: bool) -> Device {
        Device { id: id.into(), name: name.into(), role: String::new(), kind: "speakers", default, calls: default, level: 0.5, muted: false }
    }

    fn app(key: &str, level: f32) -> App {
        App { key: key.into(), path: String::new(), name: key.into(), level, muted: false, active: true, output: None }
    }

    #[test]
    fn yakalanan_duzen_gecerlidir() {
        let (out, ins) = (vec![device("a", "Hoparlör", false), device("b", "Kulaklık", true)], vec![device("m", "Mikrofon", true)]);
        let mut apps = vec![app("oyun.exe", 0.8), app("discord.exe", 0.4)];
        apps[1].output = Some("a".into());
        let mut p = Preset::default();
        capture(&mut p, &out, &ins, &apps);
        assert_eq!(p.apps[1].output.as_ref().unwrap().name, "Hoparlör");
        assert!(matches(&p, &out, &ins, &apps));
        // Kapalı uygulama düzeni bozmaz, düzeyi değişen bozar.
        assert!(matches(&p, &out, &ins, &apps[..1]));
        apps[0].level = 0.2;
        assert!(!matches(&p, &out, &ins, &apps));
    }

    #[test]
    fn takilan_aygit_duzeni_baslatir() {
        let p = Preset { plugged: Some(DeviceRef { id: "eski".into(), name: "Kulaklık".into() }), ..Default::default() };
        let before = [device("a", "Hoparlör", true)];
        let now = [device("a", "Hoparlör", true), device("yeni", "Kulaklık", false)];
        // Başka yuvaya takılınca kimliği değişir, adı aynı kalır.
        assert!(triggered(std::slice::from_ref(&p), &before, &now).is_some());
        assert!(triggered(std::slice::from_ref(&p), &now, &now).is_none());
        assert!(triggered(&[p], &now, &before).is_none());
    }
}
