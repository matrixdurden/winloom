import { t } from '$lib/app.svelte'
import type { Text } from '$lib/types'

export type Mode = 'plain' | 'music' | 'screen'

export interface Look {
  on: boolean
  color: string
  brightness: number
  /** 0: düz renk. */
  effect: number
  speed: number
  reverse: boolean
}

export interface Light {
  address: number
  name: string
  look: Look
  state: 'off' | 'searching' | 'connecting' | 'connected'
  reachable: boolean
  error: string | null
}

export interface Scene {
  id: string
  name: Text
  look: Look
  own: boolean
}

export type Act = { kind: 'on' | 'off' | 'music' | 'screen' } | { kind: 'scene'; id: string }

export interface Rule {
  id: number
  on: boolean
  days: boolean[]
  when: 'time' | 'sunrise' | 'sunset'
  minute: number
  act: Act
  fade: number
}

export interface Effect {
  id: number
  name: Text
}

export interface LightsState {
  lights: Light[]
  scenes: Scene[]
  scanning: boolean
  fade: { up: boolean; left: number } | null
  next: { in: number; day: number; minute: number; rule: number } | null
  /** Bugünün doğuşu ve batışı, dakika. */
  sun: [number, number] | null
  auto: boolean
  restore: boolean
  lock_off: boolean
  exit_off: boolean
  mode: Mode
  music: { only_music: boolean; react: 'colors' | 'flash'; source: 'beat' | 'drums'; threshold: number; delay: number; bass: string; snare: string }
  screen: { vivid: number; smooth: number; dim: boolean }
  colors: string[]
  stars: number[]
  plan: boolean
  rules: Rule[]
  place: string
}

export const clock = (m: number) => `${String(Math.floor((((m % 1440) + 1440) % 1440) / 60)).padStart(2, '0')}:${String((((m % 1440) + 1440) % 1440) % 60).padStart(2, '0')}`

export const dayNames = () => t('Mon Tue Wed Thu Fri Sat Sun', 'Pzt Sal Çar Per Cum Cmt Paz').split(' ')

export function daysText(days: boolean[]) {
  const on = days.map((d, i) => (d ? i : -1)).filter((i) => i >= 0)
  if (on.length === 7) return t('Every day', 'Her gün')
  if (String(on) === '0,1,2,3,4') return t('Weekdays', 'Hafta içi')
  if (String(on) === '5,6') return t('Weekend', 'Hafta sonu')
  return on.map((i) => dayNames()[i]).join(', ')
}

export const percent = (v: number) => `${Math.round(v * 100)}%`

/** "#rrggbb" ↔ ton (0..1) ve doygunluk (0..1), hep tam parlak: parlaklığın kendi sürgüsü var. */
export function toHex(h: number, s: number) {
  const f = (n: number) => {
    const k = (n + h * 6) % 6
    return Math.round(255 * (1 - s * Math.max(0, Math.min(k, 4 - k, 1))))
  }
  return '#' + [f(5), f(3), f(1)].map((v) => v.toString(16).padStart(2, '0')).join('')
}

export function toHs(hex: string): [number, number] {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255)
  const hi = Math.max(r, g, b)
  const d = hi - Math.min(r, g, b)
  if (!d) return [0, 0]
  const h = hi === r ? ((g - b) / d + 6) % 6 : hi === g ? (b - r) / d + 2 : (r - g) / d + 4
  return [h / 6, d / hi]
}
