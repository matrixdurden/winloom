// crates/modules/tunnel'ın gönderdiği durumun biçimi ve ortak yazılar.
import { t } from '$lib/app.svelte'

export type Mode = 'off' | 'dpi' | 'vpn'

export interface Decision {
  mode: Mode
  why: 'app' | 'exception' | 'network' | 'rule' | 'day'
  name: string
  id: number
}
export interface Rule {
  id: number
  name: string
  on: boolean
  days: boolean[]
  start: number
  end: number
  mode: Mode
}
export interface Exception {
  id: number
  name: string
  on: boolean
  from: string
  to: string
  mode: Mode
}
export interface Match {
  id: number
  target: string
  on: boolean
  mode: Mode
}
export interface Schedule {
  on: boolean
  days: (Mode | null)[]
  rules: Rule[]
  exceptions: Exception[]
  networks: Match[]
  apps: Match[]
}
export interface Plan {
  days: { date: string; slices: { from: number; to: number; decision: Decision | null }[] }[]
  now: { day: number; minute: number }
  next: { in: number; date: string; minute: number; decision: Decision | null } | null
}
export interface Step {
  id: 'internet' | 'dns' | 'site' | 'server'
  verdict: 'ok' | 'bad' | 'skipped'
  detail: string
  ms: number | null
}
export interface TunnelState {
  status: { installed: boolean; phase: 'off' | 'starting' | 'on' | 'stopping'; mode: Mode; since: number | null; server: string | null; serving: boolean } | null
  counts: { down: number; up: number; open: number } | null
  speed: [number, number][]
  version: string | null
  latest: string | null
  granted: boolean
  networks: string[]
  busy: Mode | null
  error: string | null
  decision: Decision | null
  retry: { tries: number; in: number } | null
  testing: boolean
  test: Step[]
  server_link: string | null
  config: {
    schedule: Schedule
    hold_for: 'next' | 'hour' | 'day' | 'forever'
    hold: { mode: Mode; until: { day: number; minute: number } | null } | null
    fallback: boolean
    notify: boolean
    test_site: string
  }
  plan: Plan
}

export const modeName = (m: Mode) => ({ off: t('Off', 'Kapalı'), dpi: 'DPI', vpn: 'VPN' })[m]

export const modes = () => [
  { value: 'vpn' as Mode, name: 'VPN', tone: 'vpn' },
  { value: 'dpi' as Mode, name: 'DPI', tone: 'dpi' },
  { value: 'off' as Mode, name: t('Off', 'Kapalı') },
]

export const dayNames = (long = false) =>
  long
    ? [t('Monday', 'Pazartesi'), t('Tuesday', 'Salı'), t('Wednesday', 'Çarşamba'), t('Thursday', 'Perşembe'), t('Friday', 'Cuma'), t('Saturday', 'Cumartesi'), t('Sunday', 'Pazar')]
    : [t('Mon', 'Pzt'), t('Tue', 'Sal'), t('Wed', 'Çar'), t('Thu', 'Per'), t('Fri', 'Cum'), t('Sat', 'Cmt'), t('Sun', 'Paz')]

/** Gece yarısından dakika → `09.30`. */
export const clock = (m: number) => `${String(Math.floor(m / 60)).padStart(2, '0')}${t(':', '.')}${String(m % 60).padStart(2, '0')}`

/** `09:30` ↔ dakika: saat kutusunun biçimi. */
export const toInput = (m: number) => `${String(Math.floor(m / 60)).padStart(2, '0')}:${String(m % 60).padStart(2, '0')}`
export const fromInput = (s: string) => {
  const [h, m] = s.split(':').map(Number)
  return (h * 60 + m) % 1440
}

/** Seçili günler kısa yazılır: "Pzt–Cum", "Cmt, Paz", "Her gün". */
export function daysText(days: boolean[]): string {
  if (days.every(Boolean)) return t('Every day', 'Her gün')
  const names = dayNames()
  const out: string[] = []
  for (let i = 0; i < 7; i++) {
    if (!days[i]) continue
    let j = i
    while (days[j + 1]) j++
    out.push(j - i > 1 ? `${names[i]}–${names[j]}` : names.slice(i, j + 1).join(', '))
    i = j
  }
  return out.join(', ')
}

export const hoursText = (r: { start: number; end: number }) =>
  r.start === r.end ? t('all day', 'bütün gün') : `${clock(r.start)}–${clock(r.end)}${r.end < r.start ? t(' (next day)', ' (ertesi gün)') : ''}`

/** Dakika → "3 sa 20 dk". */
export function spanText(min: number): string {
  const d = Math.floor(min / 1440)
  const h = Math.floor((min % 1440) / 60)
  const m = min % 60
  return [d && `${d} ${t('d', 'gün')}`, h && `${h} ${t('h', 'sa')}`, !d && (m || !h) && `${m} ${t('min', 'dk')}`].filter(Boolean).join(' ')
}

/** Bugün / yarın ya da günün adı. */
export function dayText(date: string, plan: Plan): string {
  const today = new Date(plan.days[plan.now.day].date + 'T12:00')
  const n = Math.round((new Date(date + 'T12:00').getTime() - today.getTime()) / 86400000)
  if (n === 0) return t('today', 'bugün')
  if (n === 1) return t('tomorrow', 'yarın')
  return dayNames(true)[(new Date(date + 'T12:00').getDay() + 6) % 7]
}

export function bytes(n: number): string {
  const units = ['B', 'KB', 'MB', 'GB', 'TB']
  let i = 0
  while (n >= 1000 && i < units.length - 1) {
    n /= 1000
    i++
  }
  return `${(i && n < 100 ? n.toFixed(1) : Math.round(n).toString()).replace('.', t('.', ','))} ${units[i]}`
}
