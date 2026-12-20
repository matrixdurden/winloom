// Tema: birkaç seçimden bütün renkler hesaplanır. Renkler OKLCH'te kurulur; hangi zemin rengi
// seçilirse seçilsin katmanların ve yazının karşıtlığı aynı kalır.
import { invoke } from './bridge'

export interface Theme {
  name: string
  scheme: 'dark' | 'light' | 'system'
  /** Zeminin rengi (0–360) ve ne kadar belli olduğu (0–1). */
  hue: number
  tint: number
  /** Zeminin koyuluğu / açıklığı (0–1) ve katmanların farkı (0–1). */
  depth: number
  contrast: number
  accent: string
  /** Modların iplik renkleri. */
  vpn: string
  dpi: string
  radius: number
  density: number
  font: 'hanken' | 'segoe' | 'mono'
  scale: number
  backdrop: 'solid' | 'mica' | 'acrylic'
  /** Zemindeki dokuma deseninin belirginliği (0: yok). */
  weave: number
  motion: boolean
  sidebar: 'wide' | 'narrow'
}

const base: Theme = {
  name: 'Kilim',
  scheme: 'dark',
  hue: 60,
  tint: 0.25,
  depth: 0.5,
  contrast: 0.5,
  accent: '#e2654a',
  vpn: '#6d8ff0',
  dpi: '#e3ab3f',
  radius: 12,
  density: 0.5,
  font: 'hanken',
  scale: 1,
  backdrop: 'solid',
  weave: 0.35,
  motion: true,
  sidebar: 'wide',
}

/** Hazır temalar: adlarını kök boyalardan alır. */
export const presets: Theme[] = [
  base,
  { ...base, name: 'Çivit', hue: 265, tint: 0.75, accent: '#8ea7ff', vpn: '#7fd1c7', dpi: '#f0b65a' },
  { ...base, name: 'Kömür', hue: 0, tint: 0, depth: 1, contrast: 0.35, accent: '#f2f2f2', weave: 0, radius: 8 },
  { ...base, name: 'Zeytin', hue: 130, tint: 0.55, accent: '#b7cf5c', vpn: '#62b6cb', dpi: '#e0a458', radius: 16 },
  { ...base, name: 'Nar', hue: 15, tint: 0.7, accent: '#ff6b7d', vpn: '#9aa5ff', dpi: '#ffbf69', radius: 18 },
  { ...base, name: 'Turkuaz', hue: 200, tint: 0.6, accent: '#3fc6c0', vpn: '#8c9eff', dpi: '#f2b950' },
  { ...base, name: 'Yün', scheme: 'light', hue: 85, tint: 0.45, accent: '#b8452c', vpn: '#3d5fc4', dpi: '#b97b12' },
  { ...base, name: 'Kâğıt', scheme: 'light', hue: 0, tint: 0, accent: '#1f1f1f', vpn: '#2f5bd0', dpi: '#a86a00', radius: 6, weave: 0 },
]

const num = (v: unknown, min: number, max: number, d: number) => (typeof v === 'number' && isFinite(v) ? Math.min(max, Math.max(min, v)) : d)
const hex = (v: unknown, d: string) => (typeof v === 'string' && /^#[0-9a-f]{6}$/i.test(v) ? v : d)
const one = <T extends string>(v: unknown, of: readonly T[], d: T) => (of.includes(v as T) ? (v as T) : d)

/** Kayıttan ya da başkasının dosyasından gelen temayı denetler; eksik ve bozuk alan varsayılanı alır. */
export function readTheme(v: unknown): Theme {
  const o = (v && typeof v === 'object' ? v : {}) as Record<string, unknown>
  return {
    name: typeof o.name === 'string' && o.name ? o.name.slice(0, 40) : base.name,
    scheme: one(o.scheme, ['dark', 'light', 'system'], base.scheme),
    hue: num(o.hue, 0, 360, base.hue),
    tint: num(o.tint, 0, 1, base.tint),
    depth: num(o.depth, 0, 1, base.depth),
    contrast: num(o.contrast, 0, 1, base.contrast),
    accent: hex(o.accent, base.accent),
    vpn: hex(o.vpn, base.vpn),
    dpi: hex(o.dpi, base.dpi),
    radius: num(o.radius, 0, 24, base.radius),
    density: num(o.density, 0, 1, base.density),
    font: one(o.font, ['hanken', 'segoe', 'mono'], base.font),
    scale: num(o.scale, 0.85, 1.3, base.scale),
    backdrop: one(o.backdrop, ['solid', 'mica', 'acrylic'], base.backdrop),
    weave: num(o.weave, 0, 1, base.weave),
    motion: typeof o.motion === 'boolean' ? o.motion : base.motion,
    sidebar: one(o.sidebar, ['wide', 'narrow'], base.sidebar),
  }
}

const fonts = {
  hanken: "'Hanken Grotesk Variable', 'Segoe UI Variable', 'Segoe UI', sans-serif",
  segoe: "'Segoe UI Variable', 'Segoe UI', sans-serif",
  mono: "'JetBrains Mono Variable', Consolas, monospace",
}

/** Göreli parlaklık (WCAG). */
function luminance(h: string): number {
  const c = [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16) / 255).map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4))
  return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

