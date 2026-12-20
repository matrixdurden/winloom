//! Ekranın rengini izlemek: masaüstü kopyası (DXGI) ekran kartında küçültülür, işlemciye yalnızca birkaç
//! yüz piksel iner. Ekran değişmiyorken hiç iş yapılmaz.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_UNKNOWN;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::*;
use windows::core::{Error, Interface, Result};
use winloom_core::log;

use crate::model::Cmd;
use crate::{Rgb, Sink};

/// Işık bundan sık rengi izleyemiyor; işlemciye de gerek yok.
const EVERY: Duration = Duration::from_millis(100);

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// 0: ekranın gerçek ortalaması, 1: en canlı renkler öne çıkar.
    pub vivid: f32,
    /// 0: hemen, 1: çok yavaş.
    pub smooth: f32,
    /// Karanlık sahnede ışık da kısılsın.
    pub dim: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config { vivid: 0.6, smooth: 0.5, dim: true }
    }
}

pub struct Follow {
    cfg: Arc<Mutex<Config>>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Follow {
    /// `tell`: sayfada gösterilen renk.
    pub fn start(sink: Sink, cfg: Config, tell: impl Fn(Rgb) + Send + 'static) -> Follow {
        let shared = Arc::new(Mutex::new(cfg));
        let stop = Arc::new(AtomicBool::new(false));
        let (c, s) = (shared.clone(), stop.clone());
        let thread = std::thread::spawn(move || {
            let mut light = Light::default();
            let mut told = false;
            while !s.load(Ordering::Relaxed) {
                // Kilit ekranı, çözünürlük değişimi ve tam ekran oyun kopyayı geçersiz kılar: yeniden kurulur.
                let r = Copy::open().and_then(|mut d| {
                    while !s.load(Ordering::Relaxed) {
                        let began = Instant::now();
                        let cfg = *c.lock().unwrap();
                        if let Some(px) = d.grab()? {
                            told = false;
                            light.target = mix(&px, cfg.vivid);
                        }
                        for cmd in light.step(&cfg) {
                            if let Cmd::Color(v) = cmd {
                                tell(Rgb(v));
                            }
                            sink(cmd);
                        }
                        std::thread::sleep(EVERY.saturating_sub(began.elapsed()));
                    }
                    Ok(())
                });
                if let Err(e) = r {
                    if !told {
                        told = true;
                        log!("ışıklar: ekran izlenemedi · {}", e.message());
                    }
                    std::thread::sleep(Duration::from_millis(500));
                }
            }
        });
        Follow { cfg: shared, stop, thread: Some(thread) }
    }

    pub fn set(&self, cfg: Config) {
        *self.cfg.lock().unwrap() = cfg;
    }
}

impl Drop for Follow {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Tam parlak renk ve 0..1 parlaklık.
type Tint = ([f32; 3], f32);

/// Küçültülmüş görüntüden tek renk. Siyah kenarlar ve gri yüzeyler `vivid` arttıkça daha az sayılır.
fn mix(px: &[[u8; 3]], vivid: f32) -> Tint {
    let range = |c: [f32; 3]| (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    let (mut sum, mut total, mut light) = ([0f32; 3], 0f32, 0f32);
    for p in px {
        let c = p.map(|v| v as f32 / 255.0);
        let (hi, lo) = range(c);
        let w = (1.0 - vivid) + vivid * (hi - lo) * 4.0 + 0.001;
        for i in 0..3 {
            sum[i] += c[i] * c[i] * w;
        }
        total += w;
        light += hi * hi;
    }
    let c = sum.map(|v| (v / total.max(1e-6)).sqrt());
    let (hi, lo) = range(c);
    if hi < 0.02 {
        return ([1.0, 0.6, 0.3], 0.0);
    }
    // LED'de soluk renk beyaza kaçar: en zayıf kanal biraz daha kısılır.
    let cut = lo * 0.6 * vivid;
    (c.map(|v| (v - cut) / (hi - cut)), (light / px.len().max(1) as f32).sqrt())
}

/// Işıkta şu an olan; yalnızca gözle görülür değişimde komut üretir.
#[derive(Default)]
struct Light {
    target: Tint,
    now: Option<Tint>,
    color: Option<[u8; 3]>,
    bright: Option<f32>,
}

impl Light {
    fn step(&mut self, c: &Config) -> Vec<Cmd> {
        let (color, level) = self.target;
        let k = 1.0 - 0.95 * c.smooth.clamp(0.0, 1.0).powf(0.6);
        let (mut rgb, mut lv) = self.now.unwrap_or(self.target);
        for i in 0..3 {
            rgb[i] += (color[i] - rgb[i]) * k;
        }
        lv += (level - lv) * k;
        self.now = Some((rgb, lv));
        let want = rgb.map(|v| (v * 255.0).round() as u8);
        let bright = if c.dim { 0.06 + 0.94 * lv } else { 1.0 };
        let mut out = Vec::new();
        if self.bright.is_none_or(|b| (b - bright).abs() > 0.04) {
            self.bright = Some(bright);
            out.push(Cmd::Brightness(bright));
        }
        if self.color.is_none_or(|old| want.iter().zip(old).any(|(a, b)| a.abs_diff(b) > 5)) {
            self.color = Some(want);
            out.push(Cmd::Color(want));
        }
        out
    }
}

/// Ana ekranın kopyası.
struct Copy {
    ctx: ID3D11DeviceContext,
    dupl: IDXGIOutputDuplication,
    /// Küçültme zinciri olan doku ve işlemcinin okuduğu son basamağı.
    chain: ID3D11Texture2D,
    view: ID3D11ShaderResourceView,
    small: ID3D11Texture2D,
    level: u32,
    size: (u32, u32),
}

impl Copy {
    fn open() -> Result<Copy> {
        unsafe {
            let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
            // Kopya ancak ekranı süren kartta yapılabilir (dizüstünde genelde tümleşik olan).
            let mut pick = None;
            for a in (0..).map_while(|i| factory.EnumAdapters1(i).ok()) {
                for o in (0..).map_while(|i| a.EnumOutputs(i).ok()) {
                    let r = o.GetDesc()?.DesktopCoordinates;
                    if pick.is_none() || (r.left, r.top) == (0, 0) {
                        pick = Some((a.clone(), o));
                    }
                }
            }
            let (adapter, output) = pick.ok_or(Error::from(DXGI_ERROR_NOT_FOUND))?;
            let (mut device, mut ctx) = (None, None);
            let flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT;
            D3D11CreateDevice(&adapter, D3D_DRIVER_TYPE_UNKNOWN, HMODULE::default(), flags, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut ctx))?;
            let (device, ctx) = device.zip(ctx).ok_or_else(Error::empty)?;
            let dupl = output.cast::<IDXGIOutput1>()?.DuplicateOutput(&device)?;
            let mode = dupl.GetDesc().ModeDesc;
            // Uzun kenar 32 piksele yaklaşana dek yarıla.
            let level = (mode.Width.max(mode.Height) / 32).max(1).ilog2();
            let size = ((mode.Width >> level).max(1), (mode.Height >> level).max(1));
            let big = D3D11_TEXTURE2D_DESC {
                Width: mode.Width,
                Height: mode.Height,
                MipLevels: level + 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32,
                CPUAccessFlags: 0,
                MiscFlags: D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32,
            };
            let read = D3D11_TEXTURE2D_DESC {
                Width: size.0,
                Height: size.1,
                MipLevels: 1,
                Usage: D3D11_USAGE_STAGING,
                BindFlags: 0,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                MiscFlags: 0,
                ..big
            };
            let (mut chain, mut small, mut view) = (None, None, None);
            device.CreateTexture2D(&big, None, Some(&mut chain))?;
            device.CreateTexture2D(&read, None, Some(&mut small))?;
            let (chain, small) = chain.zip(small).ok_or_else(Error::empty)?;
            device.CreateShaderResourceView(&chain, None, Some(&mut view))?;
            Ok(Copy { ctx, dupl, chain, view: view.ok_or_else(Error::empty)?, small, level, size })
        }
    }

    /// Ekran son bakıştan beri değişmediyse `None`.
    fn grab(&mut self) -> Result<Option<Vec<[u8; 3]>>> {
        unsafe {
            let (mut info, mut frame) = (DXGI_OUTDUPL_FRAME_INFO::default(), None);
            match self.dupl.AcquireNextFrame(0, &mut info, &mut frame) {
                Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => return Ok(None),
                r => r?,
            }
            // Yalnızca fare oynadıysa görüntü aynıdır.
            let tex = frame.filter(|_| info.LastPresentTime != 0).and_then(|f| f.cast::<ID3D11Texture2D>().ok());
            if let Some(t) = &tex {
                self.ctx.CopySubresourceRegion(&self.chain, 0, 0, 0, 0, t, 0, None);
            }
            self.dupl.ReleaseFrame()?;
            if tex.is_none() {
                return Ok(None);
            }
            self.ctx.GenerateMips(&self.view);
            self.ctx.CopySubresourceRegion(&self.small, 0, 0, 0, 0, &self.chain, self.level, None);
            let mut map = D3D11_MAPPED_SUBRESOURCE::default();
            self.ctx.Map(&self.small, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
            let (w, h) = (self.size.0 as usize, self.size.1 as usize);
            let mut px = Vec::with_capacity(w * h);
            for y in 0..h {
                let row = std::slice::from_raw_parts((map.pData as *const u8).add(y * map.RowPitch as usize), w * 4);
                px.extend(row.chunks_exact(4).map(|c| [c[2], c[1], c[0]]));
            }
            self.ctx.Unmap(&self.small, 0);
            Ok(Some(px))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canli_renk_one_cikar() {
        let mut px = vec![[128, 128, 128]; 90];
        px.extend([[255, 0, 0]; 10]);
        let (c, _) = mix(&px, 1.0);
        assert!(c[0] > 0.99 && c[1] < 0.3, "{c:?}");
        let (g, _) = mix(&px, 0.0);
        assert!(g[1] > 0.7, "{g:?}");
        assert_eq!(mix(&[[0; 3]; 4], 0.5).1, 0.0);
    }

    #[test]
    fn degismeyen_renk_gonderilmez() {
        let (mut l, c) = (Light::default(), Config { smooth: 0.0, ..Default::default() });
        let mut go = |color, level| {
            l.target = (color, level);
            l.step(&c)
        };
        assert_eq!(go([1.0, 0.0, 0.0], 1.0), [Cmd::Brightness(1.0), Cmd::Color([255, 0, 0])]);
        assert_eq!(go([1.0, 0.01, 0.0], 0.99), []);
        assert_eq!(go([0.0, 1.0, 0.0], 1.0), [Cmd::Color([0, 255, 0])]);
    }

    /// Gerçek ekran: ışığa gidecek komutları yazar.
    #[test]
    #[ignore]
    fn gercek_ekran() {
        let f = Follow::start(Arc::new(|c| println!("{c:?}")), Config::default(), |_| {});
        std::thread::sleep(Duration::from_secs(5));
        drop(f);
    }
}
