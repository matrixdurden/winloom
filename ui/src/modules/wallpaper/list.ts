import { module } from '$lib/app.svelte'
import type { Text } from '$lib/types'
import type { Values } from './format'

const files = import.meta.glob<string>('./shaders/*.glsl', { query: '?raw', import: 'default', eager: true })
export const codeOf = (id: string): string | undefined => files[`./shaders/${id}.glsl`]

/** Hazır duvar kâğıtları, galerideki sırayla (Rust'taki `BUILTIN` ile aynı). */
export const builtin = ['aurora', 'silk', 'flow', 'rain', 'galaxy', 'topo', 'kilim', 'horizon', 'haze', 'deco', 'paper', 'pulse', 'drops', 'city']

export type Plan = 'one' | 'screens' | 'daynight' | 'week'
export type Run = 'on' | 'still' | 'off'

export interface Screen { id: string; x: number; y: number; w: number; h: number; primary: boolean }
export interface Media { id: string; video: boolean; url: string; name: string; missing: boolean }
/** Shader'ların kullandığı dosya; modülün klasöründedir. */
export interface Asset { name: string; kind: 'image' | 'video' | 'music'; url: string }
export interface Weather { temp: number; code: number; day: boolean; sky: number[] }

export interface Widget {
  id: number
  kind: 'clock' | 'analog' | 'date' | 'calendar' | 'weather' | 'text' | 'countdown'
  /** Ortası, ekranın 0..1'i. */
  x: number
  y: number
  size: number
  style: 'plain' | 'card' | 'glass'
  font: 'modern' | 'wide' | 'serif' | 'mono'
  /** Boş: zemine göre açık ya da koyu. */
  color: string
  seconds: boolean
  twelve: boolean
  /** `text`: her satır bir yazı; `countdown`: olayın adı. */
  text: string
  turn: 'off' | 'ten' | 'hour' | 'day'
  until: string
}

export interface WallpaperState {
  plan: Plan
  picks: Record<string, string>
  values: Record<string, Values>
  widgets: Widget[]
  fps: number
  scale: number
  paused: boolean
  battery: boolean
  covered: boolean
  place: string
  photos: { folder: string; hold: number; fade: number; shuffle: boolean; deep: boolean }
  show: { now: string | null; next: string | null; count: number }
  own: { id: string; name: string; at: number }[]
  media: Media[]
  files: Asset[]
  screens: Screen[]
  windows: { label: string; screen: string; wallpaper: string; run: Run; why: string | null; shown: boolean; error: string | null; trouble: string | null }[]
  weather: Weather | null
  sun: [number, number] | null
  error: string | null
}

export const builtinName = (id: string): Text => {
  const code = codeOf(id) ?? ''
  const en = /^\/\/ ad: (.+)$/m.exec(code)?.[1] ?? id
  return { en, tr: /^\/\/ ad\.tr: (.+)$/m.exec(code)?.[1] ?? en }
}

/** Shader'ın istediği dosyanın adresi. */
export const fileUrl = (name: string) => (module('wallpaper')?.state as WallpaperState | undefined)?.files.find((f) => f.name === name)?.url

/** Video da bir shader'dır: kanalında kendisi durur, ayarları shader ayarları gibi gösterilir. */
export const SELF = ':self'
export const videoCode = `// iChannel0: video ${SELF}
// param fit "Fit" "Yerleşim": cover [cover/doldur, contain/sığdır, stretch/ger]
// param rate "Speed" "Hız": 1.0 [0.25, 2]
// param volume "Sound" "Ses": 0.0 [0, 1]
// param dark "Dim" "Karartma": 0.0 [0, 0.8]
void mainImage(out vec4 c, in vec2 p) {
    vec2 r = iResolution.xy, s = iChannelResolution[0].xy, k = r / s;
    if (fit < 1.5) k = vec2(fit < 0.5 ? max(k.x, k.y) : min(k.x, k.y));
    vec2 uv = (p - 0.5 * r) / (s * k) + 0.5;
    vec3 col = texture(iChannel0, uv).rgb;
    if (any(greaterThan(abs(uv - 0.5), vec2(0.5)))) col = vec3(0.0);
    c = vec4(col * (1.0 - dark), 1.0);
}`
