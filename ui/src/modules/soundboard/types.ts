import { t } from '$lib/app.svelte'

export interface Sound {
  id: number
  name: string
  file: string
  key: string
  category: string
  volume: number
  /** Saniye; `end` 0 ise sonuna dek. */
  start: number
  end: number
  looped: boolean
  duration: number
  even: number
}
export interface Config {
  sounds: Sound[]
  categories: string[]
  mic: number
  ear: number
  hear: boolean
  device: string
  stop_key: string
  clip: boolean
  clip_key: string
  seconds: number
  again: 'stop' | 'restart' | 'overlap'
  together: boolean
  level: boolean
  talk_key: string
}
export interface BoardState {
  config: Config
  playing: { id: number; elapsed: number; length: number }[]
  mic: { link: 'missing' | 'detached' | 'attached'; name: string; installed: boolean; current: boolean; active: boolean; busy: boolean }
  outputs: [id: string, name: string][]
  /** Alınamayan kısayollar: kimlik → neden. */
  errors: Record<string, string>
}
export interface Shape { duration: number; peaks: number[] }
/** Kısayolların seslerden ayrı iki sahibi. */
export const STOP = 0
export const CLIP = 1
export const length = (s: Sound) => Math.max(0, (s.end || s.duration) - s.start)
export const clock = (v: number) => (v < 9.95 ? `${v.toFixed(1).replace('.', ',')} ${t('s', 'sn')}` : `${Math.floor(Math.round(v) / 60)}:${String(Math.round(v) % 60).padStart(2, '0')}`)