/** Rengin üstüne yazılacak yazı: karşıtlığı yüksek olan. */
const inkOn = (h: string) => ((luminance(h) + 0.05) / 0.05 > 1.05 / (luminance(h) + 0.05) ? '#14110f' : '#ffffff')

export const isDark = (t: Theme) => (t.scheme === 'system' ? !matchMedia('(prefers-color-scheme: light)').matches : t.scheme === 'dark')

export function tokens(t: Theme): Record<string, string> {
  const dark = isDark(t)
  const c = t.tint * (dark ? 0.03 : 0.026)
  const l = (v: number, chroma = c) => `oklch(${Math.min(1, Math.max(0, v)).toFixed(4)} ${chroma.toFixed(4)} ${t.hue})`
  const step = 0.02 + t.contrast * 0.045
  const bg = dark ? 0.235 - t.depth * 0.125 : 0.93 + t.depth * 0.045
  const glass = t.backdrop !== 'solid'
  const through = (v: number, a: number) => (glass ? `oklch(${v.toFixed(4)} ${c.toFixed(4)} ${t.hue} / ${a})` : l(v))
  return {
    '--bg': glass ? `oklch(${bg.toFixed(4)} ${c.toFixed(4)} ${t.hue} / ${dark ? 0.45 : 0.5})` : l(bg),
    '--solid': l(bg),
    '--side': dark ? through(bg - step * 0.45, 0.3) : through(bg - step * 0.5, 0.35),
    '--surface': dark ? through(bg + step * 0.75, 0.6) : through(Math.min(1, bg + step * 0.9), 0.65),
    '--raised': dark ? l(bg + step * 1.7) : l(bg - step * 0.35),
    '--float': dark ? l(bg + step * 1.15) : l(Math.min(1, bg + step)),
    '--hover': dark ? `oklch(1 ${c} ${t.hue} / 0.055)` : `oklch(0.2 ${c} ${t.hue} / 0.05)`,
    '--line': dark ? `oklch(1 ${c} ${t.hue} / ${(0.055 + t.contrast * 0.06).toFixed(3)})` : `oklch(0.2 ${c} ${t.hue} / ${(0.07 + t.contrast * 0.08).toFixed(3)})`,
    '--text': dark ? l(0.95, c * 0.4) : l(0.23, c),
    '--muted': dark ? l(0.74, c * 0.6) : l(0.45, c),
    '--faint': dark ? l(0.6, c * 0.7) : l(0.56, c),
    '--accent': t.accent,
    '--on-accent': inkOn(t.accent),
    '--vpn': t.vpn,
    '--on-vpn': inkOn(t.vpn),
    '--dpi': t.dpi,
    '--on-dpi': inkOn(t.dpi),
    '--off': dark ? l(0.46, c * 0.6) : l(0.72, c * 0.6),
    '--good': dark ? '#6fcf97' : '#1f7a46',
    '--warn': dark ? '#f0b65a' : '#96610a',
    '--bad': dark ? '#ff7d72' : '#b93226',
    '--r': `${t.radius}px`,
    '--r-s': `${Math.round(t.radius * 0.6)}px`,
    '--pad': `${Math.round(8 + t.density * 10)}px`,
    '--gap': `${Math.round(16 + t.density * 16)}px`,
    '--font': fonts[t.font],
    '--weave': String(t.weave),
    '--fast': t.motion ? '120ms' : '0ms',
    '--slow': t.motion ? '240ms' : '0ms',
  }
}

export function applyTheme(t: Theme, main: boolean) {
  const root = document.documentElement
  const dark = isDark(t)
  for (const [k, v] of Object.entries(tokens(t))) root.style.setProperty(k, v)
  root.style.setProperty('color-scheme', dark ? 'dark' : 'light')
  root.style.fontSize = `${15 * t.scale}px`
  root.dataset.scheme = dark ? 'dark' : 'light'
  if (main) invoke('backdrop', { kind: t.backdrop, dark }).catch(() => {})
}
